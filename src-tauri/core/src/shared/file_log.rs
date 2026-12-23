use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use chrono::{SecondsFormat, Utc};

use super::files;
use super::locked::locked;
use super::pattern::Pattern;

const MAX_BYTES_BEFORE_ROTATION: u64 = 1024 * 1024;

static SECRET: Pattern = Pattern::new(
    r#"(access_token|refresh_token|accessToken|refreshToken|Bearer)(["'=:\s]+)[A-Za-z0-9._~+/=-]{12,}"#,
);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Info,
    Warn,
    Error,
}

impl Level {
    fn label(self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

/// A dated text log that rotates before it grows too large.
#[derive(Debug)]
pub struct FileLog {
    file: PathBuf,
    max_bytes: u64,
    writing: Mutex<()>,
}

impl FileLog {
    /// Writes to `file`, created with its folder at the first line.
    pub fn new(file: impl Into<PathBuf>) -> Self {
        Self::rotating_at(file, MAX_BYTES_BEFORE_ROTATION)
    }

    fn rotating_at(file: impl Into<PathBuf>, max_bytes: u64) -> Self {
        Self {
            file: file.into(),
            max_bytes,
            writing: Mutex::new(()),
        }
    }

    /// Notes something that went as planned.
    pub fn info(&self, message: &str) {
        self.write(Level::Info, message);
    }

    /// Notes something that failed without stopping the action.
    pub fn warn(&self, message: &str) {
        self.write(Level::Warn, message);
    }

    /// Notes something that made an action fail.
    pub fn error(&self, message: &str) {
        self.write(Level::Error, message);
    }

    fn write(&self, level: Level, message: &str) {
        let stamp = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let line = format!("{stamp} [{}] {}\n", level.label(), one_line(message));
        let _writing = locked(&self.writing);
        if self.append(&line).is_err() {
            drop(io::stderr().write_all(line.as_bytes()));
        }
    }

    fn append(&self, line: &str) -> Result<(), io::Error> {
        if let Some(parent) = self.file.parent() {
            fs::create_dir_all(parent)?;
        }
        let size = files::size(&self.file).unwrap_or(0);
        let added = u64::try_from(line.len()).unwrap_or(u64::MAX);
        if size > 0 && size.saturating_add(added) > self.max_bytes {
            fs::rename(&self.file, self.old_file())?;
        }
        OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.file)?
            .write_all(line.as_bytes())
    }

    fn old_file(&self) -> PathBuf {
        self.file.with_extension("old.log")
    }
}

fn one_line(message: &str) -> String {
    let flat = message.replace("\r\n", " ⏎ ").replace('\n', " ⏎ ");
    SECRET.replace_all(&flat, "$1$2[masqué]")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_log_line_stays_on_one_line_and_hides_tokens() {
        assert_eq!(
            one_line("échec\r\n\"access_token\":\"abcdefghijklmnop\" fin"),
            "échec ⏎ \"access_token\":\"[masqué]\" fin"
        );
    }

    #[test]
    fn the_log_rotates_once_full() {
        let dir = tempfile::tempdir().unwrap();
        let log = FileLog::rotating_at(dir.path().join("logs/launcher.log"), 80);
        log.info("premier message");
        log.warn("second message, assez long pour dépasser");
        assert!(
            fs::read_to_string(log.old_file())
                .unwrap()
                .contains("[info] premier")
        );
        assert!(
            fs::read_to_string(dir.path().join("logs/launcher.log"))
                .unwrap()
                .contains("[warn] second")
        );
        assert_eq!(files::file_name(&log.old_file()), "launcher.old.log");
    }
}
