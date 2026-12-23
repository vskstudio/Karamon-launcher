use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;
use serde_json::Value;
use thiserror::Error;

use super::potato_mods::POTATO_MODS;
use super::potato_settings::{
    FileBackup, Rule, SettingsDoc, apply_rules, iris_rules, options_rules, restore_rules,
    sodium_rules,
};
use crate::modtoggles::mod_toggles::toggled_mod_for;
use crate::shared::durable_file::{DurableFileError, JsonFile, UnreadablePolicy};
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::graphics_preset::{GraphicsPreset, LoweredPreset};

struct Target {
    file: &'static str,
    rules: fn(LoweredPreset) -> &'static [Rule],
    parse: fn(&str) -> Result<SettingsDoc, serde_json::Error>,
}

const TARGETS: [Target; 3] = [
    Target {
        file: "options.txt",
        rules: options_rules,
        parse: |text| Ok(SettingsDoc::key_value(text, ':')),
    },
    Target {
        file: "config/iris.properties",
        rules: iris_rules,
        parse: |text| Ok(SettingsDoc::key_value(text, '=')),
    },
    Target {
        file: "config/sodium-options.json",
        rules: sodium_rules,
        parse: SettingsDoc::json,
    },
];

#[derive(Debug, Error)]
enum SettingsError {
    #[error(transparent)]
    File(#[from] FileError),
    #[error("fichier de réglages illisible : {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Serialize)]
struct PotatoState {
    version: u8,
    preset: LoweredPreset,
    files: BTreeMap<String, FileBackup>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SettingsReport {
    pub(crate) settings: Vec<String>,
    pub(crate) restored: Vec<String>,
    pub(crate) errors: Vec<String>,
}

pub(crate) fn apply_settings(instance: &GameInstance, preset: LoweredPreset) -> SettingsReport {
    let mut report = SettingsReport::default();
    let mut state = read_state(instance);
    let switching = state.preset != preset;
    if switching {
        restore_files(instance, &mut state, &mut report);
    }
    if !switching || state.files.is_empty() {
        state.preset = preset;
    }
    for target in &TARGETS {
        if switching && state.files.contains_key(target.file) {
            continue;
        }
        if let Err(error) = apply_target(
            instance,
            target,
            &mut state,
            (target.rules)(preset),
            &mut report,
        ) {
            report.errors.push(format!("{}: {error}", target.file));
        }
    }
    write_state(instance, &state, &mut report);
    report
}

pub(crate) fn restore_settings(instance: &GameInstance) -> SettingsReport {
    let mut report = SettingsReport::default();
    let mut state = read_state(instance);
    restore_files(instance, &mut state, &mut report);
    write_state(instance, &state, &mut report);
    report
}

pub(crate) fn potato_summary(
    preset: GraphicsPreset,
    report: &SettingsReport,
    parked: &[String],
    unparked: &[String],
) -> String {
    let parts: Vec<String> = [
        (!report.settings.is_empty())
            .then(|| format!("{} réglage(s) baissé(s)", report.settings.len())),
        (!report.restored.is_empty())
            .then(|| format!("{} réglage(s) remis", report.restored.len())),
        (!parked.is_empty()).then(|| format!("désactivé : {}", mod_names(parked))),
        (!unparked.is_empty()).then(|| format!("réactivé : {}", mod_names(unparked))),
    ]
    .into_iter()
    .flatten()
    .collect();
    let head = format!("Graphismes {}", preset.label());
    if parts.is_empty() {
        format!("{head}.")
    } else {
        format!("{head} : {}.", parts.join(" ; "))
    }
}

fn mod_names(jars: &[String]) -> String {
    jars.iter()
        .map(|jar| {
            toggled_mod_for(&POTATO_MODS, jar).map_or(jar.as_str(), |toggled| {
                toggled
                    .label
                    .split_once(" (")
                    .map_or(toggled.label, |(name, _)| name)
            })
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn restore_files(instance: &GameInstance, state: &mut PotatoState, report: &mut SettingsReport) {
    state
        .files
        .retain(|file, backup| match restore_file(instance, file, backup) {
            Ok(restored) => {
                report
                    .restored
                    .extend(restored.iter().map(|key| format!("{file}: {key}")));
                false
            }
            Err(error) => {
                report.errors.push(format!("{file}: {error}"));
                true
            }
        });
}

fn restore_file(
    instance: &GameInstance,
    file: &str,
    backup: &FileBackup,
) -> Result<Vec<String>, SettingsError> {
    let full = instance.dir().join(file);
    let Some(target) = TARGETS
        .iter()
        .find(|target| target.file == file)
        .filter(|_| full.exists())
    else {
        return Ok(Vec::new());
    };
    let mut doc = (target.parse)(&files::read_text(&full)?)?;
    let restored = restore_rules(&mut doc, backup);
    if !restored.is_empty() {
        files::write_atomic(&full, doc.serialize()?.as_bytes())?;
    }
    Ok(restored)
}

fn apply_target(
    instance: &GameInstance,
    target: &Target,
    state: &mut PotatoState,
    rules: &[Rule],
    report: &mut SettingsReport,
) -> Result<(), SettingsError> {
    let full = instance.dir().join(target.file);
    if !full.exists() {
        return Ok(());
    }
    let mut doc = (target.parse)(&files::read_text(&full)?)?;
    let mut backup = state.files.get(target.file).cloned().unwrap_or_default();
    let written = apply_rules(&mut doc, rules, &mut backup);
    if !backup.before.is_empty() {
        state.files.insert(target.file.to_owned(), backup);
    }
    if written.is_empty() {
        return Ok(());
    }
    files::write_atomic(&full, doc.serialize()?.as_bytes())?;
    report
        .settings
        .extend(written.iter().map(|key| format!("{}: {key}", target.file)));
    Ok(())
}

fn read_state(instance: &GameInstance) -> PotatoState {
    let raw = JsonFile::new(instance.potato_state(), UnreadablePolicy::Replace)
        .read_object()
        .value()
        .unwrap_or_default();
    let files = raw
        .get("files")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter_map(|(file, backup)| {
            Some((file.clone(), serde_json::from_value(backup.clone()).ok()?))
        })
        .collect();
    PotatoState {
        version: 1,
        preset: serde_json::from_value(raw.get("preset").cloned().unwrap_or_default())
            .unwrap_or(LoweredPreset::Light),
        files,
    }
}

fn write_state(instance: &GameInstance, state: &PotatoState, report: &mut SettingsReport) {
    let file = instance.potato_state();
    if let Err(error) = save_state(&file, state) {
        report
            .errors
            .push(format!("{}: {error}", files::file_name(&file)));
    }
}

fn save_state(file: &Path, state: &PotatoState) -> Result<(), DurableFileError> {
    if state.files.is_empty() {
        return Ok(files::remove_file(file)?);
    }
    JsonFile::new(file, UnreadablePolicy::Replace).write(&serde_json::to_value(state)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const OPTIONS: &str = "renderDistance:12\nao:true\nfov:0.5\n";

    fn game() -> (tempfile::TempDir, GameInstance) {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(instance.config_dir()).unwrap();
        fs::write(instance.options_file(), OPTIONS).unwrap();
        fs::write(instance.iris_properties(), "enableShaders=true\n").unwrap();
        (dir, instance)
    }

    #[test]
    fn a_preset_is_applied_then_fully_undone() {
        let (_dir, instance) = game();
        let applied = apply_settings(&instance, LoweredPreset::Light);
        assert!(
            applied
                .settings
                .contains(&"config/iris.properties: enableShaders".to_owned())
        );
        assert!(instance.potato_state().exists());
        assert_eq!(
            apply_settings(&instance, LoweredPreset::Light).settings,
            Vec::<String>::new()
        );
        let restored = restore_settings(&instance);
        assert_eq!(restored.errors, [""; 0]);
        assert_eq!(
            fs::read_to_string(instance.options_file()).unwrap(),
            OPTIONS
        );
        assert!(!instance.potato_state().exists());
    }

    #[test]
    fn switching_presets_starts_again_from_the_settings_of_the_player() {
        let (_dir, instance) = game();
        apply_settings(&instance, LoweredPreset::Light);
        apply_settings(&instance, LoweredPreset::Balanced);
        let options = fs::read_to_string(instance.options_file()).unwrap();
        assert!(options.contains("renderDistance:8\n"));
        assert!(options.contains("ao:true\n"));
        assert_eq!(read_state(&instance).preset, LoweredPreset::Balanced);
    }

    #[test]
    fn an_unreadable_file_is_reported_and_keeps_its_backup() {
        let (dir, instance) = game();
        let sodium = dir.path().join("config/sodium-options.json");
        fs::write(&sodium, "{\"quality\":{\"leaves_quality\":\"FANCY\"}}").unwrap();
        apply_settings(&instance, LoweredPreset::Light);
        fs::write(&sodium, "{").unwrap();
        let report = restore_settings(&instance);
        assert_eq!(report.errors.len(), 1);
        assert!(
            read_state(&instance)
                .files
                .contains_key("config/sodium-options.json")
        );
    }

    #[test]
    fn the_summary_says_what_moved() {
        let report = SettingsReport {
            settings: vec![String::new(); 3],
            ..SettingsReport::default()
        };
        assert_eq!(
            potato_summary(
                GraphicsPreset::Light,
                &report,
                &["voxy-1.jar".to_owned()],
                &[]
            ),
            "Graphismes Léger : 3 réglage(s) baissé(s) ; désactivé : Voxy."
        );
        assert_eq!(
            potato_summary(GraphicsPreset::Full, &SettingsReport::default(), &[], &[]),
            "Graphismes Beau."
        );
    }
}
