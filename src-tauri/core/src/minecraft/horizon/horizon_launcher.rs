use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::super::game_files::GameFiles;
use super::super::game_process::{AccountSeat, PreparedGame};
use super::super::instance_session::InstanceSession;
use super::super::version_resolver::{GameVersion, VersionJson};
use super::super::{GameError, GameProcess};
use super::horizon_engine::{HorizonEngine, PrepareInput};
use super::horizon_offer::folder_of;
use super::{HorizonError, HorizonOffer, HorizonSession};
use crate::auth::{AccountKind, ActiveSession, AuthSession};
use crate::config::ServerInfo;
use crate::java::JavaProvisioner;
use crate::shared::archive::unpack;
use crate::shared::digest::Checksum;
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_client::GameClient;
use crate::shared::game_instance::GameInstance;
use crate::shared::http::{Download, HttpClient, IfInterrupted};
use crate::shared::paths::Paths;

const LOCAL_FOLDER: &str = "local";
const WINDOW_SIZE: &[&str] = &["--width", "1280", "--height", "720"];

#[derive(Debug)]
pub(in super::super) struct HorizonLauncher {
    paths: Paths,
    http: Arc<HttpClient>,
    auth: Arc<AuthSession>,
    files: GameFiles,
    accounts_in_game: Arc<Mutex<HashSet<String>>>,
    pub(in super::super) session: Arc<InstanceSession>,
}

struct ReadyEngine {
    engine: HorizonEngine,
    prepared: PathBuf,
}

impl HorizonLauncher {
    pub(in super::super) fn new(
        launcher_paths: &Paths,
        http: Arc<HttpClient>,
        auth: Arc<AuthSession>,
        accounts_in_game: Arc<Mutex<HashSet<String>>>,
    ) -> Self {
        let paths = Paths::new(launcher_paths.horizon_dir());
        let instance = GameInstance::new(paths.data_dir().join("instance"));
        Self {
            files: GameFiles::new(paths.clone(), Arc::clone(&http)),
            paths,
            http,
            auth,
            accounts_in_game,
            session: Arc::new(InstanceSession::new(instance)),
        }
    }

    pub(in super::super) fn is_installed(&self) -> bool {
        let engines = self.engines_dir();
        files::names_in(&engines)
            .iter()
            .any(|name| HorizonEngine::open(&engines.join(name)).is_some())
    }

    pub(in super::super) fn account_is_offline(&self) -> bool {
        self.auth
            .state()
            .active
            .is_some_and(|account| account.kind == AccountKind::Offline)
    }

