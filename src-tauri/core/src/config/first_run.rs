use serde_json::{Map, Value, json};

use super::config_file::{Config, ConfigError};
use crate::potato::hardware::first_run_memory_mb;
use crate::shared::file_log::FileLog;
use crate::shared::game_instance::GameInstance;
use crate::shared::graphics_preset::GraphicsPreset;
use crate::shared::identity::DEFAULT_MEMORY_MB;

/// What the machine offers, to choose the first settings.
#[derive(Debug, Clone, Copy)]
pub struct MachineProfile<'facts> {
    /// The RAM of the machine in mebibytes, or zero when unknown.
    pub total_mem_mb: u64,
    /// Why the machine counts as a weak one, empty for a strong one.
    pub low_end_reasons: &'facts [String],
}

/// Chooses graphics and memory for a player who never opened the game.
///
/// Does nothing once settings or game options exist.
///
/// # Errors
///
/// Returns the [`ConfigError`] of the save when the choice cannot be kept.
pub fn apply_first_run_defaults(
    config: &mut Config,
    instance: &GameInstance,
    machine: MachineProfile<'_>,
    log: &FileLog,
) -> Result<(), ConfigError> {
    if !config.is_first_run() || instance.options_file().exists() {
        return Ok(());
    }
    let preset = GraphicsPreset::for_first_run(machine.low_end_reasons);
    let memory_mb = first_run_memory_mb(machine.total_mem_mb, DEFAULT_MEMORY_MB.into());
    config.set(&updates([
        ("graphicsPreset", json!(preset)),
        ("memoryMb", json!(memory_mb)),
        ("potatoHintDismissed", json!(true)),
        ("memorySizedToMachine", json!(true)),
    ]))?;
    log.info(&format!(
        "Première installation : graphismes {}, {memory_mb} Mo de mémoire pour le jeu",
        preset.label()
    ));
    Ok(())
}

/// Lowers, once, the former default memory that exceeds the RAM of a machine.
///
/// A memory chosen by the player is left alone.
///
/// # Errors
///
/// Returns the [`ConfigError`] of the save when the choice cannot be kept.
pub fn size_legacy_default_memory(
    config: &mut Config,
    machine: MachineProfile<'_>,
    log: &FileLog,
) -> Result<(), ConfigError> {
    let current = config.get();
    if current.memory_sized_to_machine {
        return Ok(());
    }
    if current.memory_mb != u64::from(DEFAULT_MEMORY_MB) {
        config.set(&updates([("memorySizedToMachine", json!(true))]))?;
        return Ok(());
    }
    let memory_mb = first_run_memory_mb(machine.total_mem_mb, current.memory_mb);
    config.set(&updates([
        ("memoryMb", json!(memory_mb)),
        ("memorySizedToMachine", json!(true)),
    ]))?;
    if memory_mb < current.memory_mb {
        log.info(&format!(
            "Mémoire du jeu ramenée de {} Mo à {memory_mb} Mo pour une RAM de {} Mo",
            current.memory_mb, machine.total_mem_mb
        ));
    }
    Ok(())
}

fn updates<const COUNT: usize>(fields: [(&str, Value); COUNT]) -> Map<String, Value> {
    fields
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;

    use super::*;

    const STRONG: MachineProfile<'_> = MachineProfile {
        total_mem_mb: 16000,
        low_end_reasons: &[],
    };

    fn log_in(dir: &Path) -> Arc<FileLog> {
        Arc::new(FileLog::new(dir.join("launcher.log")))
    }

    #[test]
    fn a_first_install_on_a_strong_pc_keeps_the_shaders() {
        let dir = tempfile::tempdir().unwrap();
        let log = log_in(dir.path());
        let mut config = Config::load(dir.path().join("config.json"), Arc::clone(&log));
        let instance = GameInstance::new(dir.path().join("instance"));
        apply_first_run_defaults(&mut config, &instance, STRONG, &log).unwrap();
        let sized = config.get();
        assert_eq!(sized.graphics_preset, GraphicsPreset::Full);
        assert_eq!(
            sized.memory_mb,
            first_run_memory_mb(16000, DEFAULT_MEMORY_MB.into())
        );
        assert!(sized.potato_hint_dismissed && sized.memory_sized_to_machine);
    }

    #[test]
    fn a_first_install_on_a_weak_pc_starts_light() {
        let dir = tempfile::tempdir().unwrap();
        let log = log_in(dir.path());
        let mut config = Config::load(dir.path().join("config.json"), Arc::clone(&log));
        let instance = GameInstance::new(dir.path().join("instance"));
        let weak = MachineProfile {
            total_mem_mb: 7900,
            low_end_reasons: &["7,7 Go de RAM".to_owned()],
        };
        apply_first_run_defaults(&mut config, &instance, weak, &log).unwrap();
        assert_eq!(config.get().graphics_preset, GraphicsPreset::Light);
        assert_eq!(config.get().memory_mb, 4096);
    }

    #[test]
    fn a_saved_preset_is_never_changed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.json");
        let saved = r#"{"graphicsPreset": "balanced"}"#;
        fs::write(&file, saved).unwrap();
        let log = log_in(dir.path());
        let mut config = Config::load(file.clone(), Arc::clone(&log));
        let instance = GameInstance::new(dir.path().join("instance"));
        apply_first_run_defaults(&mut config, &instance, STRONG, &log).unwrap();
        assert_eq!(config.get().graphics_preset, GraphicsPreset::Balanced);
        assert_eq!(fs::read_to_string(file).unwrap(), saved);
    }

    #[test]
    fn a_game_already_played_keeps_its_look() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.json");
        let log = log_in(dir.path());
        let mut config = Config::load(file.clone(), Arc::clone(&log));
        let instance = GameInstance::new(dir.path().join("instance"));
        fs::create_dir_all(instance.options_file().parent().unwrap()).unwrap();
        fs::write(instance.options_file(), "renderDistance:16\n").unwrap();
        apply_first_run_defaults(&mut config, &instance, STRONG, &log).unwrap();
        assert!(!file.exists());
    }

    #[test]
    fn a_memory_chosen_by_the_player_is_never_lowered() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("config.json"), r#"{"memoryMb": 11000}"#).unwrap();
        let log = log_in(dir.path());
        let mut config = Config::load(dir.path().join("config.json"), Arc::clone(&log));
        size_legacy_default_memory(&mut config, STRONG, &log).unwrap();
        assert_eq!(config.get().memory_mb, 11000);
        assert!(config.get().memory_sized_to_machine);
    }

    #[test]
    fn the_former_default_is_lowered_once() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("config.json"), r#"{"memoryMb": 12288}"#).unwrap();
        let log = log_in(dir.path());
        let mut config = Config::load(dir.path().join("config.json"), Arc::clone(&log));
        size_legacy_default_memory(&mut config, STRONG, &log).unwrap();
        assert!(config.get().memory_mb < 12288);
    }
}
