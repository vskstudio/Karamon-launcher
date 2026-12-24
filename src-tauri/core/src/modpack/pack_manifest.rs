use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::installed_pack::installed_fabric;
use crate::minecraft::HorizonRelease;
use crate::shared::durable_file::DurableFileError;
use crate::shared::fabric_version::FabricVersion;
use crate::shared::file_log::FileLog;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::http::{HttpClient, RequestOptions};
use crate::shared::locked::locked;
use crate::shared::profile::KaramonProfile;

const FETCH_TIMEOUT: Duration = Duration::from_secs(8);
const FRESH_MS: u64 = 5 * 60 * 1000;
const REMEMBERED_VERSIONS: usize = 10;
const DATE_FIELDS: &[&str] = &["publishedAt", "releasedAt", "date", "updatedAt"];

/// The pack the interface shows: version, game, loader, and whether it is up to date.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackInfo {
    pub(crate) version: Option<String>,
    pub(crate) minecraft: String,
    pub(crate) loader: String,
    pub(crate) loader_version: String,
    pub(crate) base_name: Option<String>,
    pub(crate) up_to_date: Option<bool>,
}

/// The pack published on the server, with its release notes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePack {
    pub(crate) version: String,
    pub(crate) minecraft: String,
    pub(crate) loader: String,
    pub(crate) loader_version: String,
    pub(crate) base_name: Option<String>,
    pub(crate) notes: String,
    pub(crate) published_at: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SeenPack {
    pub(crate) version: String,
    pub(crate) notes: String,
    pub(crate) published_at: u64,
}

#[derive(Debug, Clone, Default, Serialize)]
struct State {
    manifest: Option<RemotePack>,
    seen: Vec<SeenPack>,
    installed: Map<String, Value>,
}

impl State {
    fn parse(text: &str) -> Option<Self> {
        let raw: Map<String, Value> = serde_json::from_str(text).ok()?;
        Some(Self {
            manifest: raw.get("manifest").and_then(|stored| {
                RemotePack::parse(
                    stored,
                    stored.get("baseName"),
                    stored.get("publishedAt")?.as_u64(),
                )
            }),
            seen: raw
                .get("seen")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|entry| SeenPack::deserialize(entry).ok())
                .collect(),
            installed: raw
                .get("installed")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        })
    }

    fn remember(&mut self, pack: &RemotePack) -> bool {
        let known = self
            .seen
            .iter_mut()
            .find(|entry| entry.version == pack.version);
        if known
            .as_ref()
            .is_some_and(|entry| entry.notes == pack.notes)
            && self.manifest.as_ref() == Some(pack)
        {
            return false;
        }
        if let Some(entry) = known {
            entry.notes.clone_from(&pack.notes);
            entry.published_at = pack.published_at.unwrap_or(entry.published_at);
        } else {
            self.seen.insert(
                0,
                SeenPack {
                    version: pack.version.clone(),
                    notes: pack.notes.clone(),
                    published_at: pack.published_at.unwrap_or_else(files::now_ms),
                },
            );
            self.seen.truncate(REMEMBERED_VERSIONS);
        }
        self.manifest = Some(pack.clone());
        true
    }
}

impl RemotePack {
    fn parse(raw: &Value, base_name: Option<&Value>, published_at: Option<u64>) -> Option<Self> {
        let field = |name: &str| text(raw.get(name));
        Some(Self {
            version: Some(field("version")).filter(|version| !version.is_empty())?,
            minecraft: field("minecraft"),
            loader: field("loader"),
            loader_version: field("loaderVersion"),
            base_name: Some(text(base_name)).filter(|name| !name.is_empty()),
            notes: field("notes"),
            published_at,
        })
    }

    fn from_manifest(raw: &Value) -> Option<Self> {
        let base_name = raw.get("baseModpack").and_then(|base| base.get("name"));
        let published_at = DATE_FIELDS.iter().find_map(|field| date(raw.get(field)?));
        Self::parse(raw, base_name, published_at)
    }
}

#[derive(Debug, Default)]
struct Memory {
    state: Option<State>,
    fresh: Option<(RemotePack, u64)>,
    horizon: Option<HorizonRelease>,
}

