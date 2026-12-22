use std::collections::HashSet;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use reqwest::header::{CONTENT_LENGTH, ETAG, HeaderMap, HeaderName, LAST_MODIFIED};

use super::PackError;
use super::installed_pack::{InstalledGroup, InstalledPack, InstalledPackRead};
use super::overrides_installer::install_overrides;
use super::pack_description::{
    ASSETS_ZIP, AssetGroup, MODS_ZIP, OverridesManifest, PackDescription, PerGroup,
};
use super::pack_source::{
    DownloadedSource, FetchItem, LooseSource, PackSource, RangedOpening, RangedSource, SourceNeeds,
};
use super::sync_plan::FolderUnpack;
use crate::integrity::file_verifier::FileVerifier;
use crate::shared::client_options::ClientOptions;
use crate::shared::digest::{Algorithm, file_digest};
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::github_pack::{GitHubFreshness, asset_freshness};
use crate::shared::http::{HttpClient, RequestOptions};
use crate::shared::zip::{ExtractOptions, extract_zip_to_dir};

const KIBI: u64 = 1024;
const MEBI: u64 = KIBI * KIBI;
const GIBI: u64 = MEBI * KIBI;
const PREPARED_SHARE: f64 = 0.55;
const FETCHED: f64 = 0.93;

pub trait PlayerSettingsKeeper: Sync {
    fn set_revision(&self, revision: u64);
    fn keep_settings(&self, target: &Path, pack_crc: Option<u32>) -> bool;
    fn settings_installed(&self, target: &Path, pack_crc: Option<u32>);
}

#[derive(Clone, Copy)]
pub struct SyncRequest<'run> {
    pub base_url: &'run str,
    pub instance: &'run GameInstance,
    pub parked_jars: &'run HashSet<String>,
    pub player_settings: &'run dyn PlayerSettingsKeeper,
    pub verify_all: bool,
    pub feedback: Feedback<'run>,
}

impl fmt::Debug for SyncRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncRequest")
            .field("base_url", &self.base_url)
            .field("instance", &self.instance)
            .field("verify_all", &self.verify_all)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncResult {
    pub damaged: Vec<String>,
    pub client_options: Option<ClientOptions>,
    pub pack_jars: HashSet<String>,
}

#[derive(Debug)]
pub struct ModpackSync<'http> {
    http: &'http HttpClient,
    disabled_jar_prefixes: Vec<String>,
    disabled_jar_reason: &'http str,
    fallback_client_options: Option<ClientOptions>,
}

impl<'http> ModpackSync<'http> {
    pub fn new(
        http: &'http HttpClient,
        disabled_jar_prefixes: &[String],
        disabled_jar_reason: &'http str,
        fallback_client_options: Option<ClientOptions>,
    ) -> Self {
        Self {
            http,
            disabled_jar_prefixes: disabled_jar_prefixes
                .iter()
                .map(|prefix| prefix.to_lowercase())
                .collect(),
            disabled_jar_reason,
            fallback_client_options,
        }
    }

    pub fn sync(&self, request: SyncRequest<'_>) -> Result<SyncResult, PackError> {
        let base = with_trailing_slash(request.base_url);
        match SyncRun::new(self, request, &base).run() {
            Err(cause) if cause.pack_changed() => {}
            outcome => return outcome,
        }
        request.feedback.status(
            "Le pack a été mis à jour sur le serveur pendant la synchronisation, nouvelle vérification...",
        );
        match SyncRun::new(self, request, &base).run() {
            Err(cause) if cause.pack_changed() => Err(PackError::Unstable),
            outcome => outcome,
        }
    }

    pub(super) fn disables(&self, jar: &str) -> bool {
        self.disabled_jar_prefixes
            .iter()
            .any(|prefix| jar.starts_with(prefix))
    }

    pub(super) fn disabled_label(&self, jar: &str) -> String {
        format!("Mod client désactivé ({}): {jar}", self.disabled_jar_reason)
    }
}

struct Keys {
    mods: String,
    assets: Option<String>,
}

