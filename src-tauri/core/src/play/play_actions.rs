use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

use serde::Serialize;
use thiserror::Error;

use super::keep_alive::GameKeepAlive;
use crate::config::{AppConfig, Config, ConfigError};
use crate::integrity::repair_summary::repair_summary;
use crate::minecraft::{GameEnd, GameError, GameEvents, MinecraftLauncher};
use crate::modpack::{PackManifest, RemotePack};
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::http::HttpClient;
use crate::shared::locked::locked;
use crate::stats::PlayStats;

#[derive(Debug, Error)]
pub enum PlayError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Game(#[from] GameError),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairDone {
    pub summary: String,
    pub damaged: usize,
    pub configs: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum RepairResult {
    Done {
        ok: bool,
        #[serde(flatten)]
        done: RepairDone,
    },
    Failed {
        ok: bool,
        error: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairOffer {
    pub reasons: Vec<&'static str>,
    pub result: RepairResult,
}

pub trait PlayEvents: Send + Sync {
    fn status(&self, message: &str);
    fn progress(&self, fraction: f64);
    fn console_line(&self, line: &str);
    fn game_running(&self, running: bool);
    fn repair_offer(&self, offer: RepairOffer);
    fn log(&self, message: &str);
}

pub struct PlayActionsOptions {
    pub config: Arc<Mutex<Config>>,
    pub minecraft: Arc<MinecraftLauncher>,
    pub pack_manifest: Arc<PackManifest>,
    pub http: Arc<HttpClient>,
    pub keep_alive: Arc<GameKeepAlive>,
    pub stats: Arc<Mutex<PlayStats>>,
    pub events: Arc<dyn PlayEvents>,
}

impl fmt::Debug for PlayActionsOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlayActionsOptions").finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub struct PlayActions {
    options: PlayActionsOptions,
}

impl PlayActions {
    pub fn new(options: PlayActionsOptions) -> Self {
        Self { options }
    }

    pub fn play(self: &Arc<Self>) -> Result<(), PlayError> {
        let config = self.read_config()?;
        self.reporting("Erreur", |feedback| {
            let minecraft = &self.options.minecraft;
            let events = &self.options.events;
            let was_running = minecraft.is_running();
            let published = self.published_pack();
            feedback.progress(0.0);
            let game = minecraft.prepare(&config, feedback, &|line| events.console_line(line))?;

            let (announcing, announced) = mpsc::channel::<()>();
            let actions = Arc::clone(self);
            let console = Arc::clone(events);
            game.start(GameEvents {
                on_log: Arc::new(move |line| console.console_line(line)),
                on_exit: Box::new(move |end| {
                    if announced.recv().is_err() {
                        actions.game_ended(&end);
                    }
                }),
            });
            if !was_running {
                locked(&self.options.stats).start_session(files::now_ms());
                self.record_installed_pack(&config, published);
            }
            events.game_running(true);
            events.status("Minecraft lancé !");
            self.options
                .keep_alive
                .game_started(config.close_launcher_on_game_start);
            drop(announcing);
            Ok(())
        })
        .inspect_err(|_| {
            if !self.options.minecraft.is_running() {
                self.options.events.game_running(false);
            }
        })
    }

    pub fn sync_mods(&self) -> Result<(), PlayError> {
        let config = self.read_config()?;
        self.reporting("Erreur de synchronisation", |feedback| {
            let published = self.published_pack();
            feedback.progress(0.0);
            self.options.minecraft.sync_only(&config, feedback)?;
            self.record_installed_pack(&config, published);
            feedback.progress(1.0);
            Ok(())
        })
    }

    pub fn repair(&self) -> Result<RepairDone, PlayError> {
        let config = self.read_config()?;
        self.reporting("Erreur de réparation", |feedback| {
            feedback.progress(0.0);
            feedback.status("Réparation de l'installation : vérification complète...");
            let published = self.published_pack();
            let report = self.options.minecraft.repair(&config, feedback)?;
            self.record_installed_pack(&config, published);
            let damaged = report.damaged.len();
            let configs = report.configs.repaired.len();
            let summary = repair_summary(damaged, configs);
            feedback.progress(1.0);
            feedback.status(&summary);
            Ok(RepairDone {
                summary,
                damaged,
                configs,
            })
        })
    }

    fn game_ended(&self, end: &GameEnd) {
        let PlayActionsOptions {
            minecraft,
            events,
            keep_alive,
            stats,
            ..
        } = &self.options;
        let code = end
            .code
            .map_or_else(|| "inconnu".to_owned(), |code| code.to_string());
        let reasons = end.corruption.join(", ");
        let suspicion = if reasons.is_empty() {
            String::new()
        } else {
            format!(", corruption: {reasons}")
        };
        events.log(&format!("Minecraft fermé (code {code}){suspicion}"));
        if !minecraft.is_running() {
            locked(stats).end_session(files::now_ms());
            events.game_running(false);
            keep_alive.last_game_exited(end.trigger.is_some() || !end.corruption.is_empty());
        }
        if end.code == Some(0) {
            events.console_line("Minecraft fermé.");
        } else {
            events.console_line(&format!("Minecraft fermé (code {code})."));
        }
        if !end.corruption.is_empty() {
            self.repair_after_crash(&end.corruption);
        }
    }

    fn repair_after_crash(&self, reasons: &[&'static str]) {
        let events = &self.options.events;
        events.console_line(&format!(
            "Le jeu a planté au démarrage sur des fichiers abîmés ({}). Réparation automatique...",
            reasons.join(", ")
        ));
        let result = match self.repair() {
            Ok(done) => RepairResult::Done { ok: true, done },
            Err(cause) => RepairResult::Failed {
                ok: false,
                error: cause.to_string(),
            },
        };
        events.repair_offer(RepairOffer {
            reasons: reasons.to_vec(),
            result,
        });
    }

    fn reporting<T>(
        &self,
        failure: &str,
        action: impl FnOnce(Feedback<'_>) -> Result<T, GameError>,
    ) -> Result<T, PlayError> {
        let events = &self.options.events;
        let status = |message: &str| events.status(message);
        let progress = |fraction: f64| events.progress(fraction);
        action(Feedback::new(&status, &progress))
            .inspect_err(|cause| {
                events.status(&format!("{failure}: {cause}"));
                events.progress(0.0);
            })
            .map_err(PlayError::from)
    }

    fn read_config(&self) -> Result<AppConfig, ConfigError> {
        locked(&self.options.config)
            .get_read()
            .inspect_err(|cause| {
                if matches!(cause, ConfigError::NotReadableYet) {
                    self.options.events.status(&cause.to_string());
                }
            })
    }

    fn published_pack(&self) -> JoinHandle<Option<RemotePack>> {
        let manifest = Arc::clone(&self.options.pack_manifest);
        let http = Arc::clone(&self.options.http);
        thread::spawn(move || manifest.latest(&http))
    }

    fn record_installed_pack(&self, config: &AppConfig, published: JoinHandle<Option<RemotePack>>) {
        let manifest = Arc::clone(&self.options.pack_manifest);
        let game_dir: PathBuf = self
            .options
            .minecraft
            .session(config)
            .instance
            .dir()
            .to_owned();
        thread::spawn(move || {
            if let Ok(Some(pack)) = published.join() {
                manifest.mark_installed(&game_dir.to_string_lossy(), &pack.version);
            }
        });
    }
}

#[cfg(test)]
mod tests;
