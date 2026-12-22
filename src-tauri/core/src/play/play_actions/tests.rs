use tempfile::TempDir;

use super::super::KeepAliveWindow;
use super::*;
use crate::auth::{AccountStore, AuthSession, TokenStore};
use crate::java::{JavaDetector, JavaProvisioner};
use crate::minecraft::MinecraftLauncherOptions;
use crate::shared::file_log::FileLog;
use crate::shared::paths::Paths;
use crate::shared::profile::KaramonProfile;

const NOWHERE: &str = "http://127.0.0.1:9/";

struct NoWindow;

impl KeepAliveWindow for NoWindow {
    fn hide(&self) {}
    fn reveal(&self) {}
    fn close(&self) {}
    fn quit(&self) {}
}

#[derive(Default)]
struct Seen(Mutex<Vec<String>>);

impl Seen {
    fn push(&self, line: String) {
        locked(&self.0).push(line);
    }
}

impl PlayEvents for Seen {
    fn status(&self, message: &str) {
        self.push(format!("statut {message}"));
    }
    fn progress(&self, fraction: f64) {
        self.push(format!("progrès {fraction}"));
    }
    fn console_line(&self, line: &str) {
        self.push(format!("console {line}"));
    }
    fn game_running(&self, running: bool) {
        self.push(format!("en jeu {running}"));
    }
    fn repair_offer(&self, offer: RepairOffer) {
        self.push(serde_json::to_string(&offer).unwrap());
    }
    fn log(&self, message: &str) {
        self.push(format!("journal {message}"));
    }
}

fn actions() -> (TempDir, Arc<Seen>, Arc<PlayActions>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().join("launcher"));
    let http = Arc::new(HttpClient::for_local_tests());
    let auth = AuthSession::new(
        Arc::clone(&http),
        TokenStore::new(paths.auth_cache()),
        AccountStore::new(paths.accounts_file()),
    );
    let mut profile = KaramonProfile::embedded();
    NOWHERE.clone_into(&mut profile.cdn_base_url);
    let stats = PlayStats::new(paths.stats_file());
    let config = Config::load(
        paths.config_file(),
        Arc::new(FileLog::new(paths.launcher_log())),
    );
    let pack_manifest = PackManifest::new(
        format!("{NOWHERE}pack.json"),
        paths.pack_versions_file(),
        profile.minecraft.clone(),
        profile.fabric_version.clone(),
    );
    let minecraft = MinecraftLauncher::new(MinecraftLauncherOptions {
        java: JavaProvisioner::new(
            &paths,
            Arc::clone(&http),
            Arc::new(JavaDetector::new(Vec::new())),
        ),
        paths,
        http: Arc::clone(&http),
        auth: Arc::new(auth),
        profile,
        official_dir: dir.path().join("minecraft"),
        launcher_version: "2.0.11".to_owned(),
    });
    let seen = Arc::new(Seen::default());
    let events: Arc<dyn PlayEvents> = Arc::<Seen>::clone(&seen);
    let actions = PlayActions::new(PlayActionsOptions {
        config: Arc::new(Mutex::new(config)),
        minecraft: Arc::new(minecraft),
        pack_manifest: Arc::new(pack_manifest),
        http,
        keep_alive: Arc::new(GameKeepAlive::new(Box::new(NoWindow), true)),
        stats: Arc::new(Mutex::new(stats)),
        events,
    });
    (dir, seen, Arc::new(actions))
}

#[test]
fn a_sync_refused_during_the_game_is_said_and_resets_the_bar() {
    let (_dir, seen, actions) = actions();
    let config = AppConfig::default();
    let _running = actions.options.minecraft.session(&config).game_started();
    assert!(actions.sync_mods().is_err());
    assert_eq!(
        *locked(&seen.0),
        [
            "progrès 0",
            "statut Erreur de synchronisation: Ferme Minecraft avant de synchroniser le pack.",
            "progrès 0"
        ]
    );
}

#[test]
fn a_game_ending_on_damaged_files_starts_a_repair_and_offers_the_result() {
    let (_dir, seen, actions) = actions();
    let _other_game = actions
        .options
        .minecraft
        .session(&AppConfig::default())
        .game_started();
    actions.game_ended(&GameEnd {
        code: Some(1),
        corruption: vec!["mod abîmé"],
        trigger: None,
    });
    let lines = locked(&seen.0);
    assert_eq!(
        lines[0],
        "journal Minecraft fermé (code 1), corruption: mod abîmé"
    );
    assert_eq!(lines[1], "console Minecraft fermé (code 1).");
    assert_eq!(
        lines.last().unwrap(),
        r#"{"reasons":["mod abîmé"],"result":{"ok":false,"error":"Ferme Minecraft avant de réparer l'installation."}}"#
    );
}
