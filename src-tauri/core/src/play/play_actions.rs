use std::env;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};

use serde::Serialize;
use thiserror::Error;

use super::keep_alive::GameKeepAlive;
use crate::config::{AppConfig, Config, ConfigError};
use crate::crashes::session_evidence::SessionEvidence;
use crate::integrity::game_exit::{exit_advice, exit_label};
use crate::integrity::repair_summary::repair_summary;
use crate::minecraft::{
    GameEnd, GameError, GameEvents, HorizonOffer, HorizonState, MinecraftLauncher,
};
use crate::modpack::{PackManifest, RemotePack};
use crate::reports::{LauncherReports, ReportTrigger};
use crate::shared::dev_mode::dev_mode;
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_client::GameClient;
use crate::shared::http::HttpClient;
use crate::shared::locked::locked;
use crate::stats::PlayStats;

const LOCAL_HORIZON: &str = "KARAMON_HORIZON_DIR";
const GAME_WINDOW_OPENS: &str = "Backend library: LWJGL";

/// Why an action of the play page failed, worded for the player.
#[derive(Debug, Error)]
pub enum PlayError {
    /// The settings could not be read.
    #[error(transparent)]
    Config(#[from] ConfigError),
    /// The game or the pack could not be handled.
    #[error(transparent)]
    Game(#[from] GameError),
}

/// What a repair put back, for the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairDone {
    pub(crate) summary: String,
    pub(crate) damaged: usize,
    pub(crate) configs: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub(crate) enum RepairResult {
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

/// A repair already done after a damaged game, and what made it necessary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RepairOffer {
    pub(crate) reasons: Vec<&'static str>,
    pub(crate) result: RepairResult,
}

/// What the play button shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState {
    /// Whether a game runs.
    pub running: bool,
    pub(crate) opening: bool,
    pub(crate) closed_because: Option<String>,
}

impl GameState {
    fn opening(client: GameClient) -> Self {
        Self {
            running: true,
            opening: client == GameClient::Java,
            closed_because: None,
        }
    }

    fn open() -> Self {
        Self {
            running: true,
            ..Self::default()
        }
    }

    fn closed(because: Option<String>) -> Self {
        Self {
            closed_because: because,
            ..Self::default()
        }
    }
}

/// Whether the click started a game, or why it did not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlayOutcome {
    launched: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    message: Option<String>,
}

impl PlayOutcome {
    fn launched() -> Self {
        Self {
            launched: true,
            message: None,
        }
    }

    fn refused(message: String) -> Self {
        Self {
            launched: false,
            message: Some(message),
        }
    }
}

/// Where the play page shows what happens.
pub trait PlayEvents: Send + Sync {
    /// Shows the current step.
    fn status(&self, message: &str);
    /// Moves the bar, from zero to one.
    fn progress(&self, fraction: f64);
    /// Adds a line to the console.
    fn console_line(&self, line: &str);
    /// Updates the play button.
    fn game_state(&self, state: &GameState);
    /// Tells that a damaged game was repaired.
    fn repair_offer(&self, offer: RepairOffer);
    /// Tells that Horizon crashed, so that the Java client can be offered.
    fn horizon_crashed(&self);
    /// Writes a line to the launcher log.
    fn log(&self, message: &str);
}

/// What the play page relies on.
pub struct PlayActionsOptions {
    /// The settings of the player.
    pub config: Arc<Mutex<Config>>,
    /// The launcher of the game.
    pub minecraft: Arc<MinecraftLauncher>,
    /// The published pack.
    pub pack_manifest: Arc<PackManifest>,
    /// The network client.
    pub http: Arc<HttpClient>,
    /// The fate of the window during the game.
    pub keep_alive: Arc<GameKeepAlive>,
    /// The play time.
    pub stats: Arc<Mutex<PlayStats>>,
    /// The reports of failures.
    pub reports: Arc<LauncherReports>,
    /// Where to show what happens.
    pub events: Arc<dyn PlayEvents>,
}

impl fmt::Debug for PlayActionsOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlayActionsOptions").finish_non_exhaustive()
    }
}

/// The actions of the play page.
#[derive(Debug)]
pub struct PlayActions {
    options: PlayActionsOptions,
    state: Mutex<GameState>,
}

impl PlayActions {
    /// Builds the actions. No game runs yet.
    pub fn new(options: PlayActionsOptions) -> Self {
        Self {
            options,
            state: Mutex::default(),
        }
    }

    /// Sends the state of the play button, for a page that just opened.
    pub fn announce_state(&self) {
        self.options.events.game_state(&locked(&self.state));
    }

