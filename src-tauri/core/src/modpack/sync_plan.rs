use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::PackError;
use super::pack_description::{
    AssetGroup, GroupManifest, ManifestEntry, OverridesManifest, PackDescription,
};
use super::pack_source::{
    ArchiveName, Asset, FetchItem, FileSource, ModsState, PackSource, damaged_jars_status,
};
use super::sync::{Description, SyncRun};
use crate::integrity::file_verifier::ExpectedFile;
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::zip::ZipEntry;

pub(super) struct JarTarget {
    pub(super) entry: ZipEntry,
    pub(super) name: String,
    pub(super) target: PathBuf,
    pub(super) disabled: bool,
}

pub(super) struct JarPlan {
    pub(super) names: Vec<String>,
    pub(super) items: Vec<FetchItem>,
    pub(super) targets: Option<Vec<JarTarget>>,
    pub(super) kept_bytes: u64,
}

pub(super) struct FolderUnpack {
    pub(super) archive: PathBuf,
    pub(super) folder: PathBuf,
}

#[derive(Default)]
pub(super) struct GroupPlan {
    pub(super) items: Vec<FetchItem>,
    pub(super) folders: Vec<FolderUnpack>,
    pub(super) extracted_crc: Vec<(String, u32)>,
    pub(super) kept_bytes: u64,
}

