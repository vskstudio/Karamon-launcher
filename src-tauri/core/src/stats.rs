use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::shared::durable_file::{
    DurableFileError, FileState, JsonFile, UnreadableCause, UnreadablePolicy,
};
use crate::shared::file_log::FileLog;

/// The play time, the number of games, and the first and last dates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayTime {
    pub(crate) total_play_ms: u64,
    pub(crate) sessions: u64,
    pub(crate) last_played_at: Option<u64>,
    pub(crate) first_played_at: Option<u64>,
}

impl PlayTime {
    fn decode(fields: &Map<String, Value>) -> Self {
        let number = |key: &str| fields.get(key).and_then(Value::as_u64);
        Self {
            total_play_ms: number("totalPlayMs").unwrap_or(0),
            sessions: number("sessions").unwrap_or(0),
            last_played_at: number("lastPlayedAt"),
            first_played_at: number("firstPlayedAt"),
        }
    }
}

/// Counts the time played and keeps it in `stats.json`.
#[derive(Debug)]
pub struct PlayStats {
    file: JsonFile,
    log: Arc<FileLog>,
    session_start: Option<u64>,
}

impl PlayStats {
    /// Keeps the play time in `stats_file`. A failed save goes to `log`.
    pub fn new(stats_file: impl Into<PathBuf>, log: Arc<FileLog>) -> Self {
        Self {
            file: JsonFile::new(stats_file, UnreadablePolicy::SetAside).compact(),
            log,
            session_start: None,
        }
    }

    /// The play time so far, zero when none is known.
    pub fn read(&mut self) -> PlayTime {
        self.readable().unwrap_or_default()
    }

    pub(crate) fn start_session(&mut self, now: u64) {
        self.session_start = None;
        let Some(mut stats) = self.readable() else {
            return;
        };
        self.session_start = Some(now);
        stats.first_played_at = stats.first_played_at.filter(|at| *at > 0).or(Some(now));
        stats.last_played_at = Some(now);
        stats.sessions = stats.sessions.saturating_add(1);
        self.write(stats);
    }

    /// Adds the game that ends at `now`, in milliseconds since 1970.
    ///
    /// Does nothing when no game was counted as started.
    pub fn end_session(&mut self, now: u64) {
        let Some(started) = self.session_start.take() else {
            return;
        };
        if let Some(mut stats) = self.readable() {
            stats.total_play_ms = stats
                .total_play_ms
                .saturating_add(now.saturating_sub(started));
            self.write(stats);
        }
    }

    /// Forgets the play time.
    pub fn reset(&mut self) -> PlayTime {
        self.write(PlayTime::default());
        PlayTime::default()
    }

    fn readable(&mut self) -> Option<PlayTime> {
        match self.file.read_object() {
            FileState::Read(fields) => Some(PlayTime::decode(&fields)),
            FileState::Unreadable {
                cause: UnreadableCause::Io,
                ..
            } => None,
            FileState::Missing | FileState::Unreadable { .. } => Some(PlayTime::default()),
        }
    }

    fn write(&mut self, stats: PlayTime) {
        let written = serde_json::to_value(stats)
            .map_err(DurableFileError::from)
            .and_then(|value| self.file.write(&value));
        if let Err(cause) = written {
            self.log
                .warn(&format!("Temps de jeu non enregistré : {cause}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn stats_in(file: &Path) -> PlayStats {
        let log = FileLog::new(file.with_file_name("launcher.log"));
        PlayStats::new(file, Arc::new(log))
    }

    #[test]
    fn the_play_time_of_electron_goes_on_growing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("stats.json");
        fs::write(
            &file,
            r#"{"totalPlayMs":5000,"sessions":3,"lastPlayedAt":20,"firstPlayedAt":10}"#,
        )
        .unwrap();
        let mut stats = stats_in(&file);
        stats.start_session(100);
        stats.end_session(1100);
        stats.end_session(9000);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"totalPlayMs":6000,"sessions":4,"lastPlayedAt":100,"firstPlayedAt":10}"#
        );
        assert_eq!(stats.reset(), PlayTime::default());
        assert_eq!(stats_in(&file).read(), PlayTime::default());
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_an_unreachable_one_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("stats.json");
        fs::write(&file, "{abîmé").unwrap();
        let mut stats = stats_in(&file);
        assert_eq!(stats.read(), PlayTime::default());
        stats.start_session(100);
        assert_eq!(stats.read().sessions, 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);

        let folder = dir.path().join("dossier");
        fs::create_dir(&folder).unwrap();
        let mut unreachable = stats_in(&folder);
        unreachable.start_session(100);
        unreachable.end_session(200);
        unreachable.reset();
        assert!(dir.path().join("launcher.log").is_file());
        assert!(folder.is_dir());
    }
}