    pub(in super::super) fn prepare(
        &self,
        server: &ServerInfo,
        offer: &HorizonOffer,
        java: &JavaProvisioner,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameProcess, GameError> {
        self.session.exclusive(|| {
            let owner = self.owner(feedback)?;
            let seat = AccountSeat::take(&self.accounts_in_game, &owner.profile.id)
                .ok_or_else(|| GameError::AccountInGame(owner.profile.name.clone()))?;
            let running = Arc::clone(&self.session).game_started();
            let ReadyEngine { engine, prepared } = self.ready(offer, java, feedback, log)?;
            let instance = self.session.instance.clone();
            files::create_dirs(instance.dir())?;
            feedback.progress(1.0);
            feedback.status("Lancement d'Horizon...");
            Ok(GameProcess {
                client: GameClient::Horizon,
                game: PreparedGame {
                    program: engine.client(),
                    args: start_arguments(&prepared, instance.dir(), server),
                    dir: instance.dir().to_owned(),
                    session: Some(HorizonSession::of(&owner)),
                    seat,
                },
                running,
                instance,
            })
        })
    }

    pub(in super::super) fn repair(
        &self,
        offer: &HorizonOffer,
        java: &JavaProvisioner,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), GameError> {
        self.session
            .while_game_closed("Ferme Horizon avant de le réparer.", || {
                self.owner(feedback)?;
                for dir in [
                    self.engines_dir(),
                    self.prepared_dir(),
                    self.paths.versions_dir(),
                ] {
                    files::remove_tree(&dir)?;
                }
                self.ready(offer, java, feedback, log)?;
                Ok(())
            })
    }

    pub(in super::super) fn uninstall(&self) -> Result<(), GameError> {
        self.session
            .while_game_closed("Ferme Horizon avant de le désinstaller.", || {
                Ok(files::remove_tree(self.paths.data_dir())?)
            })
    }

    fn owner(&self, feedback: Feedback<'_>) -> Result<ActiveSession, GameError> {
        feedback.status("Vérification du compte Minecraft Java...");
        let session = self.auth.active_session()?;
        if session.profile.kind == AccountKind::Offline {
            return Err(HorizonError::OfflineAccount.into());
        }
        if self.auth.owns_java_edition(&session)? {
            Ok(session)
        } else {
            Err(HorizonError::NotOwned.into())
        }
    }

    fn ready(
        &self,
        offer: &HorizonOffer,
        java: &JavaProvisioner,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<ReadyEngine, GameError> {
        let status = |message: &str| feedback.status(message);
        let (engine, folder) = match offer {
            HorizonOffer::Hidden => return Err(HorizonError::Unavailable.into()),
            HorizonOffer::NoBuild => return Err(HorizonError::NoBuild.into()),
            HorizonOffer::Local(dir) => (
                HorizonEngine::open(dir).ok_or(HorizonError::Incomplete("le moteur local"))?,
                LOCAL_FOLDER.to_owned(),
            ),
            HorizonOffer::Release { url, sha256 } => {
                let scaled = |done: f64| feedback.progress(done * 0.2);
                let downloading = Feedback::new(&status, &scaled);
                (self.engine(url, sha256, downloading)?, folder_of(sha256))
            }
        };
        let prepared = self.prepared_dir().join(&folder);
        if !engine.is_ready(&prepared)? {
            self.prepare_resources(&engine, &prepared, java, feedback, log)?;
        }
        if folder != LOCAL_FOLDER {
            self.forget_older_than(&folder, log);
        }
        Ok(ReadyEngine { engine, prepared })
    }

    fn engine(
        &self,
        url: &str,
        sha256: &str,
        feedback: Feedback<'_>,
    ) -> Result<HorizonEngine, GameError> {
        let folder = folder_of(sha256);
        let dir = self.engines_dir().join(&folder);
        if let Some(engine) = HorizonEngine::open(&dir) {
            return Ok(engine);
        }
        feedback.status("Téléchargement d'Horizon...");
        let extension = if url.to_lowercase().ends_with(".zip") {
            "zip"
        } else {
            "tar.gz"
        };
        let archive = self
            .paths
            .cache_dir()
            .join(format!("horizon-{folder}.{extension}"));
        self.http.download(
            url,
            &archive,
            Download {
                checksum: Checksum::sha256(sha256),
                label: "Horizon",
                if_interrupted: IfInterrupted::Resume,
                on_progress: Some(&|done| feedback.progress(done)),
                ..Download::default()
            },
        )?;
        feedback.status("Extraction d'Horizon...");
        let fresh = files::with_suffix(&dir, ".part");
        unpack(&archive, &fresh).map_err(HorizonError::from)?;
        let engine =
            HorizonEngine::open(&fresh).ok_or(HorizonError::Incomplete("le programme du jeu"))?;
        #[cfg(unix)]
        engine.make_executable()?;
        drop(engine);
        files::remove_tree(&dir)?;
        files::rename(&fresh, &dir)?;
        files::remove_file(&archive)?;
        Ok(HorizonEngine::open(&dir).ok_or(HorizonError::Incomplete("le programme du jeu"))?)
    }

    fn prepare_resources(
        &self,
        engine: &HorizonEngine,
        prepared: &Path,
        java: &JavaProvisioner,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), GameError> {
        let status = |message: &str| feedback.status(message);
        let minecraft = engine.minecraft()?;
        let game_progress = |done: f64| feedback.progress(done.mul_add(0.4, 0.2));
        let version = self.files.install(
            VersionJson::vanilla(&minecraft.version),
            Feedback::new(&status, &game_progress),
            log,
        )?;
        let server_jar = self.server_jar(&version, feedback)?;
        let java_progress = |done: f64| feedback.progress(done.mul_add(0.05, 0.6));
        let java = java
            .for_major(&self.paths, minecraft.java_major)
            .ensure("", Feedback::new(&status, &java_progress))?;
        files::remove_tree(prepared)?;
        files::create_parent(prepared)?;
        feedback.status("Préparation d'Horizon : une à trois minutes la première fois...");
        let resources_progress = |done: f64| feedback.progress(done.mul_add(0.35, 0.65));
        engine.prepare(
            &PrepareInput {
                minecraft_dir: self.paths.data_dir(),
                server_jar: &server_jar,
                java: &java,
                output: prepared,
            },
            Feedback::new(&status, &resources_progress),
            log,
        )?;
        if engine.is_ready(prepared)? {
            Ok(())
        } else {
            Err(HorizonError::Incomplete("les fichiers préparés").into())
        }
    }

    fn server_jar(
        &self,
        version: &GameVersion,
        feedback: Feedback<'_>,
    ) -> Result<PathBuf, GameError> {
        let server = version
            .server
            .as_ref()
            .ok_or(HorizonError::Incomplete("le serveur Minecraft"))?;
        let jar = self.files.client_jar(version).with_file_name("server.jar");
        feedback.status("Téléchargement des données de Minecraft...");
        self.http.download(
            &server.url,
            &jar,
            Download {
                checksum: Checksum::sha1(&server.sha1),
                label: "server.jar",
                ..Download::default()
            },
        )?;
        Ok(jar)
    }

    fn forget_older_than(&self, folder: &str, log: &(dyn Fn(&str) + Sync)) {
        if self.session.other_games_running() {
            return;
        }
        for root in [self.engines_dir(), self.prepared_dir()] {
            for name in files::names_in(&root) {
                if name != folder
                    && let Err(cause) = files::remove_tree(&root.join(name))
                {
                    log(&format!("Ancienne version d'Horizon conservée : {cause}"));
                }
            }
        }
    }

    fn engines_dir(&self) -> PathBuf {
        self.paths.data_dir().join("engine")
    }

    fn prepared_dir(&self) -> PathBuf {
        self.paths.data_dir().join("prepared")
    }
}

fn start_arguments(prepared: &Path, home: &Path, server: &ServerInfo) -> Vec<String> {
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let mut args = vec![
        "--resources".to_owned(),
        text(prepared),
        "--game-dir".to_owned(),
        text(home),
        "--home".to_owned(),
        text(home),
        "--session-stdin".to_owned(),
        "--quickPlayMultiplayer".to_owned(),
        format!("{}:{}", server.host, server.port),
    ];
    args.extend(WINDOW_SIZE.iter().map(|&argument| argument.to_owned()));
    args
}

#[cfg(test)]
mod tests;
