use std::time::Duration;

use tempfile::TempDir;

use super::super::KeepAliveWindow;
use super::*;
use crate::minecraft::ExitTrigger;
use crate::reports::{ConsentRequest, ReportEvents};
use crate::shared::test_launcher::TestLauncher;

const NOWHERE: &str = "http://127.0.0.1:9/";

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

impl ReportEvents for Seen {
    fn consent_requested(&self, request: ConsentRequest) {
        locked(&self.asked).push(request);
    }
    fn announce(&self, _: &str) {}
    fn log(&self, _: &str) {}
}

fn actions() -> (TempDir, Arc<Seen>, Arc<PlayActions>) {
    let launcher = TestLauncher::new();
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
        stats: Arc::new(Mutex::new(PlayStats::new(launcher.paths.stats_file()))),
        events,
    });
    (launcher.dir, seen, Arc::new(actions))
}

fn asked_report(seen: &Seen) -> ConsentRequest {
    for _ in 0..200 {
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
        },
        0,
    );
    let lines = locked(&seen.lines);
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

#[test]
fn a_crash_proposes_a_report_with_its_exit_code() {
    let (_dir, seen, actions) = actions();
    actions.game_ended(
        &GameEnd {
            code: None,
            corruption: Vec::new(),
            trigger: Some(ExitTrigger::Crash),
        },
        files::now_ms(),
    );
    let asked = asked_report(&seen);
    assert_eq!(asked.trigger, ReportTrigger::Crash);
    assert_eq!(asked.summary, ["Code de sortie inconnu"]);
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
