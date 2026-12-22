use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use super::crash_reports::is_crash_report_name;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;

const FILE_CLOCK_SLACK_MS: f64 = 5000.0;
const TRUNCATED_MARKER: &str = "[début tronqué]\n";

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

    pub fn newest_crash_report(&self) -> Option<PathBuf> {
        let dir = self.instance.crash_reports_dir();
        files::names_in(&dir)
            .into_iter()
            .filter(|name| is_crash_report_name(name))
            .filter_map(|name| {
                let file = dir.join(name);
                self.modified_during_session(&file)
                    .map(|modified| (modified, file))
            })
            .max_by(|(left, _), (right, _)| left.total_cmp(right))
            .map(|(_, file)| file)
    }

    pub fn latest_log(&self) -> Option<PathBuf> {
        let log = self.instance.latest_log();
        self.modified_during_session(&log).map(|_| log)
    }

    pub fn newest_crash_report_text(&self) -> Option<String> {
        files::read_text(&self.newest_crash_report()?).ok()
    }

    fn modified_during_session(&self, file: &Path) -> Option<f64> {
        let meta = fs::metadata(file).ok().filter(fs::Metadata::is_file)?;
        Some(files::modified_ms(&meta)).filter(|modified| *modified >= self.written_since)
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
    let complete_lines = bytes
        .iter()
        .position(|byte| *byte == b'\n')
        .and_then(|end| bytes.get(end.saturating_add(1)..))
        .unwrap_or_default();
    Ok(format!(
        "{TRUNCATED_MARKER}{}",
        String::from_utf8_lossy(complete_lines)
    ))
}

#[cfg(test)]
mod tests {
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