/// The published pack, and the pack version installed in each game folder.
#[derive(Debug)]
pub struct PackManifest {
    manifest_url: String,
    state_file: PathBuf,
    minecraft: String,
    fabric_version: FabricVersion,
    log: Arc<FileLog>,
    memory: Mutex<Memory>,
    fetching: Mutex<()>,
}

impl PackManifest {
    /// Follows the pack of `profile`, and keeps what is known offline in `state_file`.
    pub fn new(profile: &KaramonProfile, state_file: PathBuf, log: Arc<FileLog>) -> Self {
        Self {
            manifest_url: format!("{}pack.json", profile.cdn_base_url),
            state_file,
            minecraft: profile.minecraft.clone(),
            fabric_version: profile.fabric_version.clone(),
            log,
            memory: Mutex::default(),
            fetching: Mutex::default(),
        }
    }

    pub(crate) fn latest(&self, http: &HttpClient) -> Option<RemotePack> {
        let _turn = locked(&self.fetching);
        let now = files::now_ms();
        if let Some((pack, at)) = &self.memory().fresh
            && now.saturating_sub(*at) < FRESH_MS
        {
            return Some(pack.clone());
        }
        let raw: Value = http
            .get_json_with(
                &self.manifest_url,
                &RequestOptions::default().total(FETCH_TIMEOUT),
            )
            .ok()?;
        let pack = RemotePack::from_manifest(&raw)?;
        let mut memory = self.memory();
        memory.fresh = Some((pack.clone(), files::now_ms()));
        memory.horizon = HorizonRelease::from_manifest(&raw);
        drop(memory);
        self.change(|state| state.remember(&pack));
        Some(pack)
    }

    pub(crate) fn horizon(&self, http: &HttpClient) -> Option<HorizonRelease> {
        self.latest(http)?;
        self.memory().horizon.clone()
    }

    pub(crate) fn last_known(&self) -> Option<RemotePack> {
        self.with_state(|state| state.manifest.clone())
    }

    pub(crate) fn mark_installed(&self, game_dir: &str, version: &str) {
        self.change(|state| {
            let version = Value::from(version);
            state.installed.insert(game_dir.to_owned(), version.clone()) != Some(version)
        });
    }

