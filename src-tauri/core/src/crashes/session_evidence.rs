use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::crash_reports::{is_crash_report_name, summarize_crash};
use crate::integrity::game_exit::OUT_OF_MEMORY_SUMMARY;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::pattern::Pattern;

const FILE_CLOCK_SLACK_MS: f64 = 5000.0;
const TRUNCATED_MARKER: &str = "[début tronqué]\n";

const HS_ERR_HEAD_BYTES: u64 = 8 * 1024;
const JAVA_OUT_OF_MEMORY: &str = "insufficient memory for the Java Runtime Environment";

static HS_ERR_LOG: Pattern = Pattern::new(r"^hs_err_pid[0-9]+\.log$");
static PROBLEMATIC_FRAME: Pattern =
    Pattern::new(r"(?m)# Problematic frame:\r?\n#[ \t]*(\S.*?)\s*$");

#[derive(Debug, Clone)]
pub(crate) struct SessionEvidence<'run> {
    instance: &'run GameInstance,
    written_since: f64,
}

impl<'run> SessionEvidence<'run> {
    pub(crate) fn new(instance: &'run GameInstance, started_at_ms: f64) -> Self {
        Self {
            instance,
            written_since: started_at_ms - FILE_CLOCK_SLACK_MS,
        }
    }

    pub(crate) fn crash_reports(&self) -> Vec<PathBuf> {
        self.written_in(&self.instance.crash_reports_dir(), is_crash_report_name)
    }

    pub(crate) fn newest_crash_report(&self) -> Option<PathBuf> {
        self.crash_reports().into_iter().next()
    }

    pub(crate) fn hs_err_logs(&self) -> Vec<PathBuf> {
        self.written_in(self.instance.dir(), |name| HS_ERR_LOG.is_match(name))
    }

    pub(crate) fn crash_summary(&self) -> Vec<String> {
        let game = self
            .newest_crash_report_text()
            .map(|text| summarize_crash(&text));
        game.into_iter()
            .chain(self.native_crash_summary())
            .collect()
    }

    fn native_crash_summary(&self) -> Option<String> {
        let head = head_of(self.hs_err_logs().first()?).ok()?;
        if head.contains(JAVA_OUT_OF_MEMORY) {
            return Some(OUT_OF_MEMORY_SUMMARY.to_owned());
        }
        let frame = PROBLEMATIC_FRAME.captures(&head)?;
        Some(format!("Crash natif dans {}", frame.get(1)?.as_str()))
    }

    pub(crate) fn latest_log(&self) -> Option<PathBuf> {
        let log = files::listed(&self.instance.latest_log()).ok()?;
        (log.mtime >= self.written_since).then_some(log.path)
    }

    pub(crate) fn newest_crash_report_text(&self) -> Option<String> {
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

fn head_of(file: &Path) -> io::Result<String> {
    let mut bytes = Vec::new();
    File::open(file)?
        .take(HS_ERR_HEAD_BYTES)
        .read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn read_file_tail(file: &Path, limit: u64) -> String {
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

pub(crate) fn trim_to_tail(text: &str, limit: u64) -> String {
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

    #[test]
    fn a_native_crash_is_named_by_its_frame_or_by_the_missing_memory() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        let evidence = SessionEvidence::new(&instance, 0.0);
        assert_eq!(evidence.crash_summary(), Vec::<String>::new());
        let log = dir.path().join("hs_err_pid12.log");
        fs::write(
            &log,
            "#\r\n# Problematic frame:\r\n# C  [ig9icd64.dll+0x1a2b]\r\n#\r\n",
        )
        .unwrap();
        assert_eq!(
            evidence.crash_summary(),
            ["Crash natif dans C  [ig9icd64.dll+0x1a2b]"]
        );
        fs::write(
            &log,
            format!("# There is {JAVA_OUT_OF_MEMORY} to continue.\n"),
        )
        .unwrap();
        assert_eq!(evidence.crash_summary(), [OUT_OF_MEMORY_SUMMARY]);
    }
}
