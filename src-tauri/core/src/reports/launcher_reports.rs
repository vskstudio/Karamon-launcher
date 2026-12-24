use std::collections::BTreeSet;
use std::fmt;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use reqwest::header::{CONTENT_ENCODING, CONTENT_TYPE};
use serde::Serialize;
use serde_json::{Map, Value};

use super::collector::{MAX_REPORT_JSON_BYTES, ReportCollector, SessionFacts};
use super::queue::{FailedDelivery, MAX_FAILED_DELIVERIES, QueueState, ReportQueue, gzip};
use super::report::LauncherReport;
use super::{ReportError, ReportTrigger};
use crate::auth::AuthSession;
use crate::config::Config;
use crate::java::JavaDetector;
use crate::minecraft::MinecraftLauncher;
use crate::modpack::PackManifest;
use crate::shared::files;
use crate::shared::http::{HttpClient, RequestOptions};
use crate::shared::identity::JAVA_MAJOR;
use crate::shared::locked::locked;
use crate::system::gpu_label;

const PACK_VERSION_WAIT: Duration = Duration::from_secs(3);
const POST_LIMIT: Duration = Duration::from_secs(10);

/// A report that waits for the consent of the player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentRequest {
    pub(crate) report_id: String,
    pub(crate) trigger: ReportTrigger,
    pub(crate) summary: Vec<String>,
}

/// What became of a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SendStatus {
    /// The team received it.
    Sent,
    /// It waits for the consent of the player or for the next attempt.
    Queued,
    /// It was not sent: the player refused, or too many were sent already.
    Skipped,
    /// It could not be collected, or it will never be sent.
    Failed,
}

/// The answer to a sending, with the code to give to the team.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendResult {
    pub(crate) status: SendStatus,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) auto_send_not_saved: Option<String>,
}

impl SendResult {
    fn without_report(status: SendStatus) -> Self {
        Self {
            status,
            code: None,
            auto_send_not_saved: None,
        }
    }

    fn of(status: SendStatus, report: &LauncherReport) -> Self {
        Self {
            code: Some(report.short_code()),
            ..Self::without_report(status)
        }
    }
}

/// Where the launcher shows its reports.
pub trait ReportEvents: Send + Sync {
    /// Asks the player whether the report can be sent.
    fn consent_requested(&self, request: ConsentRequest);
    /// Tells the player something.
    fn announce(&self, message: &str);
    /// Writes a line to the launcher log.
    fn log(&self, message: &str);
}

/// What the reports rely on.
pub struct LauncherReportsOptions {
    /// Where reports are sent.
    pub reports_url: String,
    /// Where reports wait.
    pub reports_dir: PathBuf,
    /// The launcher log, joined to each report.
    pub launcher_log: PathBuf,
    /// The version of the launcher.
    pub launcher_version: String,
    /// The version of the pack this launcher was built with.
    pub bundled_pack_version: String,
    /// The published pack.
    pub pack_manifest: Arc<PackManifest>,
    /// The network client.
    pub http: Arc<HttpClient>,
    /// The settings of the player.
    pub config: Arc<Mutex<Config>>,
    /// The Java installations of the machine.
    pub javas: Arc<JavaDetector>,
    /// The accounts, whose secrets are masked.
    pub auth: Arc<AuthSession>,
    /// The launcher of the game.
    pub minecraft: Arc<MinecraftLauncher>,
    /// Where to ask and to tell.
    pub events: Arc<dyn ReportEvents>,
}

impl fmt::Debug for LauncherReportsOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LauncherReportsOptions")
            .finish_non_exhaustive()
    }
}

/// What the player answered to a [`ConsentRequest`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentAnswer {
    /// Delete the report.
    Refuse,
    /// Send this report.
    Send,
    /// Send this report and the next ones without asking.
    SendAlways,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Sent,
    Retry,
    Discard,
}

/// Collects reports, asks for consent, and sends them.
#[derive(Debug)]
pub struct LauncherReports {
    options: LauncherReportsOptions,
    collector: ReportCollector,
    queue: Mutex<ReportQueue>,
    in_flight: Mutex<BTreeSet<String>>,
}

