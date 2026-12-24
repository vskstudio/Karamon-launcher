use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use reqwest::header::{CONTENT_LENGTH, ETAG, HeaderMap, HeaderName, LAST_MODIFIED};
use serde_json::Value;

use super::PackError;
use super::installed_pack::{InstalledGroup, InstalledPack, InstalledPackRead};
use super::overrides_installer::install_overrides;
use super::pack_cleanup::{Installation, PackCleanup, keep_player_jars};
use super::pack_description::{
    ASSETS_ZIP, AssetGroup, MODS_ZIP, OverridesManifest, PackDescription, PerGroup,
};
use super::pack_source::{
    DownloadedSource, FetchItem, LooseSource, PackSource, RangedOpening, RangedSource, SourceNeeds,
};
use super::sync_plan::{FolderUnpack, GroupPlan, JarPlan, JarTarget};
use crate::integrity::file_verifier::{FileVerifier, Verification};
use crate::shared::client_options::ClientOptions;
use crate::shared::digest::{Algorithm, file_digest};
use crate::shared::fabric_version::FabricVersion;
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::github_pack::{GitHubFreshness, asset_freshness, with_trailing_slash};
use crate::shared::http::{HttpClient, RequestOptions};
use crate::shared::zip::{Durability, ExtractOptions, extract_zip_to_dir};

const PACK_JSON: &str = "pack.json";
const PACK_JSON_TIMEOUT: Duration = Duration::from_secs(8);
const KIBI: u64 = 1024;
const MEBI: u64 = KIBI * KIBI;
const GIBI: u64 = MEBI * KIBI;
const PREPARED_SHARE: f64 = 0.55;
const FETCHED: f64 = 0.93;

pub(crate) trait PlayerSettingsKeeper: Sync {
    fn set_revision(&self, revision: u64);
    fn keep_settings(&self, target: &Path, pack_crc: Option<u32>) -> bool;
    fn settings_installed(&self, target: &Path, pack_crc: Option<u32>);
    fn is_pack_version(&self, target: &Path) -> bool;
}

#[derive(Clone, Copy)]
pub(crate) struct SyncRequest<'run> {
    pub(crate) base_url: &'run str,
    pub(crate) instance: &'run GameInstance,
    pub(crate) parked_jars: &'run HashSet<String>,
    pub(crate) player_settings: &'run dyn PlayerSettingsKeeper,
    pub(crate) verification: Verification,
    pub(crate) feedback: Feedback<'run>,
}

impl fmt::Debug for SyncRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyncRequest")
            .field("base_url", &self.base_url)
            .field("instance", &self.instance)
            .field("verification", &self.verification)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SyncResult {
    pub(crate) damaged: Vec<String>,
    pub(crate) client_options: Option<ClientOptions>,
    pub(crate) pack_jars: HashSet<String>,
}

#[derive(Debug)]
pub(crate) struct ModpackSync<'http> {
    http: &'http HttpClient,
    disabled_jar_prefixes: Vec<String>,
    disabled_jar_reason: &'http str,
    fallback_client_options: Option<ClientOptions>,
}

