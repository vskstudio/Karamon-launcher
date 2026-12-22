use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::shared::durable_file::{DurableFileError, JsonFile, UnreadablePolicy};
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::{GameInstance, PARKED_JAR_SUFFIX};
use crate::shared::pattern::Pattern;
use crate::shared::zip::ZipReader;

#[derive(Debug)]
pub struct ToggledMod {
    pub id: &'static str,
    pub label: &'static str,
    pub(crate) file: Pattern,
}

#[derive(Debug, Clone, Copy)]
pub struct ToggleReason {
    pub key: &'static str,
    pub mods: &'static [ToggledMod],
    pub owns: &'static [ToggledMod],
}

#[derive(Debug, Clone, Copy)]
pub struct ActiveReason {
    pub reason: ToggleReason,
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReasonChanges {
    pub parked: Vec<String>,
    pub unparked: Vec<String>,
    pub errors: Vec<String>,
}

pub type Changes = HashMap<&'static str, ReasonChanges>;

pub fn read_mod_id(jar: &Path) -> Option<String> {
    let zip = ZipReader::open(jar).ok()?;
    let text = zip.read(zip.entry("fabric.mod.json")?).ok()?;
    let json: Value = serde_json::from_slice(&text).ok()?;
    json.get("id")?.as_str().map(str::to_owned)
}

pub fn toggled_mod_for<'mods>(
    mods: &'mods [ToggledMod],
    file_name: &str,
) -> Option<&'mods ToggledMod> {
    files::is_jar(file_name)
        .then(|| mods.iter().find(|toggled| toggled.file.is_match(file_name)))
        .flatten()
}

#[derive(Debug, Clone, Copy)]
pub struct ModToggles<'game> {
    instance: &'game GameInstance,
}

impl<'game> ModToggles<'game> {
    pub fn new(instance: &'game GameInstance) -> Self {
        Self { instance }
    }

    pub fn parked_jars(self) -> HashSet<String> {
        self.read_parked()
            .iter()
            .map(|name| name.to_lowercase())
            .collect()
    }

    pub fn reconcile(
        self,
        reasons: &[ActiveReason],
        pack_jars: Option<&HashSet<String>>,
    ) -> Changes {
        let Some(first) = reasons.first() else {
            return Changes::new();
        };
        let mut changes: Changes = reasons
            .iter()
            .map(|entry| (entry.reason.key, ReasonChanges::default()))
            .collect();
        let before = self.read_parked();
        let mut parked = Vec::new();
        for name in &before {
            let in_pack = pack_jars.is_none_or(|jars| jars.contains(&name.to_lowercase()));
            let wanted = in_pack
                && reasons.iter().any(|entry| {
                    entry.active && toggled_mod_for(entry.reason.mods, name).is_some()
                });
            if wanted {
                parked.push(name.clone());
                continue;
            }
            let owner = changes.entry(owner_of(reasons, name, first)).or_default();
            match self.unpark(name, in_pack) {
                Ok(true) => owner.unparked.push(name.clone()),
                Ok(false) => {}
                Err(error) => {
                    parked.push(name.clone());
                    owner.errors.push(format!("{name}: {error}"));
                }
            }
        }
        for file in self.pack_jar_files(pack_jars) {
            let Some(entry) = reasons
                .iter()
                .find(|entry| entry.active && self.is_target(entry.reason, &file))
            else {
                continue;
            };
            let jar = self.instance.mods_dir().join(&file);
            let owner = changes.entry(entry.reason.key).or_default();
            match files::rename(&jar, &files::with_suffix(&jar, PARKED_JAR_SUFFIX)) {
                Ok(()) => {
                    parked.retain(|name| !name.eq_ignore_ascii_case(&file));
                    parked.push(file.clone());
                    owner.parked.push(file);
                }
                Err(error) => owner.errors.push(format!("{file}: {error}")),
            }
        }
        let state = self.instance.mod_toggles_state();
        if (parked != before || !state.exists())
            && let Err(error) = self.write_parked(&parked)
        {
            changes
                .entry(first.reason.key)
                .or_default()
                .errors
                .push(format!("{}: {error}", files::file_name(&state)));
        }
        changes
    }

    fn is_target(self, reason: ToggleReason, file: &str) -> bool {
        toggled_mod_for(reason.mods, file).is_some_and(|toggled| {
            read_mod_id(&self.instance.mods_dir().join(file)).as_deref() == Some(toggled.id)
        })
    }

    fn pack_jar_files(self, pack_jars: Option<&HashSet<String>>) -> Vec<String> {
        files::names_in(&self.instance.mods_dir())
            .into_iter()
            .filter(|file| files::is_jar(file))
            .filter(|file| pack_jars.is_none_or(|jars| jars.contains(&file.to_lowercase())))
            .collect()
    }

    fn unpark(self, name: &str, still_in_pack: bool) -> Result<bool, FileError> {
        let jar = self.instance.installed_mod_file(name, false)?;
        let parked = self.instance.installed_mod_file(name, true)?;
        if !still_in_pack || jar.exists() {
            files::remove_file(&parked)?;
            return Ok(still_in_pack);
        }
        if !parked.exists() {
            return Ok(false);
        }
        files::rename(&parked, &jar)?;
        Ok(true)
    }