    /// Starts the game with the client chosen in the settings.
    ///
    /// A game that already runs with this account is an answer, not an error.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read, and
    /// [`PlayError::Game`] when the game cannot be prepared.
    pub fn play(self: &Arc<Self>) -> Result<PlayOutcome, PlayError> {
        let config = self.read_config()?;
        self.launch(&config, config.client)
    }

    /// Starts the game with the Java client, whatever the settings say.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read, and
    /// [`PlayError::Game`] when the game cannot be prepared.
    pub fn play_java(self: &Arc<Self>) -> Result<PlayOutcome, PlayError> {
        self.launch(&self.read_config()?, GameClient::Java)
    }

    fn launch(
        self: &Arc<Self>,
        config: &AppConfig,
        chosen: GameClient,
    ) -> Result<PlayOutcome, PlayError> {
        let started_at = files::now_ms();
        self.reporting("Erreur", |feedback| {
            let minecraft = &self.options.minecraft;
            let events = &self.options.events;
            let was_running = minecraft.is_running();
            let published = self.published_pack();
            feedback.progress(0.0);
            let log = |line: &str| events.console_line(line);
            let prepared = match self.playable_horizon(config, chosen) {
                Some(offer) => minecraft.prepare_horizon(config, &offer, feedback, &log),
                None => minecraft.prepare(config, feedback, &log),
            };
            let game = match prepared {
                Err(cause) if cause.is_already_in_game() => {
                    let message = cause.to_string();
                    feedback.status(&message);
                    feedback.progress(0.0);
                    return Ok(PlayOutcome::refused(message));
                }
                prepared => prepared?,
            };
            let client = game.client;

            let (announcing, announced) = mpsc::channel::<()>();
            let actions = Arc::clone(self);
            let console = Arc::clone(self);
            self.change_state(GameState::opening(client));
            game.start(GameEvents {
                on_log: Arc::new(move |line| console.game_said(line)),
                on_exit: Box::new(move |end| {
                    if announced.recv().is_err() {
                        actions.game_ended(&end, started_at);
                    }
                }),
            });
            if !was_running {
                locked(&self.options.stats).start_session(files::now_ms());
                if client == GameClient::Java {
                    self.record_installed_pack(config, published);
                }
            }
            events.status(match client {
                GameClient::Java => "Minecraft s'ouvre, ça peut prendre quelques minutes.",
                GameClient::Horizon => "Horizon est lancé.",
            });
            self.options
                .keep_alive
                .game_started(config.close_launcher_on_game_start);
            drop(announcing);
            Ok(PlayOutcome::launched())
        })
        .inspect_err(|cause| {
            if !self.options.minecraft.is_running() {
                self.change_state(GameState::default());
            }
            if cause.is_horizon_account_refusal() {
                return;
            }
            let trigger = if cause.is_pack_sync() {
                ReportTrigger::SyncFailed
            } else {
                ReportTrigger::LaunchFailed
            };
            self.report_failure(trigger, cause, started_at);
        })
        .map_err(PlayError::from)
    }

    /// Brings the pack up to date without starting the game.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read, and
    /// [`PlayError::Game`] when the game runs or the pack cannot be synchronised.
    pub fn sync_mods(&self) -> Result<(), PlayError> {
        let started_at = files::now_ms();
        let config = self.read_config()?;
        self.reporting("Erreur de synchronisation", |feedback| {
            let published = self.published_pack();
            feedback.progress(0.0);
            self.options.minecraft.sync_only(&config, feedback)?;
            self.record_installed_pack(&config, published);
            feedback.progress(1.0);
            Ok(())
        })
        .inspect_err(|cause| {
            if !matches!(cause, GameError::GameRunning(_)) {
                self.report_failure(ReportTrigger::SyncFailed, cause, started_at);
            }
        })
        .map_err(PlayError::from)
    }