pub(super) struct SyncRun<'run> {
    pub(super) sync: &'run ModpackSync<'run>,
    pub(super) request: SyncRequest<'run>,
    base: &'run str,
    pub(super) verifier: FileVerifier,
    pub(super) installed: InstalledPack,
}

impl<'run> SyncRun<'run> {
    fn new(sync: &'run ModpackSync<'run>, request: SyncRequest<'run>, base: &'run str) -> Self {
        let installed = match InstalledPack::read(request.instance) {
            InstalledPackRead::Read(pack) => *pack,
            InstalledPackRead::Nothing => InstalledPack::default(),
            InstalledPackRead::Unreadable(reason) => {
                request.feedback.status(format!(
                    "État de la dernière synchronisation illisible ({reason}) : le pack est vérifié en entier."
                ));
                InstalledPack::default()
            }
        };
        Self {
            sync,
            request,
            base,
            verifier: FileVerifier::new(request.instance, request.verify_all),
            installed,
        }
    }

    fn run(&self) -> Result<SyncResult, PackError> {
        let SyncRequest {
            instance, feedback, ..
        } = self.request;
        for dir in [
            instance.mods_dir(),
            instance.resource_packs_dir(),
            instance.shader_packs_dir(),
        ] {
            files::create_dirs(&dir)?;
        }
        let leftovers = instance.remove_leftover_temp_files();
        if leftovers > 0 {
            feedback.status(format!(
                "{leftovers} fichier(s) temporaire(s) d'une synchronisation interrompue supprimé(s)."
            ));
        }
        feedback.status(if self.request.verify_all {
            "Vérification complète des fichiers du pack..."
        } else {
            "Vérification du pack..."
        });
        feedback.progress(0.02);
        let outcome = self.keys().and_then(|keys| match &keys.assets {
            Some(assets) => self.run_with_assets_zip(&keys, assets),
            None => self.run_loose(&keys),
        });
        if let Some(failure) = self.verifier.save() {
            feedback.status(format!("Cache de vérification non enregistré : {failure}"));
        }
        outcome
    }

    fn keys(&self) -> Result<Keys, PackError> {
        let mods = self
            .remote_key(MODS_ZIP)
            .map_err(PackError::Unreachable)?
            .ok_or(PackError::NoKey)?;
        Ok(Keys {
            mods,
            assets: self.remote_key(ASSETS_ZIP).ok().flatten(),
        })
    }

    fn remote_key(&self, name: &str) -> Result<Option<String>, String> {
        let url = format!("{}{name}", self.base);
        let github = match asset_freshness(self.sync.http, &url) {
            GitHubFreshness::Found(key) => return Ok(Some(key)),
            GitHubFreshness::Unknown(reason) => format!(" ; {reason}"),
            GitHubFreshness::NotGitHub => String::new(),
        };
        self.sync
            .http
            .head(&url, &RequestOptions::default())
            .map(|headers| header_key(&headers))
            .map_err(|cause| format!("{cause}{github}"))
    }

    fn run_loose(&self, keys: &Keys) -> Result<SyncResult, PackError> {
        let mut source = PackSource::Loose(LooseSource::new(self.downloaded_source()));
        let description = source.describe()?;
        if self.is_installed(&description, &keys.mods)? {
            return Ok(self.already_installed(&description));
        }
        self.update(source, Some(&description), true, keys)
    }

    fn run_with_assets_zip(&self, keys: &Keys, assets_key: &str) -> Result<SyncResult, PackError> {
        let cached = self
            .installed
            .description
            .as_ref()
            .filter(|_| self.installed.assets_key.as_deref() == Some(assets_key));
        if let Some(cached) = cached
            && self.is_installed(cached, &keys.mods)?
        {
            return Ok(self.already_installed(cached));
        }
        let feedback = self.request.feedback;
        feedback.status("Comparaison du pack avec les fichiers installés...");
        let refusal = match RangedSource::open(
            self.sync.http,
            self.base,
            self.request.instance,
            &keys.mods,
            assets_key,
        )? {
            RangedOpening::Refused(reason) => reason,
            RangedOpening::Opened(ranged) => {
                match self.update(PackSource::Ranged(*ranged), cached, cached.is_none(), keys) {
                    Err(cause) if cause.range_unsupported() => Some(cause.to_string()),
                    outcome => return outcome,
                }
            }
        };
        if let Some(reason) = refusal {
            feedback.status(format!(
                "Téléchargement partiel impossible ({reason}), téléchargement complet..."
            ));
        }
        self.update(
            PackSource::Downloaded(self.downloaded_source()),
            cached,
            cached.is_none(),
            keys,
        )
    }