    fn read_parked(self) -> Vec<String> {
        if let Some(own) = read_mod_list(self.instance.mod_toggles_state(), "parked") {
            return own;
        }
        let mut names: Vec<String> = Vec::new();
        for name in [
            self.instance.potato_state(),
            self.instance.legacy_sodium_state(),
        ]
        .into_iter()
        .filter_map(|file| read_mod_list(file, "mods"))
        .flatten()
        {
            if !names
                .iter()
                .any(|known| known.to_lowercase() == name.to_lowercase())
            {
                names.push(name);
            }
        }
        names
    }

    fn write_parked(self, names: &[String]) -> Result<(), DurableFileError> {
        JsonFile::new(self.instance.mod_toggles_state(), UnreadablePolicy::Replace)
            .write(&json!({ "version": 1, "parked": names }))?;
        Ok(files::remove_file(&self.instance.legacy_sodium_state())?)
    }
}

fn owner_of(reasons: &[ActiveReason], jar: &str, first: &ActiveReason) -> &'static str {
    let owns = |entry: &&ActiveReason| toggled_mod_for(entry.reason.owns, jar).is_some();
    reasons
        .iter()
        .filter(|entry| !entry.active)
        .find(owns)
        .or_else(|| reasons.iter().find(owns))
        .unwrap_or(first)
        .reason
        .key
}

fn read_mod_list(file: PathBuf, field: &str) -> Option<Vec<String>> {
    let object = JsonFile::new(file, UnreadablePolicy::Replace)
        .read_object()
        .value()?;
    let names = object.get(field)?.as_array()?;
    Some(
        names
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::modtoggles::sodium_off::SODIUM_REASON;
    use crate::potato::potato_mods::graphics_reason;
    use crate::shared::graphics_preset::LoweredPreset;
    use crate::shared::zip::fixture::zip_of;

    fn game(jars: &[(&str, &str)]) -> (tempfile::TempDir, GameInstance) {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(instance.mods_dir()).unwrap();
        for (name, id) in jars {
            let manifest = format!("{{\"id\":\"{id}\"}}");
            let jar = zip_of(&[("fabric.mod.json", manifest.as_bytes())]);
            fs::write(instance.mods_dir().join(name), jar).unwrap();
        }
        (dir, instance)
    }

    fn reasons(sodium: bool, light: bool) -> [ActiveReason; 2] {
        [
            ActiveReason {
                reason: SODIUM_REASON,
                active: sodium,
            },
            ActiveReason {
                reason: graphics_reason(Some(LoweredPreset::Light)),
                active: light,
            },
        ]
    }

    #[test]
    fn mods_are_parked_then_put_back() {
        let (_dir, instance) = game(&[
            ("sodium-fabric-1.jar", "sodium"),
            ("iris-1.jar", "autre"),
            ("fallback.jar", "x"),
        ]);
        let toggles = ModToggles::new(&instance);
        let changes = toggles.reconcile(&reasons(true, false), None);
        assert_eq!(changes["sodium"].parked, ["sodium-fabric-1.jar"]);
        assert!(
            instance
                .mods_dir()
                .join("sodium-fabric-1.jar.disabled")
                .exists()
        );
        assert!(instance.mods_dir().join("iris-1.jar").exists());
        assert_eq!(
            fs::read_to_string(instance.mod_toggles_state()).unwrap(),
            "{\n  \"version\": 1,\n  \"parked\": [\n    \"sodium-fabric-1.jar\"\n  ]\n}"
        );
        let changes = toggles.reconcile(&reasons(false, false), None);
        assert_eq!(changes["sodium"].unparked, ["sodium-fabric-1.jar"]);
        assert!(instance.mods_dir().join("sodium-fabric-1.jar").exists());
        assert!(toggles.parked_jars().is_empty());
    }

    #[test]
    fn a_mod_shared_by_two_reasons_stays_parked_for_the_other() {
        let (_dir, instance) = game(&[("voxy-1.jar", "voxy")]);
        let toggles = ModToggles::new(&instance);
        toggles.reconcile(&reasons(true, true), None);
        let changes = toggles.reconcile(&reasons(false, true), None);
        assert_eq!(changes["sodium"], ReasonChanges::default());
        assert!(toggles.parked_jars().contains("voxy-1.jar"));
    }

    #[test]
    fn a_parked_mod_gone_from_the_pack_is_deleted() {
        let (_dir, instance) = game(&[("voxy-1.jar", "voxy")]);
        let toggles = ModToggles::new(&instance);
        toggles.reconcile(&reasons(true, false), None);
        let changes = toggles.reconcile(&reasons(true, false), Some(&HashSet::new()));
        assert_eq!(changes["sodium"], ReasonChanges::default());
        assert_eq!(files::names_in(&instance.mods_dir()), [""; 0]);
    }

    #[test]
    fn the_lists_of_older_launchers_are_taken_over() {
        let (_dir, instance) = game(&[]);
        fs::write(instance.mods_dir().join("voxy-1.jar.disabled"), "").unwrap();
        fs::write(instance.potato_state(), "{\"mods\":[\"voxy-1.jar\"]}").unwrap();
        fs::write(
            instance.legacy_sodium_state(),
            "{\"mods\":[\"VOXY-1.jar\",3]}",
        )
        .unwrap();
        let toggles = ModToggles::new(&instance);
        assert_eq!(toggles.parked_jars().len(), 1);
        toggles.reconcile(&reasons(false, false), None);
        assert!(instance.mods_dir().join("voxy-1.jar").exists());
        assert!(!instance.legacy_sodium_state().exists());
    }
}
