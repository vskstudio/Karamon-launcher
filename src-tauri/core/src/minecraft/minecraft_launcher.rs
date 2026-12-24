use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf, absolute};
use std::sync::{Arc, Mutex};

use jiff::ZonedDateTime;

use super::fabric_installer::FabricInstaller;
use super::game_launcher::{GameLauncher, LaunchSpec};
use super::horizon::{HorizonLauncher, HorizonOffer};
use super::pack_client_settings::apply_pack_client_settings;
use super::player_toggles::{ToggleTrigger, reconcile_player_toggles};
use super::servers_dat::ServersDat;
use super::shader_policy::ShaderPolicy;
use super::{GameError, GameProcess, InstanceSession};
use crate::auth::AuthSession;
use crate::config::{AppConfig, ConfigError};
use crate::integrity::config_repair::{ConfigRepair, repair_corrupt_configs};
use crate::integrity::file_verifier::Verification;
use crate::integrity::repair_summary::repair_summary;
use crate::java::JavaProvisioner;
use crate::modpack::{
    ModpackSync, SyncRequest, has_whole_pack, installed_fabric, installed_pack_jars,
};
use crate::modtoggles::mod_toggles::ModToggles;
use crate::potato::hardware::{PACK_MIN_MEMORY_MB, capped_memory_mb, gigabytes, potato_jvm_args};
use crate::shared::dev_mode::dev_mode;
use crate::shared::durable_file::DurableFileError;
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_client::GameClient;
use crate::shared::game_instance::GameInstance;
use crate::shared::graphics_preset::GraphicsPreset;
use crate::shared::http::HttpClient;
use crate::shared::identity::{JAVA_MAJOR, PROFILE_NAME, SERVER_HOST};
use crate::shared::locked::locked;
use crate::shared::paths::Paths;
use crate::shared::profile::KaramonProfile;
use crate::system::total_memory_mb;

/// What a repair found damaged and put back.
#[derive(Debug, Clone, Default)]
pub struct RepairReport {
    pub(crate) damaged: Vec<String>,
    pub(crate) configs: ConfigRepair,
}

/// What the launcher of the game relies on.
#[derive(Debug)]
pub struct MinecraftLauncherOptions {
    /// Where the launcher keeps its files.
    pub paths: Paths,
    /// The network client.
    pub http: Arc<HttpClient>,
    /// The accounts of the player.
    pub auth: Arc<AuthSession>,
    /// The provider of Java.
    pub java: JavaProvisioner,
    /// The pack to install.
    pub profile: KaramonProfile,
    /// The folder of the official Minecraft launcher.
    pub official_dir: PathBuf,
    /// The launcher version, told to the game.
    pub launcher_version: String,
}

#[derive(Debug)]
pub(crate) struct ServerListSetup {
    pub(crate) dir: PathBuf,
    pub(crate) result: Result<(), DurableFileError>,
}

/// Installs the pack and the game, and prepares the game to start.
#[derive(Debug)]
pub struct MinecraftLauncher {
    default_instance_dir: PathBuf,
    official_dir: PathBuf,
    http: Arc<HttpClient>,
    java: JavaProvisioner,
    profile: KaramonProfile,
    game: GameLauncher,
    horizon: HorizonLauncher,
    sessions: Mutex<HashMap<String, Arc<InstanceSession>>>,
}

impl MinecraftLauncher {
    /// Builds the launcher. Nothing is read or downloaded yet.
    pub fn new(options: MinecraftLauncherOptions) -> Self {
        let MinecraftLauncherOptions {
            paths,
            http,
            auth,
            java,
            profile,
            official_dir,
            launcher_version,
        } = options;
        let accounts_in_game = Arc::default();
        Self {
            horizon: HorizonLauncher::new(
                &paths,
                Arc::clone(&http),
                Arc::clone(&auth),
                Arc::clone(&accounts_in_game),
            ),
            default_instance_dir: paths.instance_dir(PROFILE_NAME),
            official_dir,
            game: GameLauncher::new(
                paths,
                Arc::clone(&http),
                auth,
                &launcher_version,
                accounts_in_game,
            ),
            http,
            java,
            profile,
            sessions: Mutex::default(),
        }
    }

