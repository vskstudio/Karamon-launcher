use std::sync::OnceLock;
use std::sync::atomic::{AtomicU16, AtomicUsize, Ordering};

use super::*;
use crate::shared::http::test_server::{Reply, serve};
use crate::shared::test_launcher::TestLauncher;

#[derive(Default)]
struct Heard {
    asked: Mutex<Vec<ConsentRequest>>,
    logged: Mutex<Vec<String>>,
}

impl ReportEvents for Heard {
    fn consent_requested(&self, request: ConsentRequest) {
        locked(&self.asked).push(request);
    }
    fn announce(&self, _: &str) {}
    fn log(&self, message: &str) {
        locked(&self.logged).push(message.to_owned());
    }
}

struct Setup {
    launcher: TestLauncher,
    reports: Arc<LauncherReports>,
    heard: Arc<Heard>,
    panel_status: Arc<AtomicU16>,
    posts: Arc<AtomicUsize>,
}

impl Setup {
    fn new() -> Self {
        Self::with_panel(|| {})
    }

    fn with_panel(during_send: impl Fn() + Send + Sync + 'static) -> Self {
        let launcher = TestLauncher::new();
        let heard = Arc::new(Heard::default());
        let panel_status = Arc::new(AtomicU16::new(200));
        let posts = Arc::new(AtomicUsize::new(0));
        let answered = Arc::clone(&panel_status);
        let counted = Arc::clone(&posts);
        let panel = serve(move |_| {
            counted.fetch_add(1, Ordering::SeqCst);
            during_send();
            Reply::status(answered.load(Ordering::SeqCst))
        });
        let events: Arc<dyn ReportEvents> = Arc::<Heard>::clone(&heard);
        Self {
            reports: launcher.reports(panel, events),
            launcher,
            heard,
            panel_status,
            posts,
        }
    }

    fn panel_answers(&self, status: u16) {
        self.panel_status.store(status, Ordering::SeqCst);
    }

    fn detect(&self, trigger: ReportTrigger, now_ms: u64) -> SendResult {
        self.reports
            .detect(trigger, &["Erreur GPU".to_owned()], 0, now_ms)
    }

    fn asked(&self) -> Vec<ConsentRequest> {
        locked(&self.heard.asked).clone()
    }

    fn waiting(&self, state: QueueState) -> usize {
        locked(&self.reports.queue).reports(state).len()
    }

    fn sends_automatically(&self) -> bool {
        locked(&self.launcher.config).get().auto_send_reports
    }

    fn logged(&self, words: &str) -> bool {
        locked(&self.heard.logged)
            .iter()
            .any(|line| line.contains(words))
    }
}

#[test]
fn a_detected_crash_waits_for_the_player_to_agree() {
    let setup = Setup::new();
    let queued = setup.detect(ReportTrigger::Crash, files::now_ms());
    assert_eq!(queued.status, SendStatus::Queued);
    let [asked] = setup.asked().try_into().unwrap();
    assert_eq!(asked.summary, ["Erreur GPU"]);
    assert!(asked.report_id.starts_with(&queued.code.unwrap()));
    assert_eq!(setup.waiting(QueueState::AwaitingConsent), 1);

    let declined = setup
        .reports
        .answer_consent(&asked.report_id, ConsentAnswer::Refuse);
    assert_eq!(declined.status, SendStatus::Skipped);
    assert_eq!(setup.waiting(QueueState::AwaitingConsent), 0);
    assert_eq!(setup.posts.load(Ordering::SeqCst), 0);
}

#[test]
fn always_sending_is_remembered_and_keeps_the_report_while_offline() {
    let setup = Setup::new();
    setup.panel_answers(503);
    setup.detect(ReportTrigger::CrashEarly, files::now_ms());
    let id = &setup.asked()[0].report_id;
    let answered = setup.reports.answer_consent(id, ConsentAnswer::SendAlways);
    assert_eq!(answered.status, SendStatus::Queued);
    assert!(setup.sends_automatically());
    assert_eq!(setup.waiting(QueueState::Approved), 1);

    let second = setup.detect(ReportTrigger::SyncFailed, files::now_ms());
    assert_eq!(second.status, SendStatus::Queued);
    assert_eq!(setup.asked().len(), 1);
}