impl<'http> ModpackSync<'http> {
    pub(crate) fn new(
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

    pub(crate) fn sync(&self, request: SyncRequest<'_>) -> Result<SyncResult, PackError> {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Description {
    Known,
    JustRead,
}

struct Keys {
    mods: String,
    assets: Option<String>,
    fabric: Option<FabricVersion>,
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
            verifier: FileVerifier::new(request.instance, request.verification),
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
        feedback.status(match self.request.verification {
            Verification::Everything => "Vérification complète des fichiers du pack...",
            Verification::Changes => "Vérification du pack...",
        });
        feedback.progress(0.02);
        let outcome = self.keys().and_then(|keys| match &keys.assets {
            Some(assets) => self.run_with_assets_zip(&keys, assets),
            None => self.run_loose(&keys),
        });
        if let Err(cause) = self.verifier.save() {
            feedback.status(format!("Cache de vérification non enregistré : {cause}"));
        }
        outcome
    }

    fn keys(&self) -> Result<Keys, PackError> {
        let mods = self.remote_key(MODS_ZIP)?.ok_or(PackError::NoKey)?;
        Ok(Keys {
            mods,
            assets: self.remote_key(ASSETS_ZIP).ok().flatten(),
            fabric: self.fabric(),
        })
    }

    fn fabric(&self) -> Option<FabricVersion> {
        let published = self
            .sync
            .http
            .get_json_with::<Value>(
                &format!("{}{PACK_JSON}", self.base),
                &RequestOptions::default().total(PACK_JSON_TIMEOUT),
            )
            .ok()
            .and_then(|manifest| FabricVersion::parse(manifest.get("loaderVersion")?.as_str()?));
        if published.is_none() {
            self.request.feedback.status(
                "Version de Fabric du pack illisible sur le serveur : la dernière connue est gardée.",
            );
        }
        published.or_else(|| self.installed.fabric.clone())
    }

    fn remote_key(&self, name: &str) -> Result<Option<String>, PackError> {
        let url = format!("{}{name}", self.base);
        let github = match asset_freshness(self.sync.http, &url) {
            GitHubFreshness::Found(key) => return Ok(Some(key)),
            GitHubFreshness::Unknown(reason) => Some(reason),
            GitHubFreshness::NotGitHub => None,
        };
        let http = self.sync.http;
        http.retry_refusals(|| http.head(&url, &RequestOptions::default()))
            .map(|headers| header_key(&headers))
            .map_err(|source| PackError::Unreachable { source, github })
    }

    fn run_loose(&self, keys: &Keys) -> Result<SyncResult, PackError> {
        let mut source = PackSource::Loose(LooseSource::new(self.downloaded_source()));
        let description = source.describe()?;
        if self.is_installed(&description, &keys.mods)? {
            return Ok(self.already_installed(&description, keys));
        }
        self.update(source, Some(&description), Description::JustRead, keys)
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
            return Ok(self.already_installed(cached, keys));
        }
        let origin = if cached.is_some() {
            Description::Known
        } else {
            Description::JustRead
        };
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
                match self.update(PackSource::Ranged(*ranged), cached, origin, keys) {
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
            origin,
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

    fn already_installed(&self, description: &PackDescription, keys: &Keys) -> SyncResult {
        let client_options = self.announce_options(description);
        let stale = self.clean_up(&self.installed, Installation::Complete);
        if stale != self.installed.stale || keys.fabric != self.installed.fabric {
            self.save(InstalledPack {
                fabric: keys.fabric.clone(),
                stale,
                ..self.installed.clone()
            });
        }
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
        origin: Description,
        keys: &Keys,
    ) -> Result<SyncResult, PackError> {
        let feedback = self.request.feedback;
        let mods = self.mods_state(cached, &keys.mods)?;
        let downloaded = AtomicBool::new(false);
        source.prepare(
            SourceNeeds {
                mods,
                assets: cached.is_none(),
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

        let jars = self.plan_jars(&mut source, &description, mods)?;
        let groups = self.plan_groups(&mut source, &description, origin)?;
        let overrides = self.plan_overrides(&mut source, description.overrides.as_ref(), origin)?;
        let fetched_to = overrides.as_ref().map(|item| item.target.clone());
        let journal = self.journal(&jars, &groups);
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
        if !items.is_empty() {
            self.save(InstalledPack {
                stale: journal,
                ..self.installed.clone()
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

        let overrides_summary = self.install_overrides(
            description.overrides.as_ref(),
            fetched_to.as_deref(),
            origin,
        )?;
        let pack_jars = lower_set(&jars.names);
        let summary = format!(
            "Pack synchronisé: {} mods{}{overrides_summary}",
            jars.names.len(),
            group_counts(&description)
        );
        let sent = bytes.map_or_else(String::new, |bytes| {
            format!(" ({} téléchargés)", format_bytes(bytes))
        });
        self.settle(
            description,
            keys,
            jars.names,
            jars.targets.as_deref(),
            groups.extracted_crc,
        )?;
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
            let options = ExtractOptions {
                strip_common_top_level_folder: true,
                durability: Durability::Synced,
                ..ExtractOptions::default()
            };
            files::replace_tree(folder, |partial| {
                extract_zip_to_dir(archive, partial, options)
            })?;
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
        origin: Description,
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
        if fetched_to.is_none()
            && origin == Description::Known
            && same_key
            && instance.config_dir().is_dir()
        {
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

    fn settle(
        &self,
        description: PackDescription,
        keys: &Keys,
        jar_names: Vec<String>,
        targets: Option<&[JarTarget]>,
        extracted_crc: Vec<(String, u32)>,
    ) -> Result<(), PackError> {
        let feedback = self.request.feedback;
        let still = self.damaged_jars(&jar_names, description.mods.as_deref())?;
        if !still.is_empty() {
            feedback.status(format!(
                "Attention: {} ne correspond(ent) pas au manifeste du pack.",
                still.join(", ")
            ));
        }
        let installation = if self.is_complete(&description, targets, &still)? {
            Installation::Complete
        } else {
            feedback
                .status("Pack incomplet : les fichiers de la version précédente sont conservés.");
            Installation::Incomplete
        };
        let disabled_jars = targets.map(|targets| {
            let disabled = targets.iter().filter(|jar| jar.disabled);
            disabled.map(|jar| jar.name.clone()).collect()
        });
        let mut next = self.next_pack(description, keys, jar_names, disabled_jars, extracted_crc);
        next.stale = self.clean_up(&next, installation);
        if installation == Installation::Complete && targets.is_some() {
            keep_player_jars(self.request.instance, &next, feedback);
        }
        self.save(next);
        Ok(())
    }

    fn journal(&self, jars: &JarPlan, groups: &GroupPlan) -> Vec<String> {
        let instance = self.request.instance;
        let archives: HashSet<&Path> = groups
            .folders
            .iter()
            .map(|unpack| unpack.archive.as_path())
            .collect();
        let files = jars
            .items
            .iter()
            .chain(&groups.items)
            .filter(|item| !archives.contains(item.target.as_path()))
            .map(|item| instance.relative(&item.target));
        let folders = groups
            .folders
            .iter()
            .map(|unpack| format!("{}/", instance.relative(&unpack.folder)));
        let mut journal: BTreeSet<String> = self.installed.stale.iter().cloned().collect();
        journal.extend(files.chain(folders));
        journal.into_iter().collect()
    }

    fn is_complete(
        &self,
        description: &PackDescription,
        targets: Option<&[JarTarget]>,
        damaged: &[String],
    ) -> Result<bool, PackError> {
        let mut complete = targets.map_or(damaged.is_empty(), |targets| {
            targets.iter().all(|jar| {
                self.verifier
                    .matches_zip_entry(&jar.target, jar.entry.size, jar.entry.crc)
            })
        });
        for (group, manifest) in description.present_groups() {
            complete &= self.group_intact(group, manifest)?;
        }
        Ok(complete)
    }

    fn clean_up(&self, next: &InstalledPack, installed: Installation) -> Vec<String> {
        PackCleanup {
            instance: self.request.instance,
            verifier: &self.verifier,
            player_settings: self.request.player_settings,
            feedback: self.request.feedback,
            previous: &self.installed,
            next,
            installed,
        }
        .remove_stale_files()
    }

    fn next_pack(
        &self,
        description: PackDescription,
        keys: &Keys,
        jar_names: Vec<String>,
        disabled_jars: Option<Vec<String>>,
        extracted_crc: Vec<(String, u32)>,
    ) -> InstalledPack {
        let mut all_crc = self.installed.extracted_crc.clone();
        all_crc.extend(extracted_crc);
        InstalledPack {
            mods_key: Some(keys.mods.clone()),
            jar_names: Some(jar_names),
            disabled_jars: disabled_jars.or_else(|| self.installed.disabled_jars.clone()),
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
            fabric: keys.fabric.clone(),
            description: Some(description),
            stale: Vec::new(),
        }
    }

    fn save(&self, pack: InstalledPack) {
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
    let counts = AssetGroup::ALL.iter().map(|&group| {
        let manifest = description.groups.of(group).as_ref();
        let count = manifest.map_or(0, |found| found.entries.len());
        format!(", {count} {}", group.count_label())
    });
    counts.collect()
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
