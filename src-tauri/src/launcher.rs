use std::env;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;

use karamon_core::auth::offline_skin::{reset_skin, save_skin};
use karamon_core::auth::{
    AccountStore, AuthError, AuthSession, MinecraftProfile, SkinLookup, TokenStore,
};
use karamon_core::backup::{BackupError, Backups};
use karamon_core::config::{
    AppConfig, Config, ConfigError, MachineProfile, apply_first_run_defaults,
    size_legacy_default_memory,
};
use karamon_core::crashes::crash_reports::{self, CrashReportError};
use karamon_core::discord::{DiscordOptions, DiscordPresence};
use karamon_core::electron_install::remove_electron_program;
use karamon_core::java::{JavaDetector, JavaProvisioner};
use karamon_core::minecraft::{
    FabricInstaller, InstanceSession, MinecraftLauncher, MinecraftLauncherOptions, MinecraftSetup,
};
use karamon_core::modpack::PackManifest;
use karamon_core::play::{GameKeepAlive, PlayActions, PlayActionsOptions, PlayError, PlayEvents};
use karamon_core::reports::{LauncherReports, LauncherReportsOptions};
use karamon_core::screenshots::{self, Pixels, ScreenshotError, ServedImage};
use karamon_core::server::{PingResult, ServerStatus};
use karamon_core::shared::feedback::Feedback;
use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::files::{self, FileError};
use karamon_core::shared::http::{HttpClient, HttpError};
use karamon_core::shared::identity::{JAVA_MAJOR, REPORTS_URL};
use karamon_core::shared::locked::locked;
use karamon_core::shared::paths::{Paths, official_minecraft_dir};
use karamon_core::shared::profile::KaramonProfile;
use karamon_core::shop::{CheckoutOutcome, Shop, ShopError};
use karamon_core::stats::PlayStats;
use karamon_core::system::SystemInfo;
use karamon_core::wiki::Wiki;
use serde::Serialize;
use serde_json::{Map, Value, json};
use tauri::image::Image;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Manager, Url};
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use thiserror::Error;

use crate::checkout_window;
use crate::events::WindowEvents;
use crate::main_window::MainWindow;
use crate::microsoft_window;
use crate::request::{InvalidRequest, OfflineSkin, ReportAnswer, Request};
use crate::updater::{Updater, UpdaterError};