    /// Describes the pack for the interface, from what is known when offline.
    pub fn info(&self, http: &HttpClient, game_dir: &str) -> PackInfo {
        let latest = self.latest(http);
        let known = latest.clone().or_else(|| self.last_known());
        let installed = self.with_state(|state| {
            state
                .installed
                .get(game_dir)
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
        let or = |field: Option<&String>, default: &str| {
            field
                .filter(|text| !text.is_empty())
                .map_or_else(|| default.to_owned(), Clone::clone)
        };
        PackInfo {
            minecraft: or(known.as_ref().map(|pack| &pack.minecraft), &self.minecraft),
            loader: or(known.as_ref().map(|pack| &pack.loader), "fabric"),
            loader_version: installed_fabric(&GameInstance::new(game_dir))
                .or_else(|| FabricVersion::parse(&known.as_ref()?.loader_version))
                .unwrap_or_else(|| self.fabric_version.clone())
                .to_string(),
            base_name: known.and_then(|pack| pack.base_name),
            up_to_date: latest
                .zip(installed.as_ref())
                .map(|(latest, installed)| latest.version == *installed),
            version: installed,
        }
    }

    fn memory(&self) -> MutexGuard<'_, Memory> {
        locked(&self.memory)
    }

    fn with_state<T>(&self, use_state: impl FnOnce(&mut State) -> T) -> T {
        use_state(self.memory().state.get_or_insert_with(|| {
            files::read_text(&self.state_file)
                .ok()
                .and_then(|text| State::parse(&text))
                .unwrap_or_default()
        }))
    }

    fn change(&self, edit: impl FnOnce(&mut State) -> bool) {
        self.with_state(|state| {
            if edit(state)
                && let Err(cause) = self.write(state)
            {
                self.log
                    .warn(&format!("Versions du pack non enregistrées : {cause}"));
            }
        });
    }

    fn write(&self, state: &State) -> Result<(), DurableFileError> {
        let bytes = serde_json::to_vec(state)?;
        Ok(files::write_atomic(&self.state_file, &bytes)?)
    }
}

fn text(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn date(value: &Value) -> Option<u64> {
    let from_text = |text: &str| {
        text.parse::<Timestamp>()
            .or_else(|_| {
                let day = Date::strptime("%Y-%m-%d", text)?;
                TimeZone::UTC.to_timestamp(day.into())
            })
            .ok()
            .and_then(|moment| u64::try_from(moment.as_millisecond()).ok())
    };
    value
        .as_u64()
        .or_else(|| value.as_str().and_then(from_text))
        .filter(|time| *time > 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::http::test_server::{Reply, Seen, serve};

    fn manifest(origin: &str, dir: &tempfile::TempDir) -> PackManifest {
        let mut profile = KaramonProfile::embedded();
        profile.cdn_base_url = format!("{origin}/");
        PackManifest::new(
            &profile,
            dir.path().join("v.json"),
            Arc::new(FileLog::new(dir.path().join("launcher.log"))),
        )
    }

    #[test]
    fn a_new_version_is_remembered_and_compared_with_the_installed_one() {
        let dir = tempfile::tempdir().unwrap();
        let http = HttpClient::for_local_tests();
        let url = serve(|_: &Seen| {
            Reply::ok(
                r#"{"version":" 1.2 ","notes":"n","date":"2026-12-01","baseModpack":{"name":"Base"}}"#,
            )
        });
        let pack = manifest(&url, &dir);
        pack.mark_installed("/jeu", "1.1");
        let info = pack.info(&http, "/jeu");
        assert_eq!(
            (info.version.as_deref(), info.up_to_date),
            (Some("1.1"), Some(false))
        );
        assert_eq!(
            (info.minecraft.as_str(), info.base_name.as_deref()),
            (pack.minecraft.as_str(), Some("Base"))
        );

        let reopened = manifest("http://127.0.0.1:1", &dir);
        assert_eq!(reopened.last_known().unwrap().version, "1.2");
        assert_eq!(
            reopened.with_state(|state| state.seen[0].published_at),
            1_796_083_200_000
        );
        assert_eq!(info.loader_version, pack.fabric_version.as_str());
        let offline = reopened.info(&http, "/jeu");
        assert_eq!(
            (offline.version.as_deref(), offline.up_to_date),
            (Some("1.1"), None)
        );
    }

    #[test]
    fn the_loader_shown_is_the_installed_one_then_the_published_one() {
        let dir = tempfile::tempdir().unwrap();
        let http = HttpClient::for_local_tests();
        let url = serve(|_: &Seen| Reply::ok(r#"{"version":"1","loaderVersion":"0.19.5"}"#));
        let pack = manifest(&url, &dir);
        let game_dir = dir.path().to_string_lossy();
        assert_eq!(pack.info(&http, &game_dir).loader_version, "0.19.5");
        let state = GameInstance::new(dir.path()).sync_state();
        files::write_atomic(&state, br#"{"loaderVersion":"0.18.4"}"#).unwrap();
        assert_eq!(pack.info(&http, &game_dir).loader_version, "0.18.4");
    }

    #[test]
    fn horizon_is_read_from_a_fresh_manifest_only() {
        let dir = tempfile::tempdir().unwrap();
        let http = HttpClient::for_local_tests();
        let open = serve(|_: &Seen| {
            Reply::ok(r#"{"version":"1.2","horizon":{"enabled":true,"builds":{}}}"#)
        });
        let silent = serve(|_: &Seen| Reply::ok(r#"{"version":"1.2"}"#));
        assert!(manifest(&open, &dir).horizon(&http).unwrap().enabled);
        assert_eq!(manifest(&silent, &dir).horizon(&http), None);
        let unreachable = manifest("http://127.0.0.1:1", &dir);
        assert_eq!(unreachable.horizon(&http), None);
    }

    #[test]
    fn only_the_last_ten_versions_are_kept() {
        let mut state = State::default();
        for version in 0..12 {
            let raw = serde_json::json!({ "version": version.to_string() });
            assert!(state.remember(&RemotePack::from_manifest(&raw).unwrap()));
        }
        assert_eq!(
            (state.seen.len(), state.seen[0].version.as_str()),
            (10, "11")
        );
    }
}
