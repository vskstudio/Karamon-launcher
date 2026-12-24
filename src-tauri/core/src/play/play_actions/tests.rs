use std::time::{Duration, Instant};

use tempfile::TempDir;

use super::super::KeepAliveWindow;
use super::*;
use crate::minecraft::ExitTrigger;
use crate::reports::{ConsentRequest, ReportEvents};
use crate::shared::file_log::FileLog;
use crate::shared::test_launcher::TestLauncher;

const NOWHERE: &str = "http://127.0.0.1:9/";
const SLOWEST_COLLECTION: Duration = Duration::from_secs(60);

struct NoWindow;

impl KeepAliveWindow for NoWindow {
    fn hide(&self) {}
    fn reveal(&self) {}
    fn close(&self) {}
    fn quit(&self) {}
}

#[derive(Default)]
struct Seen {
    lines: Mutex<Vec<String>>,
    asked: Mutex<Vec<ConsentRequest>>,
}

impl Seen {
    fn push(&self, line: String) {
        locked(&self.lines).push(line);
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
    fn game_state(&self, state: &GameState) {
        self.push(format!("état {}", serde_json::to_string(state).unwrap()));
    }
    fn repair_offer(&self, offer: RepairOffer) {
        self.push(serde_json::to_string(&offer).unwrap());
    }
    fn horizon_crashed(&self) {
        self.push("horizon arrêté".to_owned());
    }
    fn log(&self, message: &str) {
        self.push(format!("journal {message}"));
    }
}

impl ReportEvents for Seen {
    fn consent_requested(&self, request: ConsentRequest) {
        locked(&self.asked).push(request);
    }
    fn announce(&self, _: &str) {}
    fn log(&self, _: &str) {}
}

fn actions() -> (TempDir, Arc<Seen>, Arc<PlayActions>) {
    actions_of(TestLauncher::new())
}

fn actions_of(launcher: TestLauncher) -> (TempDir, Arc<Seen>, Arc<PlayActions>) {
    let seen = Arc::new(Seen::default());
    let events: Arc<dyn PlayEvents> = Arc::<Seen>::clone(&seen);
    let report_events: Arc<dyn ReportEvents> = Arc::<Seen>::clone(&seen);
    let actions = PlayActions::new(PlayActionsOptions {
        reports: launcher.reports(NOWHERE.to_owned(), report_events),
        config: launcher.config,
        minecraft: launcher.minecraft,
        pack_manifest: launcher.pack_manifest,
        http: launcher.http,
        keep_alive: Arc::new(GameKeepAlive::new(Box::new(NoWindow), true)),
        stats: Arc::new(Mutex::new(PlayStats::new(
            launcher.paths.stats_file(),
            Arc::new(FileLog::new(launcher.paths.launcher_log())),
        ))),
        events,
    });
    (launcher.dir, seen, Arc::new(actions))
}

fn asked_report(seen: &Seen) -> ConsentRequest {
    let asked_at = Instant::now();
    while asked_at.elapsed() < SLOWEST_COLLECTION {
        if let Some(request) = locked(&seen.asked).pop() {
            return request;
        }
        thread::sleep(Duration::from_millis(50));
    }
    panic!("aucun rapport proposé");
}

#[test]
fn a_sync_refused_during_the_game_is_said_and_resets_the_bar() {
    let (_dir, seen, actions) = actions();
    let config = AppConfig::default();
    let _running = actions.options.minecraft.session(&config).game_started();
    assert!(actions.sync_mods().is_err());
    assert_eq!(
        *locked(&seen.lines),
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
    actions.game_ended(
        &GameEnd {
            code: Some(1),
            corruption: vec!["mod abîmé"],
            trigger: None,
            client: GameClient::Java,
        },
        0,
    );
    let lines = locked(&seen.lines);
    assert_eq!(
        lines[0],
        "journal Minecraft fermé (code 1), corruption: mod abîmé"
    );
    assert_eq!(
        lines[1],
        r#"état {"running":true,"opening":false,"closedBecause":null}"#
    );
    assert_eq!(lines[2], "console Minecraft fermé (code 1).");
    assert_eq!(
        lines.last().unwrap(),
        r#"{"reasons":["mod abîmé"],"result":{"ok":false,"error":"Ferme Minecraft avant de réparer l'installation."}}"#
    );
}

#[test]
fn a_crash_proposes_a_report_with_its_exit_code() {
    let (_dir, seen, actions) = actions();
    actions.game_ended(
        &GameEnd {
            code: None,
            corruption: Vec::new(),
            trigger: Some(ExitTrigger::Crash),
            client: GameClient::Java,
        },
        files::now_ms(),
    );
    let asked = asked_report(&seen);
    assert_eq!(asked.trigger, ReportTrigger::Crash);
    assert_eq!(asked.summary, ["Sortie : code inconnu"]);
}

#[test]
fn the_window_of_the_game_ends_the_opening_only_once() {
    let (_dir, seen, actions) = actions();
    actions.change_state(GameState::opening(GameClient::Java));
    for line in [
        "Chargement",
        "Backend library: LWJGL version 3.3.3",
        "Backend library: LWJGL",
    ] {
        actions.game_said(line);
    }
    actions.change_state(GameState::opening(GameClient::Horizon));
    let states: Vec<_> = locked(&seen.lines)
        .iter()
        .filter(|line| line.starts_with("état"))
        .cloned()
        .collect();
    assert_eq!(
        states,
        [
            r#"état {"running":true,"opening":true,"closedBecause":null}"#,
            r#"état {"running":true,"opening":false,"closedBecause":null}"#,
            r#"état {"running":true,"opening":false,"closedBecause":null}"#,
        ]
    );
}

#[test]
fn a_window_closed_by_windows_tells_the_player_what_to_do() {
    let (_dir, seen, actions) = actions();
    actions.game_ended(
        &GameEnd {
            code: Some(-805_306_369),
            corruption: Vec::new(),
            trigger: Some(ExitTrigger::Crash),
            client: GameClient::Java,
        },
        files::now_ms(),
    );
    assert_eq!(
        asked_report(&seen).summary,
        ["Sortie : code 3489660927, fenêtre figée, fermée par Windows"]
    );
    let told = locked(&actions.state).closed_because.clone().unwrap();
    assert!(told.contains("Graphismes Léger"));
}

#[test]
fn a_second_click_is_answered_without_an_error() {
    let cause = GameError::AccountInGame("Rayan".to_owned());
    assert!(cause.is_already_in_game());
    assert!(!GameError::NoMainClass.is_already_in_game());
    let answers = [
        PlayOutcome::launched(),
        PlayOutcome::refused("Déjà lancé".to_owned()),
    ];
    assert_eq!(
        serde_json::to_string(&answers).unwrap(),
        r#"[{"launched":true},{"launched":false,"message":"Déjà lancé"}]"#
    );
}

#[test]
fn a_failed_sync_proposes_a_report() {
    let (_dir, seen, actions) = actions();
    assert!(actions.sync_mods().is_err());
    let asked = asked_report(&seen);
    assert_eq!(asked.trigger, ReportTrigger::SyncFailed);
    assert_eq!(asked.summary[0], "Synchronisation du pack");
    assert!(asked.summary[1].contains("Impossible de joindre le serveur du pack"));
}

#[test]
fn a_horizon_crash_offers_the_java_client_and_never_repairs_the_java_install() {
    let (_dir, seen, actions) = actions();
    actions.game_ended(
        &GameEnd {
            code: Some(101),
            corruption: Vec::new(),
            trigger: Some(ExitTrigger::Crash),
            client: GameClient::Horizon,
        },
        files::now_ms(),
    );
    assert_eq!(asked_report(&seen).summary, ["Sortie : code 101"]);
    assert_eq!(locked(&seen.lines).last().unwrap(), "horizon arrêté");
}

#[test]
fn an_unavailable_horizon_falls_back_to_java() {
    let (_dir, seen, actions) = actions();
    let config = AppConfig {
        client: GameClient::Horizon,
        ..AppConfig::default()
    };
    assert_eq!(actions.playable_horizon(&config, config.client), None);
    assert_eq!(
        *locked(&seen.lines),
        ["console Horizon n'est pas disponible pour le moment : lancement du client Java."]
    );
    assert!(!actions.horizon_state().unwrap().available);
}

#[test]
fn an_offline_account_keeps_the_java_client() {
    let launcher = TestLauncher::new();
    launcher.use_offline_account();
    let (_dir, seen, actions) = actions_of(launcher);
    let config = AppConfig {
        client: GameClient::Horizon,
        dev_mode: true,
        ..AppConfig::default()
    };
    assert_eq!(actions.playable_horizon(&config, config.client), None);
    assert_eq!(
        *locked(&seen.lines),
        [
            "console Horizon demande un compte Microsoft qui possède Minecraft Java : lancement du client Java."
        ]
    );
}

#[test]
fn the_java_client_never_asks_about_horizon() {
    let (_dir, seen, actions) = actions();
    let config = AppConfig {
        dev_mode: true,
        ..AppConfig::default()
    };
    assert_eq!(config.client, GameClient::Java);
    assert_eq!(actions.playable_horizon(&config, config.client), None);
    assert!(locked(&seen.lines).is_empty());
}
