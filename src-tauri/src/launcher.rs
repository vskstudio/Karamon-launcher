use std::path::Path;
use std::sync::{Arc, Mutex, Once};
use std::thread;

use karamon_core::auth::offline_skin::{reset_skin, save_skin};
use karamon_core::auth::{AccountStore, AuthError, AuthSession, SkinLookup, TokenStore};
use karamon_core::backup::{BackupError, Backups};
use karamon_core::config::{
    AppConfig, Config, ConfigError, MachineProfile, apply_first_run_defaults,
    size_legacy_default_memory,
};
use karamon_core::crashes::crash_reports::{self, CrashReportError};
use karamon_core::java::{JavaDetector, JavaProvisioner};
use karamon_core::minecraft::{
    FabricInstaller, InstanceSession, MinecraftLauncher, MinecraftLauncherOptions, MinecraftSetup,
};
use karamon_core::modpack::PackManifest;
use karamon_core::play::{GameKeepAlive, PlayActions, PlayActionsOptions, PlayError, PlayEvents};
use karamon_core::reports::{LauncherReports, LauncherReportsOptions};
use karamon_core::screenshots::{self, ScreenshotError, ServedImage};
use karamon_core::server::ServerStatus;
use karamon_core::shared::feedback::Feedback;
use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::files::{self, FileError};
use karamon_core::shared::http::{HttpClient, HttpError};
use karamon_core::shared::identity::REPORTS_URL;
use karamon_core::shared::locked::locked;
use karamon_core::shared::paths::{Paths, official_minecraft_dir};
use karamon_core::shared::profile::KaramonProfile;
use karamon_core::stats::PlayStats;
use karamon_core::system::SystemInfo;
use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use thiserror::Error;

use crate::events::WindowEvents;
use crate::main_window::MainWindow;
use crate::microsoft_window;
use crate::request::{InvalidRequest, OfflineSkin, ReportAnswer, Request};