impl LauncherReports {
    /// Builds the reports. Nothing is collected or sent yet.
    pub fn new(options: LauncherReportsOptions) -> Self {
        Self {
            collector: ReportCollector::new(
                options.launcher_log.clone(),
                options.launcher_version.clone(),
            ),
            queue: Mutex::new(ReportQueue::new(options.reports_dir.clone())),
            in_flight: Mutex::default(),
            options,
        }
    }

    /// Sends the reports already approved, then asks again about the others.
    pub fn start(&self) {
        let approved = locked(&self.queue).reports(QueueState::Approved);
        for report in &approved {
            self.logged(self.deliver(report));
        }
        let awaiting = locked(&self.queue).reports(QueueState::AwaitingConsent);
        for report in &awaiting {
            self.ask(report);
        }
    }

    pub(crate) fn report_in_background(
        self: &Arc<Self>,
        trigger: ReportTrigger,
        summary: Vec<String>,
        since_ms: u64,
    ) {
        let reports = Arc::clone(self);
        thread::spawn(move || {
            let sent = reports.detect(trigger, &summary, since_ms, files::now_ms());
            if let (SendStatus::Sent, Some(code)) = (sent.status, sent.code) {
                reports
                    .options
                    .events
                    .announce(&format!("Rapport envoyé à l'équipe Karamon (code {code})."));
            }
        });
    }

    /// Collects a report now and sends it, on demand of the player.
    pub fn send_manual(&self) -> SendResult {
        let summary = ["Envoi manuel depuis le launcher".to_owned()];
        self.collect(ReportTrigger::Manual, &summary, 0)
            .and_then(|report| {
                locked(&self.queue).enqueue(&report, QueueState::Approved, files::now_ms())?;
                self.deliver(&report)
            })
            .unwrap_or_else(|cause| self.failed("Collecte manuelle impossible", &cause))
    }

    /// Applies the answer of the player to the report `id`.
    pub fn answer_consent(&self, id: &str, answer: ConsentAnswer) -> SendResult {
        let answered = self.apply_consent(id, answer);
        let mut result =
            answered.unwrap_or_else(|cause| self.failed("Réponse non enregistrée", &cause));
        if answer == ConsentAnswer::SendAlways && result.code.is_some() {
            let updates = Map::from_iter([("autoSendReports".to_owned(), Value::Bool(true))]);
            if let Err(cause) = locked(&self.options.config).set(&updates) {
                self.options.events.log(&format!(
                    "Envoi automatique des rapports non enregistré: {cause}"
                ));
                result.auto_send_not_saved = Some(cause.to_string());
            }
        }
        result
    }

    fn apply_consent(&self, id: &str, answer: ConsentAnswer) -> Result<SendResult, ReportError> {
        let report = {
            let queue = locked(&self.queue);
            let awaiting = queue.reports(QueueState::AwaitingConsent);
            let Some(report) = awaiting.into_iter().find(|report| report.report_id == id) else {
                return Ok(SendResult::without_report(SendStatus::Failed));
            };
            if answer == ConsentAnswer::Refuse {
                queue.remove(id)?;
                return Ok(SendResult::of(SendStatus::Skipped, &report));
            }
            queue.approve(id)?;
            report
        };
        self.deliver(&report)
    }

    fn detect(
        &self,
        trigger: ReportTrigger,
        summary: &[String],
        since_ms: u64,
        now_ms: u64,
    ) -> SendResult {
        if !locked(&self.queue).may_auto_send(trigger, now_ms) {
            return SendResult::without_report(SendStatus::Skipped);
        }
        self.collect(trigger, summary, since_ms)
            .and_then(|report| {
                locked(&self.queue).mark_auto_sent(trigger, now_ms)?;
                if locked(&self.options.config).get().auto_send_reports {
                    locked(&self.queue).enqueue(&report, QueueState::Approved, now_ms)?;
                    return self.deliver(&report);
                }
                locked(&self.queue).enqueue(&report, QueueState::AwaitingConsent, now_ms)?;
                self.ask(&report);
                Ok(SendResult::of(SendStatus::Queued, &report))
            })
            .unwrap_or_else(|cause| self.failed("Collecte du rapport impossible", &cause))
    }

