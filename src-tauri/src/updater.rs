use std::env;
use std::fmt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::files::{self, FileError};
use karamon_core::shared::http::HttpClient;
use karamon_core::shared::locked::locked;
use karamon_core::updates::{Installer, UpdateError, replace_program};
use serde::Serialize;
use serde_json::Value;
use tauri::async_runtime::block_on;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};
use thiserror::Error;

use crate::events::WindowEvents;
use crate::launcher::Launcher;

const CHECK_INTERVAL: Duration = Duration::from_mins(30);
const LATEST_RELEASE_URL: &str = "https://github.com/vskstudio/Karamon-launcher/releases/latest";
const INSTALLS_IN_PLACE: bool = !cfg!(target_os = "macos");

#[derive(Debug, Error)]
pub(crate) enum UpdaterError {
    #[error(transparent)]
    Plugin(#[from] tauri_plugin_updater::Error),
    #[error(transparent)]
    Update(#[from] UpdateError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Opener(#[from] tauri_plugin_opener::Error),
    #[error("aucune mise à jour prête à installer")]
    NothingReady,
    #[error("emplacement de l'AppImage inconnu")]
    NoProgram,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum UpdateInstall {
    Restart,
    Download,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "status",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub(crate) enum UpdateCheck {
    NoUpdate { current_version: String },
    Downloading { version: String },
    Downloaded { version: String },
    Available { version: String },
    Unsupported,
}

#[derive(Clone)]
struct Ready {
    update: Update,
    installer: PathBuf,
}

#[derive(Clone)]
enum Stage {
    Idle,
    Downloading(String),
    Available(String),
    Ready(Box<Ready>),
}

#[derive(Clone)]
pub(crate) struct Updater {
    app: AppHandle,
    http: Arc<HttpClient>,
    log: Arc<FileLog>,
    events: WindowEvents,
    updates_dir: PathBuf,
    stage: Arc<Mutex<Stage>>,
    paused: Arc<AtomicBool>,
    last_error: Arc<Mutex<String>>,
}

impl fmt::Debug for Updater {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Updater")
            .field("updates_dir", &self.updates_dir)
            .field("paused", &self.paused)
            .finish_non_exhaustive()
    }
}

impl Updater {
    pub(crate) fn new(
        app: AppHandle,
        http: Arc<HttpClient>,
        log: Arc<FileLog>,
        events: WindowEvents,
        updates_dir: PathBuf,
    ) -> Self {
        Self {
            app,
            http,
            log,
            events,
            updates_dir,
            stage: Arc::new(Mutex::new(Stage::Idle)),
            paused: Arc::default(),
            last_error: Arc::default(),
        }
    }

    pub(crate) fn start(&self) {
        if !self.is_supported() {
            return;
        }
        let updater = self.clone();
        thread::spawn(move || {
            loop {
                if !updater.paused.load(Ordering::Relaxed) {
                    updater.check_quietly();
                }
                thread::sleep(CHECK_INTERVAL);
            }
        });
    }

    pub(crate) fn pause(&self, paused: bool) {
        self.paused.store(paused, Ordering::Relaxed);
    }

    pub(crate) fn check(&self) -> Result<UpdateCheck, UpdaterError> {
        if !self.is_supported() {
            return Ok(UpdateCheck::Unsupported);
        }
        if let Some(known) = self.known() {
            return Ok(known);
        }
        let app = self.app.clone();
        let release = self
            .app
            .updater_builder()
            .on_before_exit(move || {
                app.state::<Launcher>().end_play_session();
                app.cleanup_before_exit();
            })
            .build()?;
        let Some(update) = block_on(release.check())? else {
            files::remove_tree(&self.updates_dir)?;
            return Ok(UpdateCheck::NoUpdate {
                current_version: self.app.package_info().version.to_string(),
            });
        };
        let version = update.version.clone();
        if !INSTALLS_IN_PLACE {
            *locked(&self.stage) = Stage::Available(version.clone());
            self.announce(&version, UpdateInstall::Download);
            return Ok(UpdateCheck::Available { version });
        }
        let mut stage = locked(&self.stage);
        if let Some(known) = stage.known() {
            return Ok(known);
        }
        *stage = Stage::Downloading(version.clone());
        drop(stage);
        let updater = self.clone();
        thread::spawn(move || updater.download(update));
        Ok(UpdateCheck::Downloading { version })
    }

    pub(crate) fn install_now(&self) {
        let installed = if INSTALLS_IN_PLACE {
            self.install_and_restart()
        } else {
            self.app
                .opener()
                .open_url(LATEST_RELEASE_URL, None::<&str>)
                .map_err(UpdaterError::from)
        };
        if let Err(cause) = installed {
            self.log
                .warn(&format!("[Mise à jour] Installation impossible : {cause}"));
            self.check_quietly();
        }
    }

    pub(crate) fn install_on_quit(&self) {
        let Some(ready) = self.take_ready() else {
            return;
        };
        if let Err(cause) = self.install_silently(&ready) {
            self.log.warn(&format!(
                "[Mise à jour] Installation à la fermeture impossible : {cause}"
            ));
        }
    }

    fn is_supported(&self) -> bool {
        let plugins = &self.app.config().plugins.0;
        let has_public_key = plugins
            .get("updater")
            .and_then(|updater| updater.get("pubkey"))
            .and_then(Value::as_str)
            .is_some_and(|key| !key.is_empty());
        has_public_key && bundle_type().is_some()
    }

    fn known(&self) -> Option<UpdateCheck> {
        locked(&self.stage).known()
    }

    fn take_ready(&self) -> Option<Box<Ready>> {
        let mut stage = locked(&self.stage);
        let Stage::Ready(ready) = &*stage else {
            return None;
        };
        let ready = ready.clone();
        *stage = Stage::Idle;
        Some(ready)
    }

    fn check_quietly(&self) {
        if let Err(cause) = self.check() {
            self.log_failure(&cause);
        }
    }

    fn download(&self, update: Update) {
        let version = update.version.clone();
        let fetched = Installer {
            version: &version,
            url: update.download_url.as_str(),
        }
        .fetch(&self.http, &self.updates_dir, |bytes| update.verify(bytes));
        match fetched {
            Ok(installer) => {
                *locked(&self.stage) = Stage::Ready(Box::new(Ready { update, installer }));
                self.announce(&version, UpdateInstall::Restart);
            }
            Err(cause) => {
                *locked(&self.stage) = Stage::Idle;
                self.log_failure(&cause.into());
            }
        }
    }

    fn install_and_restart(&self) -> Result<(), UpdaterError> {
        let ready = self.take_ready().ok_or(UpdaterError::NothingReady)?;
        let bytes = files::read(&ready.installer)?;
        if cfg!(windows) {
            return Ok(ready.update.install(bytes)?);
        }
        replace_app_image(&ready.update, &bytes)?;
        self.app.restart()
    }

    fn install_silently(&self, ready: &Ready) -> Result<(), UpdaterError> {
        let bytes = files::read(&ready.installer)?;
        if !cfg!(windows) {
            return replace_app_image(&ready.update, &bytes);
        }
        let restored = self
            .app
            .updater_builder()
            .installer_arg("/S")
            .restart_after_install(false)
            .build()?
            .restore_update(ready.update.raw_json.clone())?;
        restored.map_or(Ok(()), |update| Ok(update.install(bytes)?))
    }

    fn announce(&self, version: &str, install: UpdateInstall) {
        let how = match install {
            UpdateInstall::Restart => "restart",
            UpdateInstall::Download => "download",
        };
        self.log.info(&format!(
            "[Mise à jour] Mise à jour {version} prête ({how})"
        ));
        self.events.update_ready(version, install);
    }

    fn log_failure(&self, cause: &UpdaterError) {
        let message = cause.to_string();
        let mut last_error = locked(&self.last_error);
        if *last_error != message {
            self.log.warn(&format!(
                "[Mise à jour] Vérification de mise à jour échouée: {message}"
            ));
            *last_error = message;
        }
    }
}

impl Stage {
    fn known(&self) -> Option<UpdateCheck> {
        match self {
            Self::Idle => None,
            Self::Downloading(version) => Some(UpdateCheck::Downloading {
                version: version.clone(),
            }),
            Self::Available(version) => Some(UpdateCheck::Available {
                version: version.clone(),
            }),
            Self::Ready(ready) => Some(UpdateCheck::Downloaded {
                version: ready.update.version.clone(),
            }),
        }
    }
}

fn replace_app_image(update: &Update, bytes: &[u8]) -> Result<(), UpdaterError> {
    update.verify(bytes)?;
    let program = env::var_os("APPIMAGE").ok_or(UpdaterError::NoProgram)?;
    Ok(replace_program(&PathBuf::from(program), bytes)?)
}

#[cfg(test)]
mod tests {
    use serde_json::{json, to_value};

    use super::*;

    #[test]
    fn the_interface_reads_every_answer_of_a_check() {
        let version = || "2.1.0".to_owned();
        let answers = [
            UpdateCheck::NoUpdate {
                current_version: version(),
            },
            UpdateCheck::Downloading { version: version() },
            UpdateCheck::Downloaded { version: version() },
            UpdateCheck::Available { version: version() },
            UpdateCheck::Unsupported,
        ];
        assert_eq!(
            to_value(answers).unwrap(),
            json!([
                { "status": "no-update", "currentVersion": "2.1.0" },
                { "status": "downloading", "version": "2.1.0" },
                { "status": "downloaded", "version": "2.1.0" },
                { "status": "available", "version": "2.1.0" },
                { "status": "unsupported" },
            ])
        );
    }
}