    fn downloaded_source(&self) -> DownloadedSource<'run> {
        DownloadedSource::new(
            self.sync.http,
            self.base,
            self.request.instance,
            self.request.feedback,
        )
    }

    fn already_installed(&self, description: &PackDescription) -> SyncResult {
        let client_options = self.announce_options(description);
        self.request
            .feedback
            .status("Pack déjà à jour, aucun téléchargement nécessaire.");
        self.request.feedback.progress(1.0);
        SyncResult {
            damaged: self.verifier.damaged(),
            client_options,
            pack_jars: lower_set(self.installed_jars()),
        }
    }

    fn announce_options(&self, description: &PackDescription) -> Option<ClientOptions> {
        let options = description
            .client_options
            .as_ref()
            .or(self.installed.client_options.as_ref())
            .or(self.sync.fallback_client_options.as_ref());
        self.request
            .player_settings
            .set_revision(options.map_or(0, |options| options.shader_revision));
        options.cloned()
    }

    pub(super) fn installed_jars(&self) -> &[String] {
        self.installed.jar_names.as_deref().unwrap_or_default()
    }

    fn update(
        &self,
        mut source: PackSource<'_>,
        cached: Option<&PackDescription>,
        fresh: bool,
        keys: &Keys,
    ) -> Result<SyncResult, PackError> {
        let feedback = self.request.feedback;
        let mods_known = self.mods_known(&keys.mods);
        let known_damage = if mods_known {
            let expected = cached.and_then(|pack| pack.mods.as_deref());
            self.damaged_jars(self.installed_jars(), expected)?.len()
        } else {
            0
        };
        let refresh = !mods_known || known_damage > 0;
        let downloaded = AtomicBool::new(false);
        source.prepare(
            SourceNeeds {
                mods: refresh,
                assets: cached.is_none(),
                damaged_jars: known_damage,
            },
            &|done| {
                downloaded.store(true, Ordering::Relaxed);
                feedback.progress(0.05 + done * PREPARED_SHARE);
            },
        )?;
        let description = match cached {
            Some(cached) => cached.clone(),
            None => source.describe()?,
        };
        let client_options = self.announce_options(&description);

        let jars = self.plan_jars(&mut source, &description, mods_known, refresh)?;
        let groups = self.plan_groups(&mut source, &description, fresh)?;
        let overrides = self.plan_overrides(&mut source, description.overrides.as_ref(), fresh)?;
        let fetched_to = overrides.as_ref().map(|item| item.target.clone());
        let items: Vec<FetchItem> = jars
            .items
            .into_iter()
            .chain(groups.items)
            .chain(overrides)
            .collect();
        let bytes = source.bytes_for(&items);
        if let Some(bytes) = bytes {
            feedback.status(if items.is_empty() {
                "Tous les fichiers du pack sont déjà installés.".to_owned()
            } else {
                format!(
                    "{} fichier(s) à mettre à jour, {} à télécharger ({} déjà installés).",
                    items.len(),
                    format_bytes(bytes),
                    format_bytes(jars.kept_bytes.saturating_add(groups.kept_bytes))
                )
            });
        }
        let start = if downloaded.into_inner() { 0.62 } else { 0.08 };
        let fetched = source
            .fetch(
                &items,
                &|done| feedback.progress(start + done * (FETCHED - start)),
                &|item| self.fetched(item),
            )
            .and_then(|()| self.unpack_folders(&groups.folders));
        for unpack in &groups.folders {
            files::remove_file(&unpack.archive)?;
        }
        fetched?;
        drop(source);

        let overrides_summary =
            self.install_overrides(description.overrides.as_ref(), fetched_to.as_deref(), fresh)?;
        if jars.refreshed {
            self.remove_extra_jars(&jars.names)?;
        }
        for (group, manifest) in description.present_groups() {
            self.remove_dropped(
                group,
                &manifest.plain_files(),
                &manifest.extracted_folders(),
            )?;
        }
        let still = self.damaged_jars(&jars.names, description.mods.as_deref())?;
        if !still.is_empty() {
            feedback.status(format!(
                "Attention: {} ne correspond(ent) pas au manifeste du pack.",
                still.join(", ")
            ));
        }

        let pack_jars = lower_set(&jars.names);
        let summary = format!(
            "Pack synchronisé: {} mods{}{overrides_summary}",
            jars.names.len(),
            group_counts(&description)
        );
        let sent = bytes.map_or_else(String::new, |bytes| {
            format!(" ({} téléchargés)", format_bytes(bytes))
        });
        self.record(description, keys, jars.names, groups.extracted_crc);
        feedback.progress(0.98);
        feedback.status(format!("{summary}{sent}."));
        feedback.progress(1.0);
        Ok(SyncResult {
            damaged: self.verifier.damaged(),
            client_options,
            pack_jars,
        })
    }

    fn fetched(&self, item: &FetchItem) {
        let crc = item.source.crc();
        if let Some(label) = &item.label {
            if let Some(crc) = crc {
                self.verifier.remember(&item.target, crc);
            }
            self.request.feedback.status(label);
        }
        if item.player_settings {
            self.request
                .player_settings
                .settings_installed(&item.target, crc);
        }
    }

    fn unpack_folders(&self, folders: &[FolderUnpack]) -> Result<(), PackError> {
        for FolderUnpack { archive, folder } in folders {
            files::remove_tree(folder)?;
            let options = ExtractOptions {
                strip_common_top_level_folder: true,
                durable: true,
                ..ExtractOptions::default()
            };
            extract_zip_to_dir(archive, folder, options)?;
            self.request
                .feedback
                .status(format!("+ {}/", files::file_name(folder)));
        }
        Ok(())
    }

    fn install_overrides(
        &self,
        manifest: Option<&OverridesManifest>,
        fetched_to: Option<&Path>,
        fresh: bool,
    ) -> Result<String, PackError> {
        let Some(manifest) = manifest else {
            return Ok(String::new());
        };
        let instance = self.request.instance;
        let archive = instance.overrides_archive();
        if let Some(fetched_to) = fetched_to {
            let moved = assert_matches_manifest(fetched_to, manifest)
                .and_then(|()| Ok(files::rename(fetched_to, &archive)?));
            files::remove_file(fetched_to)?;
            moved?;
        }
        let same_key = self.installed.overrides_key.as_ref() == Some(&manifest.key);
        if fetched_to.is_none() && !fresh && same_key && instance.config_dir().is_dir() {
            return Ok(String::new());
        }
        self.request
            .feedback
            .status("Installation des configs du pack...");
        let result = install_overrides(&archive, instance.dir())?;
        self.request.feedback.status(format!(
            "Configs du pack: {} écrit(s), {} conservé(s).",
            result.written, result.kept
        ));
        Ok(format!(", {} fichier(s) de config", result.written))
    }

    fn remove_extra_jars(&self, kept: &[String]) -> Result<(), PackError> {
        let kept = lower_set(kept);
        let mods_dir = self.request.instance.mods_dir();
        for file in files::names_in(&mods_dir) {
            let lower = file.to_lowercase();
            if files::is_jar(&file) && !kept.contains(&lower) {
                files::remove_file(&mods_dir.join(&file))?;
                self.request
                    .feedback
                    .status(format!("Mod supprimé: {file}"));
            }
        }
        Ok(())
    }

    fn remove_dropped(
        &self,
        group: AssetGroup,
        kept_files: &[String],
        kept_folders: &[String],
    ) -> Result<(), PackError> {
        let dir = group.dir_in(self.request.instance);
        let installed = self.installed.groups.of(group);
        let label = group.removed_label();
        let dropped = |before: Option<&Vec<String>>, kept: &[String]| {
            let kept = lower_set(kept);
            before
                .into_iter()
                .flatten()
                .filter(|name| !kept.contains(&name.to_lowercase()))
                .filter_map(|name| Some((name.clone(), files::resolve_inside(&dir, name).ok()?)))
                .filter(|(_, path)| *path != dir)
                .collect::<Vec<_>>()
        };
        for (name, path) in dropped(installed.shipped.as_ref(), kept_files) {
            if path.is_file() {
                files::remove_file(&path)?;
                self.request.feedback.status(format!("{label}: {name}"));
            }
        }
        for (name, path) in dropped(installed.folders.as_ref(), kept_folders) {
            if path.is_dir() {
                files::remove_tree(&path)?;
                self.request.feedback.status(format!("{label}: {name}/"));
            }
        }
        Ok(())
    }

    fn record(
        &self,
        description: PackDescription,
        keys: &Keys,
        jar_names: Vec<String>,
        extracted_crc: Vec<(String, u32)>,
    ) {
        let mut all_crc = self.installed.extracted_crc.clone();
        all_crc.extend(extracted_crc);
        let pack = InstalledPack {
            mods_key: Some(keys.mods.clone()),
            jar_names: Some(jar_names),
            assets_key: keys.assets.clone(),
            groups: PerGroup::from_fn(|group| {
                description.groups.of(group).as_ref().map_or_else(
                    || self.installed.groups.of(group).clone(),
                    |manifest| InstalledGroup {
                        key: Some(manifest.key.clone()),
                        folders: Some(manifest.extracted_folders()),
                        shipped: Some(manifest.plain_files()),
                    },
                )
            }),
            overrides_key: description
                .overrides
                .as_ref()
                .map(|overrides| overrides.key.clone())
                .or_else(|| self.installed.overrides_key.clone()),
            extracted_crc: all_crc,
            client_options: description
                .client_options
                .clone()
                .or_else(|| self.installed.client_options.clone()),
            description: Some(description),
        };
        if let Err(cause) = pack.write(self.request.instance) {
            self.request.feedback.status(format!(
                "Attention: état de la synchronisation non enregistré ({cause})."
            ));
        }
    }
}