impl SyncRun<'_> {
    fn mods_known(&self, mods_key: &str) -> bool {
        self.installed.mods_key.as_deref() == Some(mods_key) && !self.installed_jars().is_empty()
    }

    pub(super) fn mods_state(
        &self,
        cached: Option<&PackDescription>,
        mods_key: &str,
    ) -> Result<ModsState, PackError> {
        if !self.mods_known(mods_key) {
            return Ok(ModsState::Outdated);
        }
        let expected = cached.and_then(|pack| pack.mods.as_deref());
        Ok(
            match self.damaged_jars(self.installed_jars(), expected)?.len() {
                0 => ModsState::Intact,
                count => ModsState::Damaged(count),
            },
        )
    }

    pub(super) fn is_installed(
        &self,
        description: &PackDescription,
        mods_key: &str,
    ) -> Result<bool, PackError> {
        let mut intact = self.mods_known(mods_key)
            && self
                .damaged_jars(self.installed_jars(), description.mods.as_deref())?
                .is_empty();
        for (group, manifest) in description.present_groups() {
            let same_key = self.installed.groups.of(group).key.as_ref() == Some(&manifest.key);
            intact &= same_key
                && !self.awaits_extraction(group, manifest)?
                && self.group_intact(group, manifest)?;
        }
        if let Some(overrides) = &description.overrides {
            let instance = self.request.instance;
            intact &= self.installed.overrides_key.as_ref() == Some(&overrides.key)
                && instance.config_dir().is_dir()
                && self
                    .verifier
                    .is_intact(&instance.overrides_archive(), &overrides.expected());
        }
        Ok(intact)
    }

    fn awaits_extraction(
        &self,
        group: AssetGroup,
        manifest: &GroupManifest,
    ) -> Result<bool, PackError> {
        let dir = group.dir_in(self.request.instance);
        for entry in manifest.entries.iter().filter(|entry| entry.extract) {
            if self.is_half_extracted(&files::resolve_inside(&dir, entry.installed_name())?) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_half_extracted(&self, folder: &Path) -> bool {
        let journaled = format!("{}/", self.request.instance.relative(folder));
        self.installed.stale.contains(&journaled)
    }

    pub(super) fn group_intact(
        &self,
        group: AssetGroup,
        manifest: &GroupManifest,
    ) -> Result<bool, PackError> {
        let dir = group.dir_in(self.request.instance);
        let mut intact = true;
        for entry in &manifest.entries {
            let target = files::resolve_inside(&dir, entry.installed_name())?;
            intact &= if entry.extract {
                target.is_dir()
            } else if group.is_player_settings(&entry.name) {
                target.exists()
            } else {
                self.verifier.is_intact(&target, &entry.expected())
            };
        }
        Ok(intact)
    }

    pub(super) fn damaged_jars(
        &self,
        names: &[String],
        manifest: Option<&[ManifestEntry]>,
    ) -> Result<Vec<String>, PackError> {
        let expected: HashMap<String, ExpectedFile> = manifest
            .unwrap_or_default()
            .iter()
            .map(|entry| (entry.name.to_lowercase(), entry.expected()))
            .collect();
        let mut damaged = Vec::new();
        for name in names {
            let lower = name.to_lowercase();
            let file = self.installed_jar(name)?;
            let expected = expected.get(&lower).cloned().unwrap_or_default();
            if !self.verifier.is_intact(&file, &expected) {
                damaged.push(name.clone());
            }
        }
        Ok(damaged)
    }

    fn installed_jar(&self, name: &str) -> Result<PathBuf, FileError> {
        if self.request.parked_jars.contains(&name.to_lowercase()) {
            self.request.instance.parked_jar(name)
        } else {
            self.request.instance.active_jar(name)
        }
    }

    pub(super) fn plan_jars(
        &self,
        source: &mut PackSource<'_>,
        description: &PackDescription,
        mods: ModsState,
    ) -> Result<JarPlan, PackError> {
        if mods == ModsState::Intact {
            let names = self.installed_jars();
            let damaged = self.damaged_jars(names, description.mods.as_deref())?;
            if damaged.is_empty() {
                return Ok(JarPlan {
                    names: names.to_vec(),
                    items: Vec::new(),
                    targets: None,
                    kept_bytes: 0,
                });
            }
            self.request
                .feedback
                .status(damaged_jars_status(damaged.len()));
        }
        let targets = self.jar_targets(source.mod_entries()?)?;
        let mut plan = JarPlan {
            names: targets
                .iter()
                .filter(|jar| !jar.disabled)
                .map(|jar| jar.name.clone())
                .collect(),
            items: Vec::new(),
            targets: None,
            kept_bytes: 0,
        };
        for jar in &targets {
            if self
                .verifier
                .matches_zip_entry(&jar.target, jar.entry.size, jar.entry.crc)
            {
                plan.kept_bytes = plan.kept_bytes.saturating_add(jar.entry.size);
                continue;
            }
            let label = if mods != ModsState::Outdated {
                format!("Mod réparé: {}", jar.name)
            } else if jar.disabled {
                self.sync.disabled_label(&jar.name)
            } else {
                format!("+ {}", jar.name)
            };
            plan.items.push(FetchItem {
                source: FileSource::Entry {
                    archive: ArchiveName::Mods,
                    entry: jar.entry.clone(),
                },
                target: jar.target.clone(),
                label: Some(label),
                player_settings: false,
            });
        }
        plan.targets = Some(targets);
        Ok(plan)
    }

    fn jar_targets(&self, entries: Vec<ZipEntry>) -> Result<Vec<JarTarget>, PackError> {
        let instance = self.request.instance;
        let mut seen = HashSet::new();
        let mut jars = Vec::new();
        for entry in entries.into_iter().filter(|entry| !entry.is_directory()) {
            let name = files::file_name(Path::new(&entry.name));
            let lower = name.to_lowercase();
            if !files::is_jar(&name) || !seen.insert(lower.clone()) {
                continue;
            }
            let disabled = self.sync.disables(&lower);
            let target = if disabled {
                files::resolve_inside(&instance.pack_disabled_mods_dir(), &name)?
            } else {
                self.installed_jar(&name)?
            };
            jars.push(JarTarget {
                entry,
                name,
                target,
                disabled,
            });
        }
        if jars.iter().all(|jar| jar.disabled) {
            return Err(PackError::NoJar);
        }
        Ok(jars)
    }

    pub(super) fn plan_groups(
        &self,
        source: &mut PackSource<'_>,
        description: &PackDescription,
        origin: Description,
    ) -> Result<GroupPlan, PackError> {
        let mut plan = GroupPlan::default();
        for (group, manifest) in description.present_groups() {
            let key_changed = self.installed.groups.of(group).key.as_ref() != Some(&manifest.key);
            for entry in &manifest.entries {
                let asset = Asset {
                    group: Some(group),
                    name: &entry.name,
                    sha1: entry.sha1.as_deref(),
                };
                let known = just_read_file(source, asset, origin)?;
                if entry.extract {
                    self.plan_folder(&mut plan, source, asset, entry, known, key_changed)?;
                } else {
                    self.plan_file(&mut plan, source, asset, entry, known)?;
                }
            }
        }
        Ok(plan)
    }

    fn plan_folder(
        &self,
        plan: &mut GroupPlan,
        source: &mut PackSource<'_>,
        asset: Asset<'_>,
        entry: &ManifestEntry,
        known: Option<FileSource>,
        key_changed: bool,
    ) -> Result<(), PackError> {
        let dir = group_dir(asset, self.request.instance);
        let folder = files::resolve_inside(&dir, entry.installed_name())?;
        let key = self.request.instance.relative(&folder);
        let crc = known.as_ref().and_then(FileSource::crc);
        let previous = self.installed.extracted_crc.get(&key).copied();
        if let Some(recorded) = crc.or(previous) {
            plan.extracted_crc.push((key, recorded));
        }
        let stale = if crc.is_some() {
            previous != crc
        } else {
            key_changed
        };
        if folder.is_dir() && !stale && !self.is_half_extracted(&folder) {
            return Ok(());
        }
        let archive = GameInstance::temp_file_in(&dir, &entry.name);
        plan.items.push(FetchItem {
            source: known.map_or_else(|| source.asset_file(asset), Ok)?,
            target: archive.clone(),
            label: None,
            player_settings: false,
        });
        plan.folders.push(FolderUnpack { archive, folder });
        Ok(())
    }

    fn plan_file(
        &self,
        plan: &mut GroupPlan,
        source: &mut PackSource<'_>,
        asset: Asset<'_>,
        entry: &ManifestEntry,
        known: Option<FileSource>,
    ) -> Result<(), PackError> {
        let target = files::resolve_inside(&group_dir(asset, self.request.instance), &entry.name)?;
        let player_settings = asset
            .group
            .is_some_and(|group| group.is_player_settings(&entry.name));
        let crc = known.as_ref().and_then(FileSource::crc);
        let current = if player_settings {
            self.request.player_settings.keep_settings(&target, crc)
        } else if let Some(crc) = crc {
            self.verifier.matches_zip_entry(&target, entry.size, crc)
        } else {
            self.verifier.is_intact(&target, &entry.expected())
        };
        if current {
            plan.kept_bytes = plan.kept_bytes.saturating_add(entry.size);
            return Ok(());
        }
        plan.items.push(FetchItem {
            source: known.map_or_else(|| source.asset_file(asset), Ok)?,
            target,
            label: Some(format!("+ {}", entry.name)),
            player_settings,
        });
        Ok(())
    }

    pub(super) fn plan_overrides(
        &self,
        source: &mut PackSource<'_>,
        manifest: Option<&OverridesManifest>,
        origin: Description,
    ) -> Result<Option<FetchItem>, PackError> {
        let Some(manifest) = manifest else {
            return Ok(None);
        };
        let instance = self.request.instance;
        let archive = instance.overrides_archive();
        let asset = Asset {
            group: None,
            name: &manifest.name,
            sha1: manifest.sha1.as_deref(),
        };
        let known = just_read_file(source, asset, origin)?;
        let current = known.as_ref().and_then(FileSource::crc).map_or_else(
            || self.verifier.is_intact(&archive, &manifest.expected()),
            |crc| {
                self.verifier
                    .matches_zip_entry(&archive, manifest.size, crc)
            },
        );
        if current {
            return Ok(None);
        }
        Ok(Some(FetchItem {
            source: known.map_or_else(|| source.asset_file(asset), Ok)?,
            target: instance.temp_file(&manifest.name),
            label: None,
            player_settings: false,
        }))
    }
}

fn just_read_file(
    source: &mut PackSource<'_>,
    asset: Asset<'_>,
    origin: Description,
) -> Result<Option<FileSource>, PackError> {
    match origin {
        Description::Known => Ok(None),
        Description::JustRead => source.asset_file(asset).map(Some),
    }
}

fn group_dir(asset: Asset<'_>, instance: &GameInstance) -> PathBuf {
    asset.group.map_or_else(
        || instance.dir().to_path_buf(),
        |group| group.dir_in(instance),
    )
}