#[derive(Debug, Error)]
pub(crate) enum LauncherError {
    #[error(transparent)]
    Invalid(#[from] InvalidRequest),
    #[error("{0} : pas encore disponible dans cette version d’essai du launcher.")]
    NotPorted(&'static str),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Play(#[from] PlayError),
    #[error(transparent)]
    Auth(#[from] AuthError),
    #[error(transparent)]
    Crash(#[from] CrashReportError),
    #[error(transparent)]
    Screenshot(#[from] ScreenshotError),
    #[error(transparent)]
    Backup(#[from] BackupError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Window(#[from] tauri::Error),
    #[error(transparent)]
    Opener(#[from] tauri_plugin_opener::Error),
    #[error(transparent)]
    Clipboard(#[from] tauri_plugin_clipboard_manager::Error),
    #[error(transparent)]
    Dialog(#[from] tauri_plugin_dialog::Error),
    #[error("réponse impossible à transmettre : {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug)]
pub(crate) struct Launcher {
    app: AppHandle,
    version: String,
    paths: Paths,
    log: Arc<FileLog>,
    config: Arc<Mutex<Config>>,
    auth: Arc<AuthSession>,
    skins: SkinLookup,
    http: Arc<HttpClient>,
    javas: Arc<JavaDetector>,
    minecraft: Arc<MinecraftLauncher>,
    setup: MinecraftSetup,
    pack_manifest: Arc<PackManifest>,
    server_status: ServerStatus,
    stats: Arc<Mutex<PlayStats>>,
    backups: Backups,
    window: MainWindow,
    keep_alive: Arc<GameKeepAlive>,
    events: WindowEvents,
    play: Arc<PlayActions>,
    reports: Arc<LauncherReports>,
    background: Once,
}

impl Launcher {
    pub(crate) fn new(app: &AppHandle, paths: Paths, log: Arc<FileLog>) -> Result<Self, HttpError> {
        let version = app.package_info().version.to_string();
        let profile = KaramonProfile::embedded();
        let http = Arc::new(HttpClient::new(&version)?);
        let config = Arc::new(Mutex::new(Config::load(
            paths.config_file(),
            Arc::clone(&log),
        )));
        let auth = Arc::new(AuthSession::new(
            Arc::clone(&http),
            TokenStore::new(paths.auth_cache()),
            AccountStore::new(paths.accounts_file()),
        ));
        let javas = Arc::new(JavaDetector::for_launcher(&paths));
        let pack_manifest = Arc::new(PackManifest::new(
            format!("{}pack.json", profile.cdn_base_url),
            paths.pack_versions_file(),
            profile.minecraft.clone(),
            profile.fabric_version.clone(),
        ));
        let server_status = ServerStatus::new(profile.protocol_version);
        let fabric = FabricInstaller::new(
            Arc::clone(&http),
            &profile.minecraft,
            &profile.fabric_version,
        );
        let bundled_pack_version = profile.version.clone();
        let minecraft = Arc::new(MinecraftLauncher::new(MinecraftLauncherOptions {
            java: JavaProvisioner::new(&paths, Arc::clone(&http), Arc::clone(&javas)),
            paths: paths.clone(),
            http: Arc::clone(&http),
            auth: Arc::clone(&auth),
            profile,
            official_dir: official_minecraft_dir(),
            launcher_version: version.clone(),
        }));
        let stats = Arc::new(Mutex::new(PlayStats::new(paths.stats_file())));
        let window = MainWindow::new(app.clone(), Arc::clone(&log));
        let keep_alive = Arc::new(GameKeepAlive::new(
            Box::new(window.clone()),
            !cfg!(target_os = "macos"),
        ));
        let events = WindowEvents::new(app.clone(), Arc::clone(&log));
        let reports = Arc::new(LauncherReports::new(LauncherReportsOptions {
            reports_url: REPORTS_URL.to_owned(),
            reports_dir: paths.reports_dir(),
            launcher_log: paths.launcher_log(),
            launcher_version: version.clone(),
            bundled_pack_version,
            pack_manifest: Arc::clone(&pack_manifest),
            http: Arc::clone(&http),
            config: Arc::clone(&config),
            javas: Arc::clone(&javas),
            auth: Arc::clone(&auth),
            minecraft: Arc::clone(&minecraft),
            events: Arc::new(events.clone()),
        }));
        let play = Arc::new(PlayActions::new(PlayActionsOptions {
            config: Arc::clone(&config),
            minecraft: Arc::clone(&minecraft),
            pack_manifest: Arc::clone(&pack_manifest),
            http: Arc::clone(&http),
            keep_alive: Arc::clone(&keep_alive),
            stats: Arc::clone(&stats),
            reports: Arc::clone(&reports),
            events: Arc::new(events.clone()),
        }));
        Ok(Self {
            app: app.clone(),
            version,
            backups: Backups::new(paths.backups_dir()),
            paths,
            log,
            config,
            auth,
            skins: SkinLookup::new(Arc::clone(&http)),
            http,
            javas,
            minecraft,
            setup: MinecraftSetup::new(fabric, official_minecraft_dir()),
            pack_manifest,
            server_status,
            stats,
            window,
            keep_alive,
            events,
            play,
            reports,
            background: Once::new(),
        })
    }

    pub(crate) fn start(&self) -> tauri::Result<()> {
        if let Err(cause) = self.size_to_the_machine() {
            self.log.warn(&format!(
                "Réglages de première installation ignorés : {cause}"
            ));
        }
        self.window.open()
    }

    pub(crate) fn screenshot(&self, url_path: &str) -> Option<ServedImage> {
        screenshots::serve(&self.session().instance, url_path)
    }

    pub(crate) fn interface_ready(&self) {
        let reports = Arc::clone(&self.reports);
        self.background.call_once(|| {
            thread::spawn(move || reports.start());
        });
    }

    pub(crate) fn leaving(&self) {
        locked(&self.stats).end_session(files::now_ms());
    }

    pub(crate) fn window_requested(&self) {
        self.keep_alive.window_requested();
    }

    pub(crate) fn all_windows_closed(&self) {
        self.keep_alive.all_windows_closed();
    }

    pub(crate) fn answer(&self, channel: &str, input: Value) -> Result<Value, LauncherError> {
        match Request::parse(channel, input)? {
            Request::Minimize => sent(self.window.minimize()?),
            Request::ToggleMaximize => sent(self.window.toggle_maximize()?),
            Request::Close => sent(self.window.close_window()?),
            Request::GetConfig => sent(self.config()),
            Request::SaveConfig(updates) => sent(self.save_config(&updates)?),
            Request::SetupMinecraft => sent(self.setup.run(&self.config, &self.minecraft)?),
            Request::Play => sent(self.play.play()?),
            Request::SyncMods => sent(self.play.sync_mods()?),
            Request::Repair => sent(self.play.repair()?),
            Request::PingServer => sent(self.server_status.ping(&self.config().server)),
            Request::OpenInstance => sent(self.open_folder(self.session().instance.dir())?),
            Request::OpenData => sent(self.open_folder(self.paths.data_dir())?),
            Request::ExportLogs(text) => sent(self.export_logs(&text)?),
            Request::ListMods => {
                let instance = &self.session().instance;
                sent(json!({ "dir": instance.mods_dir(), "mods": instance.list_mods() }))
            }
            Request::SystemInfo => sent(SystemInfo::read(&self.version)),
            Request::ListJava => sent(self.javas.list()),
            Request::OpenExternal(address) => {
                sent(self.app.opener().open_url(address, None::<&str>)?)
            }
            Request::ListCrashes => sent(crash_reports::list(&self.session().instance)),
            Request::ReadCrash(name) => sent(crash_reports::read(&self.session().instance, &name)?),
            Request::DeleteCrash(name) => {
                sent(crash_reports::delete(&self.session().instance, &name)?)
            }
            Request::CopyCrash(name) => {
                let report = crash_reports::read(&self.session().instance, &name)?;
                sent(self.app.clipboard().write_text(report)?)
            }
            Request::RevealCrash(name) => {
                let report = crash_reports::report_path(&self.session().instance, &name)?;
                sent(self.app.opener().reveal_item_in_dir(report)?)
            }
            Request::PackInfo => {
                let game_dir = self.session().instance.dir().to_string_lossy().into_owned();
                sent(self.pack_manifest.info(&self.http, &game_dir))
            }
            Request::SkinUrl(profile) => {
                sent(self.skins.skin_for(&profile, &self.session().instance))
            }
            Request::SaveOfflineSkin(OfflineSkin { name, png, model }) => sent(save_skin(
                &self.session_to_write()?.instance,
                &name,
                &png,
                model,
            )?),
            Request::ResetOfflineSkin(name) => {
                sent(reset_skin(&self.session_to_write()?.instance, &name)?)
            }
            Request::Login => sent(
                self.auth
                    .login(|attempt| microsoft_window::browse(&self.app, attempt))?,
            ),
            Request::LoginOffline(name) => {
                let profile = self.auth.login_offline(&name)?;
                self.log.info(&format!(
                    "Compte sans licence enregistré : {} ({})",
                    profile.name, profile.id
                ));
                sent(profile)
            }
            Request::CheckName(name) => sent(self.auth.check_name(&name)),
            Request::SwitchAccount(id) => sent(self.auth.switch_to(&id)?),
            Request::Logout => sent(self.auth.logout()?),
            Request::GetSession => sent(self.auth.state()),
            Request::GetStats => sent(locked(&self.stats).read()),
            Request::ResetStats => sent(locked(&self.stats).reset()),
            Request::ListScreenshots => sent(screenshots::list(&self.session().instance)),
            Request::DeleteScreenshot(name) => {
                sent(screenshots::delete(&self.session().instance, &name)?)
            }
            Request::CreateBackup => sent(self.backups.create(&*self.session_to_write()?)?),
            Request::ListBackups => sent(self.backups.list()),
            Request::DeleteBackup(name) => sent(self.backups.delete(&name)?),
            Request::SendManualReport => sent(self.reports.send_manual()),
            Request::AnswerReportConsent(ReportAnswer { id, send, always }) => {
                sent(self.reports.answer_consent(&id, send, always))
            }
            Request::NotPorted(feature) => Err(LauncherError::NotPorted(feature)),
        }
    }

    fn config(&self) -> AppConfig {
        locked(&self.config).get()
    }

    fn session(&self) -> Arc<InstanceSession> {
        self.minecraft.session(&self.config())
    }

    fn session_to_write(&self) -> Result<Arc<InstanceSession>, ConfigError> {
        let config = locked(&self.config).get_read()?;
        Ok(self.minecraft.session(&config))
    }

    fn save_config(&self, updates: &Map<String, Value>) -> Result<AppConfig, ConfigError> {
        let (before, after) = {
            let mut config = locked(&self.config);
            let before = config.get();
            (before, config.set(updates)?)
        };
        let config = Arc::clone(&self.config);
        let minecraft = Arc::clone(&self.minecraft);
        let events = self.events.clone();
        let log = Arc::clone(&self.log);
        let saved = after.clone();
        thread::spawn(move || {
            let status = |message: &str| events.status(message);
            let feedback = Feedback::new(&status, &|_| {});
            let current = || locked(&config).get_read();
            if let Err(cause) = minecraft.apply_mod_toggles(&before, &saved, current, feedback) {
                let message = format!(
                    "Réglages enregistrés, mais leur application aux mods a échoué : {cause}"
                );
                log.warn(&message);
                events.console_line(&message);
            }
        });
        Ok(after)
    }

    fn size_to_the_machine(&self) -> Result<(), ConfigError> {
        let mut config = locked(&self.config);
        if !config.is_first_run() && config.get().memory_sized_to_machine {
            return Ok(());
        }
        let system = SystemInfo::read(&self.version);
        let machine = MachineProfile {
            total_mem_mb: system.total_mem_mb,
            low_end_reasons: &system.low_end_reasons,
        };
        let session = self.minecraft.session(&config.get());
        apply_first_run_defaults(&mut config, &session.instance, machine, &self.log)?;
        size_legacy_default_memory(&mut config, machine, &self.log)
    }

    fn open_folder(&self, dir: &Path) -> Result<(), LauncherError> {
        files::create_dirs(dir)?;
        Ok(self
            .app
            .opener()
            .open_path(dir.to_string_lossy(), None::<&str>)?)
    }

    fn export_logs(&self, text: &str) -> Result<bool, LauncherError> {
        let mut dialog = self
            .app
            .dialog()
            .file()
            .set_title("Exporter les logs")
            .set_directory(self.app.path().desktop_dir()?)
            .set_file_name(format!("karamon-logs-{}.txt", files::now_ms()))
            .add_filter("Fichiers texte", &["txt"]);
        if let Some(window) = self.window.current() {
            dialog = dialog.set_parent(&window);
        }
        let Some(chosen) = dialog
            .blocking_save_file()
            .and_then(|chosen| chosen.into_path().ok())
        else {
            return Ok(false);
        };
        files::write_atomic(&chosen, text.as_bytes())?;
        Ok(true)
    }
}

fn sent(value: impl Serialize) -> Result<Value, LauncherError> {
    Ok(serde_json::to_value(value)?)
}