    fn collect(
        &self,
        trigger: ReportTrigger,
        summary: &[String],
        since_ms: u64,
    ) -> Result<LauncherReport, ReportError> {
        let config = locked(&self.options.config).get();
        let session = self.options.minecraft.session(&config);
        self.collector.collect(SessionFacts {
            trigger,
            summary,
            since_ms: files::clock_ms(since_ms),
            instance: &session.instance,
            ram_mb: config.memory_mb,
            pack_version: self.pack_version(),
            java_version: self
                .options
                .javas
                .version_in_use(&config.java_path, JAVA_MAJOR)
                .unwrap_or_else(|| "inconnu".to_owned()),
            gpu: gpu_label(),
            player_name: self.options.auth.state().active.map(|player| player.name),
        })
    }

    fn pack_version(&self) -> String {
        let manifest = Arc::clone(&self.options.pack_manifest);
        let http = Arc::clone(&self.options.http);
        let (answer, answered) = mpsc::channel();
        thread::spawn(move || drop(answer.send(manifest.latest(&http))));
        answered
            .recv_timeout(PACK_VERSION_WAIT)
            .ok()
            .flatten()
            .map(|pack| pack.version)
            .filter(|version| !version.is_empty())
            .unwrap_or_else(|| self.options.bundled_pack_version.clone())
    }

    fn ask(&self, report: &LauncherReport) {
        self.options.events.consent_requested(ConsentRequest {
            report_id: report.report_id.clone(),
            trigger: report.trigger,
            summary: report.summary.clone(),
        });
    }

    fn deliver(&self, report: &LauncherReport) -> Result<SendResult, ReportError> {
        let id = &report.report_id;
        if !locked(&self.in_flight).insert(id.clone()) {
            return Ok(SendResult::of(SendStatus::Queued, report));
        }
        let settled = self.post(report).and_then(|sent| self.settle(report, sent));
        locked(&self.in_flight).remove(id);
        settled
    }

    fn settle(&self, report: &LauncherReport, sent: Delivery) -> Result<SendResult, ReportError> {
        let id = &report.report_id;
        let code = report.short_code();
        let queue = locked(&self.queue);
        let (status, fate) = match sent {
            Delivery::Sent => {
                queue.remove(id)?;
                (SendStatus::Sent, "envoyé".to_owned())
            }
            Delivery::Discard => {
                queue.remove(id)?;
                (
                    SendStatus::Failed,
                    "refusé définitivement par le panel".to_owned(),
                )
            }
            Delivery::Retry => match queue.record_failed_delivery(id)? {
                FailedDelivery::Counted => (SendStatus::Queued, "en attente d'envoi".to_owned()),
                FailedDelivery::Dropped => (
                    SendStatus::Failed,
                    format!("abandonné après {MAX_FAILED_DELIVERIES} envois ratés"),
                ),
                FailedDelivery::Missing => (
                    SendStatus::Failed,
                    "retiré de la file pendant son envoi".to_owned(),
                ),
            },
        };
        self.options.events.log(&format!("Rapport {code} {fate}."));
        Ok(SendResult::of(status, report))
    }

    fn post(&self, report: &LauncherReport) -> Result<Delivery, ReportError> {
        let json = serde_json::to_vec(report)?;
        if json.len() > MAX_REPORT_JSON_BYTES {
            return Ok(Delivery::Discard);
        }
        let options = RequestOptions::default()
            .header(CONTENT_TYPE, "application/json")
            .header(CONTENT_ENCODING, "gzip")
            .total(POST_LIMIT);
        let answer = self
            .options
            .http
            .post(&self.options.reports_url, gzip(&json)?, &options);
        Ok(match answer {
            Ok(answer) if answer.is_success() => Delivery::Sent,
            Ok(answer) if !matches!(answer.status, 408 | 429 | 500..) => Delivery::Discard,
            Ok(_) | Err(_) => Delivery::Retry,
        })
    }

    fn logged(&self, delivered: Result<SendResult, ReportError>) {
        if let Err(cause) = delivered {
            self.options.events.log(&format!("[Rapports] {cause}"));
        }
    }

    fn failed(&self, action: &str, cause: &ReportError) -> SendResult {
        self.options.events.log(&format!("{action}: {cause}"));
        SendResult::without_report(SendStatus::Failed)
    }
}

#[cfg(test)]
mod tests;