    pub(crate) fn instance_dir(&self, config: &AppConfig) -> PathBuf {
        if config.mc_game_dir.is_empty() {
            self.default_instance_dir.clone()
        } else {
            PathBuf::from(&config.mc_game_dir)
        }
    }

    pub(super) fn fabric(&self, game_dir: &Path) -> FabricInstaller {
        let version = installed_fabric(&GameInstance::new(game_dir));
        FabricInstaller::new(
            Arc::clone(&self.http),
            &self.profile.minecraft,
            version.as_ref().unwrap_or(&self.profile.fabric_version),
        )
    }

    /// The session of the game folder chosen in `config`.
    ///
    /// The same folder always gives the same session.
    pub fn session(&self, config: &AppConfig) -> Arc<InstanceSession> {
        let dir = resolved(&self.instance_dir(config));
        let key = dir.to_string_lossy();
        let key = if cfg!(windows) {
            key.to_lowercase()
        } else {
            key.into_owned()
        };
        let mut sessions = locked(&self.sessions);
        let session = sessions
            .entry(key)
            .or_insert_with(|| Arc::new(InstanceSession::new(GameInstance::new(dir))));
        Arc::clone(session)
    }

    pub(crate) fn is_running(&self) -> bool {
        locked(&self.sessions)
            .values()
            .chain([&self.horizon.session])
            .any(|session| session.game_running())
    }

    pub(crate) fn session_of(
        &self,
        client: GameClient,
        config: &AppConfig,
    ) -> Arc<InstanceSession> {
        match client {
            GameClient::Java => self.session(config),
            GameClient::Horizon => Arc::clone(&self.horizon.session),
        }
    }

    pub(crate) fn plays_offline(&self) -> bool {
        self.horizon.account_is_offline()
    }

    pub(crate) fn horizon_installed(&self) -> bool {
        self.horizon.is_installed()
    }

