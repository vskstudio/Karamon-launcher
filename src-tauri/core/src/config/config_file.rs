use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value};
use thiserror::Error;

use super::app_config::AppConfig;
use crate::shared::durable_file::{
    DurableFileError, FileState, JsonFile, UnreadableCause, UnreadablePolicy,
};
use crate::shared::file_log::FileLog;

/// Why the settings could not be read or saved, worded for the player.
#[derive(Debug, Error)]
pub enum ConfigError {
    /// The settings file exists but resists, so it is neither trusted nor replaced.
    #[error(
        "Tes réglages sont illisibles pour l'instant (fichier verrouillé ?). Réessaie dans un instant."
    )]
    NotReadableYet,
    /// The settings file could not be written.
    #[error(transparent)]
    File(#[from] DurableFileError),
    /// The settings could not be turned into JSON.
    #[error("valeur impossible à écrire : {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Access {
    Loaded,
    UnreadableContent,
    Inaccessible,
}

/// The settings of the player, kept in memory and in `config.json`.
#[derive(Debug)]
pub struct Config {
    file: JsonFile,
    log: Arc<FileLog>,
    current: AppConfig,
    access: Access,
    first_run: bool,
}

impl Config {
    /// Reads the settings at `path`.
    ///
    /// An unreadable file gives the default settings and a line in `log`.
    pub fn load(path: impl Into<PathBuf>, log: Arc<FileLog>) -> Self {
        let mut config = Self {
            file: JsonFile::new(path, UnreadablePolicy::SetAside),
            log,
            current: AppConfig::default(),
            access: Access::Loaded,
            first_run: false,
        };
        let state = config.file.read_object();
        config.first_run = state == FileState::Missing;
        if let FileState::Unreadable { cause, reason } = &state {
            config.log.warn(&config.unreadable_message(*cause, reason));
        }
        config.take(state);
        config
    }

    /// Whether no settings file existed when the launcher started.
    pub fn is_first_run(&self) -> bool {
        self.first_run
    }

    /// The current settings, read again from the disk if they resisted so far.
    pub fn get(&mut self) -> AppConfig {
        if self.access != Access::Loaded {
            let state = self.file.read_object();
            self.take(state);
        }
        self.current.clone()
    }

    /// The current settings, only when they are really the ones of the player.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::NotReadableYet`] while the file resists.
    pub fn get_read(&mut self) -> Result<AppConfig, ConfigError> {
        let current = self.get();
        if self.access == Access::Inaccessible {
            return Err(ConfigError::NotReadableYet);
        }
        Ok(current)
    }

    /// Applies the valid values of `updates`, saves them and returns the result.
    ///
    /// An invalid value takes its default, an unknown name is ignored.
    ///
    /// # Errors
    ///
    /// Returns [`ConfigError::NotReadableYet`] when the current file resists, and
    /// [`ConfigError::File`] when the new one cannot be written.
    pub fn set(&mut self, updates: &Map<String, Value>) -> Result<AppConfig, ConfigError> {
        let next = self.get_read()?.updated(updates);
        match self.file.write(&serde_json::to_value(&next)?) {
            Ok(kept) => {
                if let Some(aside) = kept {
                    self.log
                        .warn(&format!("Config illisible gardée sous {}", aside.display()));
                }
            }
            Err(cause @ DurableFileError::Unreadable { .. }) => {
                self.access = Access::Inaccessible;
                self.log.error(&format!("Config non enregistrée : {cause}"));
                return Err(ConfigError::NotReadableYet);
            }
            Err(cause) => return Err(cause.into()),
        }
        self.access = Access::Loaded;
        self.current = next;
        Ok(self.current.clone())
    }

    fn take(&mut self, state: FileState<Map<String, Value>>) {
        self.access = match state {
            FileState::Missing => Access::Loaded,
            FileState::Read(raw) => {
                self.current = AppConfig::default().updated(&raw);
                Access::Loaded
            }
            FileState::Unreadable {
                cause: UnreadableCause::Io,
                ..
            } => Access::Inaccessible,
            FileState::Unreadable {
                cause: UnreadableCause::Content,
                ..
            } => Access::UnreadableContent,
        };
    }

    fn unreadable_message(&self, cause: UnreadableCause, reason: &str) -> String {
        let file = self.file.path().display();
        match cause {
            UnreadableCause::Io => format!(
                "Config {file} inaccessible ({reason}), réglages par défaut utilisés pour l'instant, le fichier sera relu dès que possible et tout enregistrement est refusé d'ici là"
            ),
            UnreadableCause::Content => format!(
                "Config {file} illisible ({reason}), réglages par défaut utilisés jusqu'au prochain enregistrement, qui gardera l'ancien fichier à côté"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;

    use super::*;

    fn config_in(dir: &Path) -> Config {
        Config::load(
            dir.join("config.json"),
            Arc::new(FileLog::new(dir.join("launcher.log"))),
        )
    }

    fn save(config: &mut Config, updates: &Value) -> Result<AppConfig, ConfigError> {
        config.set(updates.as_object().unwrap())
    }

    #[test]
    fn a_saved_setting_is_found_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut config = config_in(dir.path());
        assert!(config.is_first_run());
        save(
            &mut config,
            &json!({"memoryMb": 8192, "server": {"host": "127.0.0.1"}}),
        )
        .unwrap();

        let mut again = config_in(dir.path());
        assert!(!again.is_first_run());
        assert_eq!(again.get().memory_mb, 8192);
        assert_eq!(again.get().server.host, "127.0.0.1");
    }

    #[test]
    fn an_unreadable_file_is_kept_beside_the_new_one() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("config.json"), "{\"memoryMb\": 81").unwrap();
        let mut config = config_in(dir.path());
        assert!(!config.is_first_run());
        save(&mut config, &json!({"devMode": true})).unwrap();
        let kept = fs::read_dir(dir.path())
            .unwrap()
            .filter(|entry| {
                entry
                    .as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .contains(".illisible-")
            })
            .count();
        assert_eq!(kept, 1);
    }

    #[test]
    fn an_inaccessible_file_refuses_every_save_until_it_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("config.json");
        fs::create_dir(&file).unwrap();
        let mut config = config_in(dir.path());
        assert!(matches!(
            save(&mut config, &json!({"devMode": true})),
            Err(ConfigError::NotReadableYet)
        ));
        assert_eq!(config.get(), AppConfig::default());

        fs::remove_dir(&file).unwrap();
        fs::write(&file, r#"{"memoryMb": 9000}"#).unwrap();
        assert_eq!(config.get_read().unwrap().memory_mb, 9000);
    }
}