#[test]
fn a_setting_that_cannot_be_saved_does_not_hold_the_report() {
    let setup = Setup::new();
    setup.detect(ReportTrigger::Crash, files::now_ms());
    let config_file = setup.launcher.paths.config_file();
    files::remove_file(&config_file).unwrap();
    files::create_dirs(&config_file).unwrap();
    let id = &setup.asked()[0].report_id;
    let answered = setup.reports.answer_consent(id, ConsentAnswer::SendAlways);
    assert_eq!(answered.status, SendStatus::Sent);
    assert!(answered.auto_send_not_saved.is_some());
    assert!(!setup.sends_automatically());
    assert_eq!(setup.posts.load(Ordering::SeqCst), 1);
}

#[test]
fn repeated_crashes_are_reported_once_but_the_button_always_works() {
    let setup = Setup::new();
    let now_ms = files::now_ms();
    setup.detect(ReportTrigger::Crash, now_ms);
    let repeated = setup.detect(ReportTrigger::Crash, now_ms.saturating_add(1_000));
    assert_eq!(repeated.status, SendStatus::Skipped);
    assert_eq!(setup.reports.send_manual().status, SendStatus::Sent);
    assert_eq!(setup.reports.send_manual().status, SendStatus::Sent);
}

#[test]
fn a_report_already_leaving_is_not_sent_again() {
    let reports: Arc<OnceLock<Arc<LauncherReports>>> = Arc::default();
    let sending = Arc::clone(&reports);
    let setup = Setup::with_panel(move || sending.get().unwrap().start());
    reports.set(Arc::clone(&setup.reports)).unwrap();
    assert_eq!(setup.reports.send_manual().status, SendStatus::Sent);
    assert_eq!(setup.posts.load(Ordering::SeqCst), 1);
}

#[test]
fn a_report_is_abandoned_after_five_failed_deliveries() {
    let setup = Setup::new();
    setup.panel_answers(500);
    setup.reports.send_manual();
    for _ in 2..MAX_FAILED_DELIVERIES {
        setup.reports.start();
    }
    assert_eq!(setup.waiting(QueueState::Approved), 1);
    setup.reports.start();
    assert_eq!(setup.waiting(QueueState::Approved), 0);
    assert!(setup.logged("abandonné"));
}

#[test]
fn a_report_removed_while_leaving_is_not_called_abandoned() {
    let reports: Arc<OnceLock<Arc<LauncherReports>>> = Arc::default();
    let sending = Arc::clone(&reports);
    let setup = Setup::with_panel(move || {
        let queue = locked(&sending.get().unwrap().queue);
        for report in queue.reports(QueueState::Approved) {
            queue.remove(&report.report_id).unwrap();
        }
    });
    reports.set(Arc::clone(&setup.reports)).unwrap();
    setup.panel_answers(500);
    assert_eq!(setup.reports.send_manual().status, SendStatus::Failed);
    assert!(setup.logged("retiré de la file") && !setup.logged("abandonné"));
}

#[test]
fn a_refused_report_is_not_kept() {
    let setup = Setup::new();
    setup.panel_answers(400);
    assert_eq!(setup.reports.send_manual().status, SendStatus::Failed);
    assert_eq!(setup.waiting(QueueState::Approved), 0);
}

#[test]
fn starting_retries_approved_reports_and_asks_again_for_the_others() {
    let setup = Setup::new();
    setup.panel_answers(500);
    setup.reports.send_manual();
    setup.detect(ReportTrigger::LaunchFailed, files::now_ms());
    setup.panel_answers(200);
    locked(&setup.heard.asked).clear();
    setup.reports.start();
    assert_eq!(setup.waiting(QueueState::Approved), 0);
    let [asked] = setup.asked().try_into().unwrap();
    assert_eq!(asked.trigger, ReportTrigger::LaunchFailed);
}
