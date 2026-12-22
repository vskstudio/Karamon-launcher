use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use serde::{Deserialize, Serialize};

use super::ReportError;
use super::report::{LauncherReport, ReportTrigger};
use crate::shared::files;

const MAX_PENDING_REPORTS: usize = 3;
const AUTO_COOLDOWN_MS: u64 = 10 * 60 * 1000;
pub(super) const MAX_FAILED_DELIVERIES: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(super) enum QueueState {
    AwaitingConsent,
    Approved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FailedDelivery {
    Counted,
    Dropped,
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct QueuedReport {
    state: QueueState,
    created_at: u64,
    report: LauncherReport,
    #[serde(default)]
    failed_deliveries: u32,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct QueueMemory {
    last_auto: BTreeMap<String, u64>,
}

#[derive(Debug)]
pub(super) struct ReportQueue {
    dir: PathBuf,
}

impl ReportQueue {
    pub(super) fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    pub(super) fn enqueue(
        &self,
        report: &LauncherReport,
        state: QueueState,
        created_at: u64,
    ) -> Result<(), ReportError> {
        self.write(&QueuedReport {
            state,
            created_at,
            report: report.clone(),
            failed_deliveries: 0,
        })?;
        let queued = self.queued();
        let surplus = queued.len().saturating_sub(MAX_PENDING_REPORTS);
        for oldest in queued.iter().take(surplus) {
            files::remove_file(&self.file_of(oldest))?;
        }
        Ok(())
    }

    pub(super) fn reports(&self, state: QueueState) -> Vec<LauncherReport> {
        self.queued()
            .into_iter()
            .filter(|item| item.state == state)
            .map(|item| item.report)
            .collect()
    }

    pub(super) fn approve(&self, id: &str) -> Result<(), ReportError> {
        self.find(id).map_or(Ok(()), |item| {
            self.write(&QueuedReport {
                state: QueueState::Approved,
                failed_deliveries: 0,
                ..item
            })
        })
    }

    pub(super) fn record_failed_delivery(&self, id: &str) -> Result<FailedDelivery, ReportError> {
        let Some(mut item) = self.find(id) else {
            return Ok(FailedDelivery::Missing);
        };
        item.failed_deliveries = item.failed_deliveries.saturating_add(1);
        if item.failed_deliveries >= MAX_FAILED_DELIVERIES {
            files::remove_file(&self.file_of(&item))?;
            return Ok(FailedDelivery::Dropped);
        }
        self.write(&item)?;
        Ok(FailedDelivery::Counted)
    }

    pub(super) fn remove(&self, id: &str) -> Result<(), ReportError> {
        self.find(id)
            .map_or(Ok(()), |item| Ok(files::remove_file(&self.file_of(&item))?))
    }

    pub(super) fn may_auto_send(&self, trigger: ReportTrigger, now_ms: u64) -> bool {
        self.memory()
            .last_auto
            .get(trigger.name())
            .is_none_or(|last| now_ms.saturating_sub(*last) >= AUTO_COOLDOWN_MS)
    }

    pub(super) fn mark_auto_sent(
        &self,
        trigger: ReportTrigger,
        now_ms: u64,
    ) -> Result<(), ReportError> {
        let mut memory = self.memory();
        memory.last_auto.insert(trigger.name().to_owned(), now_ms);
        Ok(files::write_atomic(
            &self.memory_file(),
            &serde_json::to_vec(&memory)?,
        )?)
    }

    fn find(&self, id: &str) -> Option<QueuedReport> {
        self.queued()
            .into_iter()
            .find(|item| item.report.report_id == id)
    }

    fn queued(&self) -> Vec<QueuedReport> {
        let mut queued: Vec<QueuedReport> = files::names_in(&self.dir)
            .iter()
            .filter(|name| name.ends_with(".json.gz"))
            .filter_map(|name| read_queued(&self.dir.join(name)).ok())
            .collect();
        queued.sort_by_key(|item| item.created_at);
        queued
    }

    fn write(&self, item: &QueuedReport) -> Result<(), ReportError> {
        Ok(files::write_atomic(
            &self.file_of(item),
            &gzip(&serde_json::to_vec(item)?)?,
        )?)
    }

    fn file_of(&self, item: &QueuedReport) -> PathBuf {
        let id = item.report.report_id.replace(
            |symbol: char| !symbol.is_ascii_alphanumeric() && symbol != '-',
            "_",
        );
        self.dir.join(format!("{}-{id}.json.gz", item.created_at))
    }

    fn memory_file(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    fn memory(&self) -> QueueMemory {
        files::read(&self.memory_file())
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }
}

pub(super) fn gzip(bytes: &[u8]) -> Result<Vec<u8>, ReportError> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    Ok(encoder.finish()?)
}

fn read_queued(file: &Path) -> Result<QueuedReport, ReportError> {
    let mut json = Vec::new();
    GzDecoder::new(files::read(file)?.as_slice()).read_to_end(&mut json)?;
    Ok(serde_json::from_slice(&json)?)
}

#[cfg(test)]
pub(super) mod tests {
    use std::fs;

    use super::*;

    pub(in crate::reports) fn report(id: &str) -> LauncherReport {
        serde_json::from_value(serde_json::json!({
            "reportId": id, "launcherVersion": "2.1", "packVersion": "0.9", "os": "linux",
            "arch": "x64", "javaVersion": "21", "ramMb": 8192, "trigger": "crash",
            "summary": ["x"], "files": []
        }))
        .unwrap()
    }

    fn ids(queue: &ReportQueue, state: QueueState) -> Vec<String> {
        let reports = queue.reports(state);
        reports.into_iter().map(|report| report.report_id).collect()
    }

    #[test]
    fn only_the_three_newest_reports_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        let queue = ReportQueue::new(dir.path().join("reports"));
        for (id, created_at) in [("a", 1), ("b", 2), ("c", 3), ("d", 4)] {
            queue
                .enqueue(&report(id), QueueState::AwaitingConsent, created_at)
                .unwrap();
        }
        fs::write(dir.path().join("reports/9-abime.json.gz"), "abîmé").unwrap();
        assert_eq!(ids(&queue, QueueState::AwaitingConsent), ["b", "c", "d"]);
        queue.approve("c").unwrap();
        assert_eq!(ids(&queue, QueueState::AwaitingConsent), ["b", "d"]);
        assert_eq!(ids(&queue, QueueState::Approved), ["c"]);
        assert!(dir.path().join("reports/3-c.json.gz").is_file());
    }

    #[test]
    fn a_report_of_the_electron_launcher_is_read() {
        let dir = tempfile::tempdir().unwrap();
        let stored = serde_json::json!({
            "state": "awaiting-consent", "createdAt": 5, "report": report("ancien")
        });
        let packed = gzip(&serde_json::to_vec(&stored).unwrap()).unwrap();
        fs::write(dir.path().join("5-ancien.json.gz"), packed).unwrap();
        let queue = ReportQueue::new(dir.path().to_owned());
        assert_eq!(ids(&queue, QueueState::AwaitingConsent), ["ancien"]);
    }

    #[test]
    fn the_fifth_failed_delivery_drops_the_report() {
        let dir = tempfile::tempdir().unwrap();
        let queue = ReportQueue::new(dir.path().to_owned());
        queue
            .enqueue(&report("a"), QueueState::Approved, 1)
            .unwrap();
        for _ in 1..MAX_FAILED_DELIVERIES {
            assert_eq!(
                queue.record_failed_delivery("a").unwrap(),
                FailedDelivery::Counted
            );
        }
        assert_eq!(
            queue.record_failed_delivery("a").unwrap(),
            FailedDelivery::Dropped
        );
        assert_eq!(
            queue.record_failed_delivery("a").unwrap(),
            FailedDelivery::Missing
        );
    }

    #[test]
    fn a_trigger_waits_ten_minutes_before_the_next_automatic_report() {
        let dir = tempfile::tempdir().unwrap();
        let queue = ReportQueue::new(dir.path().to_owned());
        assert!(queue.may_auto_send(ReportTrigger::Crash, 1000));
        queue.mark_auto_sent(ReportTrigger::Crash, 1000).unwrap();
        assert!(!queue.may_auto_send(ReportTrigger::Crash, 1000 + AUTO_COOLDOWN_MS - 1));
        assert!(queue.may_auto_send(ReportTrigger::Crash, 1000 + AUTO_COOLDOWN_MS));
        assert!(queue.may_auto_send(ReportTrigger::SyncFailed, 1000));
    }
}
