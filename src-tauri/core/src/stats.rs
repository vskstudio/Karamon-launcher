use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::shared::durable_file::{FileState, JsonFile, UnreadableCause, UnreadablePolicy};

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

#[derive(Debug)]
pub struct PlayStats {
    file: JsonFile,
    session_start: Option<u64>,
}

impl PlayStats {
    pub fn new(stats_file: impl Into<PathBuf>) -> Self {
        Self {
            file: JsonFile::new(stats_file, UnreadablePolicy::SetAside).compact(),
            session_start: None,
        }
    }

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
        if let Ok(value) = serde_json::to_value(stats) {
            drop(self.file.write(&value));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_play_time_of_electron_goes_on_growing() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("stats.json");
        fs::write(
            &file,
            r#"{"totalPlayMs":5000,"sessions":3,"lastPlayedAt":20,"firstPlayedAt":10}"#,
        )
        .unwrap();
        let mut stats = PlayStats::new(&file);
        stats.start_session(100);
        stats.end_session(1100);
        stats.end_session(9000);
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            r#"{"totalPlayMs":6000,"sessions":4,"lastPlayedAt":100,"firstPlayedAt":10}"#
        );
        assert_eq!(stats.reset(), PlayTime::default());
        assert_eq!(PlayStats::new(&file).read(), PlayTime::default());
    }

    #[test]
    fn a_damaged_file_is_set_aside_and_an_unreachable_one_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("stats.json");
        fs::write(&file, "{abîmé").unwrap();
        let mut stats = PlayStats::new(&file);
        assert_eq!(stats.read(), PlayTime::default());
        stats.start_session(100);
        assert_eq!(stats.read().sessions, 1);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 2);

        let folder = dir.path().join("dossier");
        fs::create_dir(&folder).unwrap();
        let mut unreachable = PlayStats::new(&folder);
        unreachable.start_session(100);
        unreachable.end_session(200);
        assert!(folder.is_dir());
    }
}
