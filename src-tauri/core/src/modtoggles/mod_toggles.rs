use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use crate::shared::durable_file::{DurableFileError, JsonFile, UnreadablePolicy};
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::{GameInstance, PARKED_JAR_SUFFIX};
use crate::shared::pattern::Pattern;
use crate::shared::zip::ZipReader;

#[derive(Debug)]
pub(crate) struct ToggledMod {
    pub(crate) id: &'static str,
    pub(crate) label: &'static str,
    pub(crate) file: Pattern,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ToggleReason {
    pub(crate) key: &'static str,
    pub(crate) mods: &'static [ToggledMod],
    pub(crate) owns: &'static [ToggledMod],
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ActiveReason {
    pub(crate) reason: ToggleReason,
    pub(crate) active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ReasonChanges {
    pub(crate) parked: Vec<String>,
    pub(crate) unparked: Vec<String>,
    pub(crate) errors: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParkedJar {
    name: String,
    held_by: Vec<String>,
}

pub(crate) type Changes = HashMap<&'static str, ReasonChanges>;

pub(crate) fn read_mod_id(jar: &Path) -> Option<String> {
    let zip = ZipReader::open(jar).ok()?;
    let text = zip.read(zip.entry("fabric.mod.json")?).ok()?;
    let json: Value = serde_json::from_slice(&text).ok()?;
    json.get("id")?.as_str().map(str::to_owned)
}

pub(crate) fn toggled_mod_for<'mods>(
    mods: &'mods [ToggledMod],
    file_name: &str,
) -> Option<&'mods ToggledMod> {
    files::is_jar(file_name)
        .then(|| mods.iter().find(|toggled| toggled.file.is_match(file_name)))
        .flatten()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ModToggles<'game> {
    instance: &'game GameInstance,
}

impl<'game> ModToggles<'game> {
    pub(crate) fn new(instance: &'game GameInstance) -> Self {
        Self { instance }
    }

    pub(crate) fn parked_jars(self) -> HashSet<String> {
        self.read_parked()
            .iter()
            .map(|jar| jar.name.to_lowercase())
            .collect()
    }

    pub(crate) fn reconcile(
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
        for jar in &before {
            let name = &jar.name;
            let in_pack = pack_jars.is_none_or(|jars| jars.contains(&name.to_lowercase()));
            let held_by = if in_pack {
                holders_of(reasons, name)
            } else {
                Vec::new()
            };
            if !held_by.is_empty() {
                parked.push(ParkedJar {
                    name: name.clone(),
                    held_by,
                });
                continue;
            }
            let outcome = self.unpark(name, in_pack);
            if outcome.is_err() {
                parked.push(jar.clone());
            }
            for key in released_by(reasons, jar, first) {
                let owner = changes.entry(key).or_default();
                match &outcome {
                    Ok(true) => owner.unparked.push(name.clone()),
                    Ok(false) => {}
                    Err(error) => owner.errors.push(format!("{name}: {error}")),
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
                    parked.retain(|known: &ParkedJar| !known.name.eq_ignore_ascii_case(&file));
                    parked.push(ParkedJar {
                        name: file.clone(),
                        held_by: holders_of(reasons, &file),
                    });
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
        let jar = self.instance.active_jar(name)?;
        let parked = self.instance.parked_jar(name)?;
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

    fn read_parked(self) -> Vec<ParkedJar> {
        let state = read_object(self.instance.mod_toggles_state());
        if let Some(own) = state.get("parked").and_then(names_in) {
            let held_by = state.get("heldBy");
            return own
                .into_iter()
                .map(|name| ParkedJar {
                    held_by: held_by
                        .and_then(|held| names_in(held.get(&name)?))
                        .unwrap_or_default(),
                    name,
                })
                .collect();
        }
        let mut parked: Vec<ParkedJar> = Vec::new();
        for name in [
            self.instance.potato_state(),
            self.instance.legacy_sodium_state(),
        ]
        .into_iter()
        .filter_map(|file| names_in(read_object(file).get("mods")?))
        .flatten()
        {
            if !parked
                .iter()
                .any(|known| known.name.to_lowercase() == name.to_lowercase())
            {
                parked.push(ParkedJar {
                    name,
                    held_by: Vec::new(),
                });
            }
        }
        parked
    }

    fn write_parked(self, jars: &[ParkedJar]) -> Result<(), DurableFileError> {
        let parked: Vec<&str> = jars.iter().map(|jar| jar.name.as_str()).collect();
        let held_by: Map<String, Value> = jars
            .iter()
            .map(|jar| (jar.name.clone(), json!(jar.held_by)))
            .collect();
        JsonFile::new(self.instance.mod_toggles_state(), UnreadablePolicy::Replace)
            .write(&json!({ "version": 1, "parked": parked, "heldBy": held_by }))?;
        Ok(files::remove_file(&self.instance.legacy_sodium_state())?)
    }
}

fn holders_of(reasons: &[ActiveReason], jar: &str) -> Vec<String> {
    reasons
        .iter()
        .filter(|entry| entry.active && toggled_mod_for(entry.reason.mods, jar).is_some())
        .map(|entry| entry.reason.key.to_owned())
        .collect()
}

fn released_by(
    reasons: &[ActiveReason],
    jar: &ParkedJar,
    first: &ActiveReason,
) -> Vec<&'static str> {
    let holders: Vec<&'static str> = reasons
        .iter()
        .map(|entry| entry.reason.key)
        .filter(|key| jar.held_by.iter().any(|held| held == key))
        .collect();
    if holders.is_empty() {
        return vec![owner_of(reasons, &jar.name, first)];
    }
    holders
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

fn read_object(file: PathBuf) -> Map<String, Value> {
    JsonFile::new(file, UnreadablePolicy::Replace)
        .read_object()
        .value()
        .unwrap_or_default()
}

fn names_in(list: &Value) -> Option<Vec<String>> {
    let names = list.as_array()?;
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
            "{\n  \"version\": 1,\n  \"parked\": [\n    \"sodium-fabric-1.jar\"\n  ],\n  \"heldBy\": {\n    \"sodium-fabric-1.jar\": [\n      \"sodium\"\n    ]\n  }\n}"
        );
        let undone = toggles.reconcile(&reasons(false, false), None);
        assert_eq!(undone["sodium"].unparked, ["sodium-fabric-1.jar"]);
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
    fn a_mod_put_back_is_credited_to_every_reason_that_held_it_and_to_no_other() {
        let voxy = "voxy-1.jar";
        for (sodium, light) in [(true, true), (true, false), (false, true)] {
            let (_dir, instance) = game(&[(voxy, "voxy")]);
            let toggles = ModToggles::new(&instance);
            toggles.reconcile(&reasons(sodium, light), None);
            let changes = toggles.reconcile(&reasons(false, false), None);
            assert_eq!(changes["sodium"].unparked.len(), usize::from(sodium));
            assert_eq!(changes["graphics"].unparked.len(), usize::from(light));
        }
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

    #[test]
    fn a_jar_parked_by_an_older_light_preset_comes_back_with_or_without_held_by() {
        let particular = "particular-1.0.jar";
        let states = [
            json!({"version": 1, "parked": [particular], "heldBy": {particular: ["graphics"]}}),
            json!({"version": 1, "parked": [particular]}),
        ];
        for state in states {
            let (_dir, instance) = game(&[("particular-1.0.jar.disabled", "particular")]);
            fs::write(instance.mod_toggles_state(), state.to_string()).unwrap();
            let toggles = ModToggles::new(&instance);
            let pack = HashSet::from([particular.to_owned()]);
            let order = [
                ActiveReason {
                    reason: graphics_reason(Some(LoweredPreset::Light)),
                    active: true,
                },
                ActiveReason {
                    reason: SODIUM_REASON,
                    active: false,
                },
            ];
            let changes = toggles.reconcile(&order, Some(&pack));
            assert_eq!(changes["graphics"].unparked, [particular]);
            assert!(instance.mods_dir().join(particular).exists());
            assert!(
                !instance
                    .mods_dir()
                    .join("particular-1.0.jar.disabled")
                    .exists()
            );
            assert!(toggles.parked_jars().is_empty());
            let again = toggles.reconcile(&order, Some(&pack));
            assert_eq!(again["graphics"], ReasonChanges::default());
            assert!(instance.mods_dir().join(particular).exists());
        }
    }
}
