use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::crash_reports::{is_crash_report_name, summarize_crash};
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::pattern::Pattern;

const FILE_CLOCK_SLACK_MS: f64 = 5000.0;
const TRUNCATED_MARKER: &str = "[début tronqué]\n";

static HS_ERR_LOG: Pattern = Pattern::new(r"^hs_err_pid[0-9]+\.log$");

#[derive(Debug, Clone)]
pub struct SessionEvidence<'run> {
    instance: &'run GameInstance,
    written_since: f64,
}

impl<'run> SessionEvidence<'run> {
    pub fn new(instance: &'run GameInstance, started_at_ms: f64) -> Self {
        Self {
            instance,
            written_since: started_at_ms - FILE_CLOCK_SLACK_MS,
        }
    }

    pub fn crash_reports(&self) -> Vec<PathBuf> {
        self.written_in(&self.instance.crash_reports_dir(), is_crash_report_name)
    }

    pub fn newest_crash_report(&self) -> Option<PathBuf> {
        self.crash_reports().into_iter().next()
    }

    pub fn hs_err_logs(&self) -> Vec<PathBuf> {
        self.written_in(self.instance.dir(), |name| HS_ERR_LOG.is_match(name))
    }

    pub fn crash_summary(&self) -> Option<String> {
        Some(summarize_crash(&self.newest_crash_report_text()?))
    }

    pub fn latest_log(&self) -> Option<PathBuf> {
        let log = files::listed(&self.instance.latest_log()).ok()?;
        (log.mtime >= self.written_since).then_some(log.path)
    }

    pub fn newest_crash_report_text(&self) -> Option<String> {
        files::read_text(&self.newest_crash_report()?).ok()
    }

    fn written_in(&self, dir: &Path, accepts: impl Fn(&str) -> bool) -> Vec<PathBuf> {
        files::newest_first(dir, accepts)
            .into_iter()
            .filter(|file| file.mtime >= self.written_since)
            .map(|file| file.path)
            .collect()
    }
}

pub fn read_file_tail(file: &Path, limit: u64) -> String {
    tail_of(file, limit).unwrap_or_default()
}

fn tail_of(file: &Path, limit: u64) -> io::Result<String> {
    let mut opened = File::open(file)?;
    let size = opened.metadata()?.len();
    let mut bytes = Vec::new();
    if size <= limit {
        opened.read_to_end(&mut bytes)?;
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }
    let marker = u64::try_from(TRUNCATED_MARKER.len()).unwrap_or(0);
    opened.seek(SeekFrom::Start(
        size.saturating_sub(limit.saturating_sub(marker)),
    ))?;
    opened.read_to_end(&mut bytes)?;
    Ok(marked_whole_lines(&bytes))
}

pub fn trim_to_tail(text: &str, limit: u64) -> String {
    let limit = usize::try_from(limit).unwrap_or(usize::MAX);
    if text.len() <= limit {
        return text.to_owned();
    }
    let body = text
        .strip_prefix(TRUNCATED_MARKER)
        .unwrap_or(text)
        .as_bytes();
    let window = limit.saturating_sub(TRUNCATED_MARKER.len());
    marked_whole_lines(
        body.get(body.len().saturating_sub(window)..)
            .unwrap_or_default(),
    )
}

fn marked_whole_lines(cut: &[u8]) -> String {
    let complete_lines = cut
        .iter()
        .position(|byte| *byte == b'\n')
        .and_then(|end| cut.get(end.saturating_add(1)..))
        .unwrap_or_default();
    format!(
        "{TRUNCATED_MARKER}{}",
        String::from_utf8_lossy(complete_lines)
    )
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_long_log_keeps_only_its_last_whole_lines() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("latest.log");
        fs::write(&log, "première ligne\ndeuxième ligne\ntroisième\n").unwrap();
        assert_eq!(
            read_file_tail(&log, 1000),
            "première ligne\ndeuxième ligne\ntroisième\n"
        );
        assert_eq!(read_file_tail(&log, 35), "[début tronqué]\ntroisième\n");
        assert_eq!(read_file_tail(&dir.path().join("absent"), 35), "");
    }

    #[test]
    fn only_the_files_of_the_session_count() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(instance.crash_reports_dir()).unwrap();
        fs::write(instance.crash_reports_dir().join("crash.txt"), "Boum").unwrap();
        let now = f64::from(u32::try_from(files::now_ms() / 1000).unwrap()) * 1000.0;
        assert_eq!(
            SessionEvidence::new(&instance, now)
                .newest_crash_report_text()
                .as_deref(),
            Some("Boum")
        );
        assert_eq!(
            SessionEvidence::new(&instance, now + 60_000.0).newest_crash_report(),
            None
        );
        assert_eq!(SessionEvidence::new(&instance, now).latest_log(), None);
    }
}