    /// Checks the whole installation and puts the damaged files back.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read, and
    /// [`PlayError::Game`] when the game runs or a file cannot be put back.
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
        .map_err(PlayError::from)
    }

    /// Says whether Horizon is offered and installed.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read.
    pub fn horizon_state(&self) -> Result<HorizonState, PlayError> {
        let config = self.read_config()?;
        Ok(HorizonState {
            available: self.horizon_offer(&config).is_visible(),
            installed: self.options.minecraft.horizon_installed(),
        })
    }

    /// Installs Horizon again from its published archive.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Config`] when the settings cannot be read, and
    /// [`PlayError::Game`] when Horizon runs or cannot be installed.
    pub fn repair_horizon(&self) -> Result<(), PlayError> {
        let offer = self.horizon_offer(&self.read_config()?);
        self.reporting("Erreur de réparation d'Horizon", |feedback| {
            let log = |line: &str| self.options.events.console_line(line);
            feedback.progress(0.0);
            self.options
                .minecraft
                .repair_horizon(&offer, feedback, &log)?;
            feedback.progress(1.0);
            feedback.status("Horizon est réparé.");
            Ok(())
        })
        .map_err(PlayError::from)
    }

    /// Deletes Horizon and its files.
    ///
    /// # Errors
    ///
    /// Returns [`PlayError::Game`] when Horizon runs or its files resist.
    pub fn uninstall_horizon(&self) -> Result<(), PlayError> {
        self.reporting("Erreur de désinstallation d'Horizon", |feedback| {
            self.options.minecraft.uninstall_horizon()?;
            feedback.status("Horizon est désinstallé.");
            Ok(())
        })
        .map_err(PlayError::from)
    }

    fn horizon_offer(&self, config: &AppConfig) -> HorizonOffer {
        HorizonOffer::of(
            self.options.pack_manifest.horizon(&self.options.http),
            dev_mode(config.dev_mode),
            env::var_os(LOCAL_HORIZON).map(PathBuf::from),
        )
    }

    fn playable_horizon(&self, config: &AppConfig, chosen: GameClient) -> Option<HorizonOffer> {
        if chosen == GameClient::Java {
            return None;
        }
        let offer = self.horizon_offer(config);
        let reason = if !offer.is_visible() {
            "Horizon n'est pas disponible pour le moment"
        } else if self.options.minecraft.plays_offline() {
            "Horizon demande un compte Microsoft qui possède Minecraft Java"
        } else {
            return Some(offer);
        };
        self.options
            .events
            .console_line(&format!("{reason} : lancement du client Java."));
        None
    }

    fn change_state(&self, next: GameState) {
        let mut state = locked(&self.state);
        *state = next;
        self.options.events.game_state(&state);
    }

    fn game_said(&self, line: &str) {
        self.options.events.console_line(line);
        if !line.contains(GAME_WINDOW_OPENS) {
            return;
        }
        let mut state = locked(&self.state);
        if state.opening {
            *state = GameState::open();
            self.options.events.game_state(&state);
        }
    }

    fn game_ended(&self, end: &GameEnd, started_at: u64) {
        let PlayActionsOptions {
            minecraft,
            events,
            keep_alive,
            stats,
            ..
        } = &self.options;
        let exit = exit_label(end.code);
        let crash_summary = if end.trigger.is_some() {
            self.crash_summary(end.client, started_at)
        } else {
            Vec::new()
        };
        let reasons = end.corruption.join(", ");
        let suspicion = if reasons.is_empty() {
            String::new()
        } else {
            format!(", corruption: {reasons}")
        };
        events.log(&format!("Minecraft fermé ({exit}){suspicion}"));
        if minecraft.is_running() {
            self.change_state(GameState::open());
        } else {
            locked(stats).end_session(files::now_ms());
            let advice = end
                .trigger
                .and_then(|_| exit_advice(end.code, &crash_summary));
            self.change_state(GameState::closed(advice));
            keep_alive.last_game_exited(end.trigger.is_some() || !end.corruption.is_empty());
        }
        if end.code == Some(0) {
            events.console_line("Minecraft fermé.");
        } else {
            events.console_line(&format!("Minecraft fermé ({exit})."));
        }
        if let Some(trigger) = end.trigger {
            let summary = [format!("Sortie : {exit}")]
                .into_iter()
                .chain(end.corruption.iter().map(|&reason| reason.to_owned()))
                .chain(crash_summary)
                .collect();
            self.options
                .reports
                .report_in_background(trigger.into(), summary, started_at);
            if end.client == GameClient::Horizon {
                events.horizon_crashed();
            }
        }
        if !end.corruption.is_empty() {
            self.repair_after_crash(&end.corruption);
        }
    }

    fn crash_summary(&self, client: GameClient, started_at: u64) -> Vec<String> {
        let session = self
            .options
            .minecraft
            .session_of(client, &locked(&self.options.config).get());
        SessionEvidence::new(&session.instance, files::clock_ms(started_at)).crash_summary()
    }

    fn report_failure(&self, trigger: ReportTrigger, cause: &GameError, started_at: u64) {
        let phase = if trigger == ReportTrigger::SyncFailed {
            "Synchronisation du pack"
        } else {
            "Lancement du jeu"
        };
        self.options.reports.report_in_background(
            trigger,
            vec![phase.to_owned(), cause.to_string()],
            started_at,
        );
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
    ) -> Result<T, GameError> {
        let events = &self.options.events;
        let status = |message: &str| events.status(message);
        let progress = |fraction: f64| events.progress(fraction);
        action(Feedback::new(&status, &progress)).inspect_err(|cause| {
            events.status(&format!("{failure}: {cause}"));
            events.progress(0.0);
        })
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