    pub(crate) fn prepare_horizon(
        &self,
        config: &AppConfig,
        offer: &HorizonOffer,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameProcess, GameError> {
        self.horizon
            .prepare(&config.server, offer, &self.java, feedback, log)
    }

    pub(crate) fn repair_horizon(
        &self,
        offer: &HorizonOffer,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), GameError> {
        self.horizon.repair(offer, &self.java, feedback, log)
    }

    pub(crate) fn uninstall_horizon(&self) -> Result<(), GameError> {
        self.horizon.uninstall()
    }

    pub(crate) fn ensure_server_lists(
        &self,
        game_dir: &Path,
        config: &AppConfig,
    ) -> Vec<ServerListSetup> {
        let host = Some(config.server.host.as_str())
            .filter(|host| !host.is_empty())
            .unwrap_or(SERVER_HOST);
        let dev = dev_mode(config.dev_mode);
        let mut seen = HashSet::new();
        [game_dir, &self.official_dir]
            .into_iter()
            .filter(|dir| seen.insert(resolved(dir).to_string_lossy().to_lowercase()))
            .map(|dir| {
                let servers = ServersDat::new(dir);
                let result = servers
                    .ensure_server(host, PROFILE_NAME, dev)
                    .and_then(|()| {
                        if dev {
                            servers.ensure_dev_server(PROFILE_NAME)
                        } else {
                            Ok(())
                        }
                    });
                ServerListSetup {
                    dir: dir.to_owned(),
                    result,
                }
            })
            .collect()
    }

    /// Installs what is missing and builds the command that starts the game.
    ///
    /// # Errors
    ///
    /// Returns [`GameError::AccountInGame`] when the account already plays,
    /// [`GameError::PackSync`] when the pack cannot be synchronised, and the variant
    /// of the step that failed otherwise: account, Java, download or file.
    pub fn prepare(
        &self,
        config: &AppConfig,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameProcess, GameError> {
        let session = self.session(config);
        session.exclusive(|| self.launch_steps(&session, config, feedback, log))
    }

    pub(crate) fn sync_only(
        &self,
        config: &AppConfig,
        feedback: Feedback<'_>,
    ) -> Result<RepairReport, GameError> {
        self.install_closed(
            "Ferme Minecraft avant de synchroniser le pack.",
            "sync",
            config,
            Verification::Changes,
            feedback,
        )
    }

    /// Checks every installed file against its digest and puts the damaged ones back.
    ///
    /// # Errors
    ///
    /// Returns [`GameError::Joined`] around the cause: [`GameError::GameRunning`]
    /// while the game runs, or the variant of the step that failed.
    pub fn repair(
        &self,
        config: &AppConfig,
        feedback: Feedback<'_>,
    ) -> Result<RepairReport, GameError> {
        self.install_closed(
            "Ferme Minecraft avant de réparer l'installation.",
            "repair",
            config,
            Verification::Everything,
            feedback,
        )
    }

    /// Turns mods on or off to follow a change of the settings.
    ///
    /// `current` reads the settings again once no other operation holds the game
    /// folder. While the game runs, the change waits for the next launch.
    ///
    /// # Errors
    ///
    /// Returns the [`ConfigError`] of `current`.
    pub fn apply_mod_toggles(
        &self,
        before: &AppConfig,
        after: &AppConfig,
        current: impl FnOnce() -> Result<AppConfig, ConfigError>,
        feedback: Feedback<'_>,
    ) -> Result<(), ConfigError> {
        let triggers = ToggleTrigger::changed(before, after);
        let Some(first) = triggers.first() else {
            return Ok(());
        };
        let session = self.session(after);
        session.exclusive(|| {
            let config = current()?;
            if session.game_running() {
                for trigger in &triggers {
                    feedback.status(format!(
                        "{} : appliqué au prochain lancement du jeu.",
                        trigger.label()
                    ));
                }
                return Ok(());
            }
            let instance = &session.instance;
            reconcile_player_toggles(
                instance,
                &config,
                installed_pack_jars(instance).as_ref(),
                *first,
                feedback,
            );
            Ok(())
        })
    }

    fn install_closed(
        &self,
        refusal: &'static str,
        name: &'static str,
        config: &AppConfig,
        verification: Verification,
        feedback: Feedback<'_>,
    ) -> Result<RepairReport, GameError> {
        let session = self.session(config);
        session.joined(name, || {
            session.while_game_closed(refusal, || {
                self.prepare_game_dir(&session.instance, config, feedback)?;
                self.install_pack(&session.instance, config, verification, feedback)
            })
        })
    }

    fn launch_steps(
        &self,
        session: &Arc<InstanceSession>,
        config: &AppConfig,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameProcess, GameError> {
        let instance = &session.instance;
        let status = |message: &str| feedback.status(message);
        let pack_in_use = session.game_running();
        if !pack_in_use {
            self.prepare_game_dir(instance, config, feedback)?;
        }
        let java = self.java.ensure(
            &config.java_path,
            Feedback::new(&status, &|done| feedback.progress(done * 0.1)),
        )?;

        let configured_mb = if pack_in_use {
            feedback
                .status("Un autre Minecraft tourne déjà : le pack est lancé sans synchronisation.");
            config.second_instance_memory_mb
        } else {
            feedback.status("Synchronisation du pack...");
            let scaled = |done: f64| feedback.progress(done.mul_add(0.25, 0.1));
            let scaled = Feedback::new(&status, &scaled);
            match self.install_pack(instance, config, Verification::Changes, scaled) {
                Err(GameError::Pack(cause)) if cause.is_offline() && has_whole_pack(instance) => {
                    feedback.status(
                        "Serveur du pack injoignable : le jeu démarre avec le pack déjà installé.",
                    );
                }
                synced => drop(synced.map_err(|cause| GameError::PackSync(Box::new(cause)))?),
            }
            config.memory_mb
        };
        let (memory_mb, jvm_args) = jvm_settings(config, configured_mb, total_memory_mb());
        warn_about_memory(memory_mb, configured_mb, feedback);

        let running = Arc::clone(session).game_started();
        let spec = LaunchSpec {
            fabric: self.fabric(instance.dir()),
            java,
            memory_mb,
            jvm_args: &jvm_args,
            game_dir: instance.dir(),
            dev_mode: dev_mode(config.dev_mode),
        };
        let scaled = |done: f64| feedback.progress(done.mul_add(0.65, 0.35));
        let game = self
            .game
            .prepare(spec, Feedback::new(&status, &scaled), log)?;
        Ok(GameProcess {
            client: GameClient::Java,
            game,
            running,
            instance: instance.clone(),
        })
    }

    fn install_pack(
        &self,
        instance: &GameInstance,
        config: &AppConfig,
        verification: Verification,
        feedback: Feedback<'_>,
    ) -> Result<RepairReport, GameError> {
        let shaders = ShaderPolicy::new(instance);
        let installed = self.install_files(instance, &shaders, verification, feedback);
        if let Err(cause) = shaders.save() {
            feedback.status(format!("Choix de shader non enregistré : {cause}"));
        }
        let (report, pack_jars) = installed?;
        reconcile_player_toggles(
            instance,
            config,
            Some(&pack_jars),
            ToggleTrigger::Sync,
            feedback,
        );
        Ok(report)
    }

    fn install_files(
        &self,
        instance: &GameInstance,
        shaders: &ShaderPolicy<'_>,
        verification: Verification,
        feedback: Feedback<'_>,
    ) -> Result<(RepairReport, HashSet<String>), GameError> {
        let profile = &self.profile;
        let disabled_jar_reason = format!("Java {JAVA_MAJOR}");
        let sync = ModpackSync::new(
            &self.http,
            &profile.client_disabled_jar_prefixes,
            &disabled_jar_reason,
            profile.client_options.clone(),
        );
        let result = sync.sync(SyncRequest {
            base_url: &profile.cdn_base_url,
            instance,
            parked_jars: &ModToggles::new(instance).parked_jars(),
            player_settings: shaders,
            verification,
            feedback,
        })?;
        let configs = repair_corrupt_configs(instance, ZonedDateTime::now().date());
        if let Some(copies) = configs
            .backup_dir
            .as_ref()
            .filter(|_| !configs.repaired.is_empty())
        {
            feedback.status(format!(
                "{} Copies abîmées: {}/",
                repair_summary(0, configs.repaired.len()),
                files::file_name(copies)
            ));
        }
        let options = result.client_options.as_ref();
        apply_pack_client_settings(instance, &profile.minecraft, options, shaders, feedback);
        let report = RepairReport {
            damaged: result.damaged,
            configs,
        };
        Ok((report, result.pack_jars))
    }

    fn prepare_game_dir(
        &self,
        instance: &GameInstance,
        config: &AppConfig,
        feedback: Feedback<'_>,
    ) -> Result<(), GameError> {
        files::create_dirs(&instance.mods_dir())?;
        for setup in self.ensure_server_lists(instance.dir(), config) {
            if let Err(cause) = setup.result {
                let dir = setup.dir.display();
                feedback.status(format!("Avertissement servers.dat ({dir}): {cause}"));
            }
        }
        Ok(())
    }
}

fn resolved(dir: &Path) -> PathBuf {
    absolute(dir).unwrap_or_else(|_| dir.to_owned())
}

fn jvm_settings(config: &AppConfig, memory_mb: u64, total_mb: u64) -> (u64, String) {
    if config.graphics_preset != GraphicsPreset::Light {
        return (memory_mb, config.jvm_args.clone());
    }
    let mut args = potato_jvm_args(&config.jvm_args).to_vec();
    args.extend(Some(config.jvm_args.trim()).filter(|own| !own.is_empty()));
    (capped_memory_mb(total_mb, memory_mb), args.join(" "))
}

fn warn_about_memory(memory_mb: u64, configured_mb: u64, feedback: Feedback<'_>) {
    let given = gigabytes(memory_mb);
    if memory_mb < configured_mb {
        feedback.status(format!(
            "Graphismes Léger : le jeu démarre avec {given} Go de mémoire (réglage : {} Go).",
            gigabytes(configured_mb)
        ));
    }
    if memory_mb < PACK_MIN_MEMORY_MB {
        feedback.status(format!(
            "Attention : avec {given} Go de mémoire, le pack risque de planter au chargement (il lui faut {} Go).",
            gigabytes(PACK_MIN_MEMORY_MB)
        ));
    }
}

#[cfg(test)]
mod tests;
