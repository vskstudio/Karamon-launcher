use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use thiserror::Error;

use super::installed_pack::InstalledPack;
use super::pack_description::AssetGroup;
use super::sync::{PlayerSettingsKeeper, lower_set};
use crate::integrity::file_verifier::FileVerifier;
use crate::modtoggles::mod_toggles::read_mod_id;
use crate::shared::feedback::Feedback;
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::{GameInstance, PARKED_JAR_SUFFIX};
use crate::shared::safe_remove::{Expected, REDIRECTED, Removal, is_really_inside, remove_inside};

const MODS: &str = "mods/";
const DISABLED_MODS: &str = "mods/mods-disabled/";
const MOD_REMOVED: &str = "Mod supprimé";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Installation {
    Complete,
    Incomplete,
}

pub(super) struct PackCleanup<'run> {
    pub(super) instance: &'run GameInstance,
    pub(super) verifier: &'run FileVerifier,
    pub(super) player_settings: &'run dyn PlayerSettingsKeeper,
    pub(super) feedback: Feedback<'run>,
    pub(super) previous: &'run InstalledPack,
    pub(super) next: &'run InstalledPack,
    pub(super) installed: Installation,
}

impl PackCleanup<'_> {
    pub(super) fn remove_stale_files(&self) -> Vec<String> {
        let current: Vec<String> = pack_paths(self.next)
            .iter()
            .map(|path| path.to_lowercase())
            .collect();
        let mut journal: BTreeSet<String> = pack_paths(self.previous).into_iter().collect();
        journal.extend(self.previous.stale.iter().cloned());
        let mut candidates = journal.clone();
        candidates.extend(self.verifier.untouched_files());
        candidates
            .into_iter()
            .filter(|path| !is_current(path, &current))
            .filter_map(|path| {
                let place = place_of(&path, self.next)?;
                if self.installed == Installation::Complete && place.content_known {
                    self.remove(&path, &place)
                } else if journal.contains(&path) {
                    self.postpone(&path, &place)
                } else {
                    None
                }
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    fn remove(&self, path: &str, place: &Place<'_>) -> Option<String> {
        let target = self.instance.dir().join(path);
        if place.player_settings
            && exists(&target)
            && !self.player_settings.is_pack_version(&target)
        {
            self.feedback
                .status(format!("Réglages du joueur conservés: {}", place.name));
            return None;
        }
        let expected = if path.ends_with('/') {
            Expected::Folder
        } else {
            Expected::File
        };
        match remove_inside(self.instance.dir(), &target, expected) {
            Removal::Absent => None,
            Removal::Removed => {
                self.verifier.forget(&target);
                self.feedback
                    .status(format!("{}: {}", place.removed_label, place.name));
                None
            }
            Removal::Foreign(reason) => {
                self.feedback.status(format!("Conservé ({reason}): {path}"));
                None
            }
            Removal::Failed(reason) => {
                self.feedback.status(format!(
                    "Nettoyage reporté à la prochaine synchronisation: {path} ({reason})"
                ));
                Some(path.to_owned())
            }
        }
    }

    fn postpone(&self, path: &str, place: &Place<'_>) -> Option<String> {
        if !exists(&self.instance.dir().join(path)) {
            return None;
        }
        let replaced = self.installed == Installation::Incomplete && is_loaded_jar(path);
        if replaced && set_aside(self.instance, place.name).is_ok() {
            return Some(format!("{path}{PARKED_JAR_SUFFIX}"));
        }
        Some(path.to_owned())
    }
}

pub(super) fn keep_player_jars(
    instance: &GameInstance,
    pack: &InstalledPack,
    feedback: Feedback<'_>,
) {
    let mut known = lower_set(&pack_paths(pack));
    known.extend(lower_set(&pack.stale));
    let mods_dir = instance.mods_dir();
    let added: Vec<String> = files::names_in(&mods_dir)
        .into_iter()
        .filter(|name| files::is_jar(name))
        .filter(|name| !known.contains(&format!("{MODS}{name}").to_lowercase()))
        .collect();
    if added.is_empty() {
        return;
    }
    let pack_ids: HashSet<String> = pack
        .jar_names
        .iter()
        .flatten()
        .filter_map(|name| read_mod_id(&mods_dir.join(name)))
        .collect();
    for name in added {
        let duplicate = read_mod_id(&mods_dir.join(&name)).is_some_and(|id| pack_ids.contains(&id));
        feedback.status(if duplicate {
            set_aside(instance, &name).map_or_else(
                |reason| format!("Attention: {name} fait doublon avec un mod du pack ({reason})."),
                |()| format!("Mod ajouté mis de côté, le pack contient déjà ce mod: {name}{PARKED_JAR_SUFFIX}"),
            )
        } else {
            format!("Mod ajouté conservé: {name}")
        });
    }
}

#[derive(Debug, Error)]
enum SetAsideError {
    #[error(transparent)]
    Check(#[from] io::Error),
    #[error(transparent)]
    Move(#[from] FileError),
    #[error("{REDIRECTED}")]
    Redirected,
    #[error("{0} existe déjà")]
    Taken(String),
}

fn set_aside(instance: &GameInstance, name: &str) -> Result<(), SetAsideError> {
    let mods_dir = instance.mods_dir();
    let jar = mods_dir.join(name);
    let parked = files::with_suffix(&jar, PARKED_JAR_SUFFIX);
    if !is_really_inside(instance.dir(), &mods_dir)? {
        return Err(SetAsideError::Redirected);
    }
    if exists(&parked) {
        return Err(SetAsideError::Taken(format!("{name}{PARKED_JAR_SUFFIX}")));
    }
    Ok(files::rename(&jar, &parked)?)
}

fn pack_paths(pack: &InstalledPack) -> Vec<String> {
    let mut paths = Vec::new();
    for name in pack.jar_names.iter().flatten() {
        paths.push(format!("{MODS}{name}"));
        paths.push(format!("{MODS}{name}{PARKED_JAR_SUFFIX}"));
    }
    for name in pack.disabled_jars.iter().flatten() {
        paths.push(format!("{DISABLED_MODS}{name}"));
    }
    for &group in AssetGroup::ALL {
        let prefix = group.path_prefix();
        let installed = pack.groups.of(group);
        for name in installed.shipped.iter().flatten() {
            paths.push(format!("{prefix}{name}"));
        }
        for name in installed.folders.iter().flatten() {
            paths.push(format!("{prefix}{name}/"));
        }
    }
    paths
}

struct Place<'path> {
    name: &'path str,
    removed_label: &'static str,
    content_known: bool,
    player_settings: bool,
}

fn place_of<'path>(path: &'path str, pack: &InstalledPack) -> Option<Place<'path>> {
    let mut segments = path.strip_suffix('/').unwrap_or(path).split('/');
    if path.contains('\\') || segments.any(|segment| matches!(segment, "" | "." | "..")) {
        return None;
    }
    let mod_place = |name, content_known| Place {
        name,
        removed_label: MOD_REMOVED,
        content_known,
        player_settings: false,
    };
    let place = if let Some(name) = path.strip_prefix(DISABLED_MODS) {
        mod_place(name, pack.disabled_jars.is_some())
    } else if let Some(name) = path.strip_prefix(MODS) {
        mod_place(name, pack.jar_names.is_some())
    } else {
        AssetGroup::ALL.iter().copied().find_map(|group| {
            let installed = pack.groups.of(group);
            Some(Place {
                name: path.strip_prefix(group.path_prefix())?,
                removed_label: group.removed_label(),
                content_known: installed.shipped.is_some() && installed.folders.is_some(),
                player_settings: group.is_player_settings(path),
            })
        })?
    };
    Some(place).filter(|place| !place.name.is_empty())
}

fn is_current(path: &str, current: &[String]) -> bool {
    let lower = path.to_lowercase();
    current
        .iter()
        .any(|kept| *kept == lower || (lower.ends_with('/') && kept.starts_with(&lower)))
}

fn is_loaded_jar(path: &str) -> bool {
    path.strip_prefix(MODS)
        .is_some_and(|name| !name.contains('/') && files::is_jar(name))
}

fn exists(target: &Path) -> bool {
    !fs::symlink_metadata(target).is_err_and(|cause| cause.kind() == ErrorKind::NotFound)
}