fn assert_matches_manifest(file: &Path, manifest: &OverridesManifest) -> Result<(), PackError> {
    let actual = files::size(file).unwrap_or(0);
    if actual != manifest.size {
        return Err(PackError::WrongSize {
            name: manifest.name.clone(),
            actual,
            expected: manifest.size,
        });
    }
    if let Some(sha1) = &manifest.sha1
        && file_digest(file, Algorithm::Sha1)? != *sha1
    {
        return Err(PackError::WrongDigest(manifest.name.clone()));
    }
    Ok(())
}

fn header_key(headers: &HeaderMap) -> Option<String> {
    let text = |name: HeaderName| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    };
    text(ETAG)
        .or_else(|| text(LAST_MODIFIED))
        .or_else(|| text(CONTENT_LENGTH).map(|length| format!("len-{length}")))
}

fn group_counts(description: &PackDescription) -> String {
    let counts = AssetGroup::ALL.map(|group| {
        let manifest = description.groups.of(group).as_ref();
        let count = manifest.map_or(0, |found| found.entries.len());
        format!(", {count} {}", group.count_label())
    });
    counts.concat()
}

fn with_trailing_slash(url: &str) -> String {
    format!("{}/", url.strip_suffix('/').unwrap_or(url))
}

pub(super) fn lower_set(names: &[String]) -> HashSet<String> {
    names.iter().map(|name| name.to_lowercase()).collect()
}

fn format_bytes(count: u64) -> String {
    let rounded = |amount: u64, unit: u64| {
        let raised = amount.saturating_add(unit / 2);
        raised.checked_div(unit).unwrap_or_default()
    };
    let tenths = |unit: u64| {
        let tenths = rounded(count.saturating_mul(10), unit);
        format!("{}.{}", tenths / 10, tenths % 10)
    };
    if count >= GIBI {
        format!("{} Go", tenths(GIBI))
    } else if count >= MEBI.saturating_mul(10) {
        format!("{} Mo", rounded(count, MEBI))
    } else if count >= MEBI {
        format!("{} Mo", tenths(MEBI))
    } else {
        format!("{} Ko", rounded(count, KIBI).max(1))
    }
}

#[cfg(test)]
mod tests;