#[derive(Debug, Error)]
pub(crate) enum LauncherError {
    #[error(transparent)]
    Invalid(#[from] InvalidRequest),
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
    Shop(#[from] ShopError),
    #[error(transparent)]
    Updater(#[from] UpdaterError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Window(#[from] tauri::Error),
    #[error("Impossible de charger la page Microsoft: {0}")]
    LoginPage(#[source] tauri::Error),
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
    shop: Shop,
    wiki: Wiki,
    window: MainWindow,
    keep_alive: Arc<GameKeepAlive>,
    events: WindowEvents,
    play: Arc<PlayActions>,
    reports: Arc<LauncherReports>,
    updater: Updater,
    discord: OnceLock<DiscordPresence>,
}

impl Launcher {
    pub(crate) fn new(
        app: &AppHandle,
        paths: &Paths,
        log: Arc<FileLog>,
    ) -> Result<Self, HttpError> {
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
        let javas = Arc::new(JavaDetector::for_launcher(paths));
        let pack_manifest = Arc::new(PackManifest::new(
            &profile,
            paths.pack_versions_file(),
            Arc::clone(&log),
        ));
        let server_status = ServerStatus::new(profile.protocol_version);
        let fabric = FabricInstaller::new(
            Arc::clone(&http),
            &profile.minecraft,
            &profile.fabric_version,
        );
        let bundled_pack_version = profile.version.clone();
        let minecraft = Arc::new(MinecraftLauncher::new(MinecraftLauncherOptions {
            java: JavaProvisioner::new(paths, Arc::clone(&http), Arc::clone(&javas), JAVA_MAJOR),
            paths: paths.clone(),
            http: Arc::clone(&http),
            auth: Arc::clone(&auth),
            profile,
            official_dir: official_minecraft_dir(),
            launcher_version: version.clone(),
        }));
        let stats = Arc::new(Mutex::new(PlayStats::new(
            paths.stats_file(),
            Arc::clone(&log),
        )));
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
        let updater = Updater::new(
            app.clone(),
            Arc::clone(&http),
            Arc::clone(&log),
            events.clone(),
            paths.updates_dir(),
        );
        Ok(Self {
            app: app.clone(),
            version,
            backups: Backups::new(paths.backups_dir(), Arc::clone(&log)),
            shop: Shop::new(Arc::clone(&http)),
            wiki: Wiki::new(Arc::clone(&http), paths.wiki_cache_dir(), Arc::clone(&log)),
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
            updater,
            discord: OnceLock::new(),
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
        self.discord.get_or_init(|| {
            self.log.info("Interface affichée.");
            let reports = Arc::clone(&self.reports);
            thread::spawn(move || reports.start());
            let app = self.app.clone();
            thread::spawn(move || app.state::<Launcher>().leave_electron());
            self.updater.start();
            self.show_on_discord()
        });
        self.play.announce_state();
    }

    fn copy_screenshot(&self, name: &str) -> Result<(), LauncherError> {
        let Pixels {
            width,
            height,
            rgba,
        } = screenshots::pixels(&self.session().instance, name)?;
        let image = Image::new_owned(rgba, width, height);
        Ok(self.app.clipboard().write_image(&image)?)
    }

    pub(crate) fn game_running(&self, running: bool) {
        self.updater.pause(running);
        if let Some(discord) = self.discord.get() {
            discord.game_running(running);
        }
    }

    pub(crate) fn end_play_session(&self) {
        locked(&self.stats).end_session(files::now_ms());
    }

    pub(crate) fn leaving(&self) {
        self.end_play_session();
        self.updater.install_on_quit();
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
            Request::PlayJava => sent(self.play.play_java()?),
            Request::HorizonState => sent(self.play.horizon_state()?),
            Request::RepairHorizon => sent(self.play.repair_horizon()?),
            Request::UninstallHorizon => sent(self.play.uninstall_horizon()?),
            Request::SyncMods => sent(self.play.sync_mods()?),
            Request::Repair => sent(self.play.repair()?),
            Request::PingServer => sent(self.server_status.ping(&self.config().server)),
            Request::OpenInstance => sent(self.open_folder(self.session().instance.dir())?),
            Request::ExportLogs(text) => sent(self.export_logs(&text)?),
            Request::ListMods => sent(self.list_mods()),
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
            Request::LoginOffline(name) => sent(self.login_offline(&name)?),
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
            Request::CopyScreenshot(name) => sent(self.copy_screenshot(&name)?),
            Request::CreateBackup => sent(self.backups.create(&*self.session_to_write()?)?),
            Request::ListBackups => sent(self.backups.list()),
            Request::DeleteBackup(name) => sent(self.backups.delete(&name)?),
            Request::SendManualReport => sent(self.reports.send_manual()),
            Request::AnswerReportConsent(ReportAnswer { id, answer }) => {
                sent(self.reports.answer_consent(&id, answer))
            }
            Request::ShopCatalog => sent(self.shop.catalog()),
            Request::ShopCheckout(offer_id) => sent(self.shop.checkout(
                &offer_id,
                self.auth.state().active.as_ref(),
                |page| self.pay(page),
            )?),
            Request::ShopPortal => {
                if let Some(address) = self.shop.portal_url() {
                    self.app.opener().open_url(address, None::<&str>)?;
                }
                sent(())
            }
            Request::WikiIndex => sent(self.wiki.index()),
            Request::WikiPage(slug) => sent(self.wiki.page(&slug)),
            Request::UpdateInstall => {
                self.updater.install_now();
                sent(())
            }
            Request::UpdateCheck => sent(self.updater.check()?),
        }
    }

    fn login_offline(&self, name: &str) -> Result<MinecraftProfile, LauncherError> {
        let profile = self.auth.login_offline(name)?;
        self.log.info(&format!(
            "Compte sans licence enregistré : {} ({})",
            profile.name, profile.id
        ));
        Ok(profile)
    }

    fn list_mods(&self) -> Value {
        let instance = &self.session().instance;
        json!({ "dir": instance.mods_dir(), "mods": instance.list_mods() })
    }

    fn leave_electron(&self) {
        if !cfg!(windows) || bundle_type().is_none() {
            return;
        }
        let Some(local_app_data) = env::var_os("LOCALAPPDATA") else {
            return;
        };
        match remove_electron_program(Path::new(&local_app_data)) {
            Ok(true) => self.log.info("Ancien launcher Electron désinstallé."),
            Ok(false) => {}
            Err(cause) => self.log.warn(&format!(
                "Ancien launcher Electron impossible à désinstaller : {cause}"
            )),
        }
    }

    fn show_on_discord(&self) -> DiscordPresence {
        let config = Arc::clone(&self.config);
        let server_status = self.server_status;
        DiscordPresence::start(DiscordOptions {
            log: Arc::clone(&self.log),
            player_count: Box::new(move || {
                let server = locked(&config).get().server;
                match server_status.ping(&server) {
                    PingResult::Online(online) => Some(online.players),
                    PingResult::Offline => None,
                }
            }),
        })
    }

    fn pay(&self, page: Url) -> CheckoutOutcome {
        checkout_window::pay(&self.app, self.window.current().as_ref(), page).unwrap_or_else(
            |cause| {
                self.log.warn(&format!("Fenêtre de paiement : {cause}"));
                CheckoutOutcome::Failed
            },
        )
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
            .set_file_name(format!("karamon-logs-{}.txt", files::now_ms()))
            .add_filter("Fichiers texte", &["txt"]);
        if let Ok(desktop) = self.app.path().desktop_dir() {
            dialog = dialog.set_directory(desktop);
        }
        if let Some(window) = self.window.current() {
            dialog = dialog.set_parent(&window);
        }
        let Some(chosen) = dialog.blocking_save_file() else {
            return Ok(false);
        };
        let file = chosen
            .into_path()
            .map_err(tauri_plugin_dialog::Error::from)?;
        files::write_atomic(&file, text.as_bytes())?;
        Ok(true)
    }
}

fn sent(value: impl Serialize) -> Result<Value, LauncherError> {
    Ok(serde_json::to_value(value)?)
}
