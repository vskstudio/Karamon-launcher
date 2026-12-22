use std::collections::HashSet;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use super::instance_session::RunningGame;
use crate::integrity::crash_diagnosis::{
    detect_corruption, is_early_crash, read_crash_evidence, stopped_cleanly,
};
use crate::shared::child_process::detached;
use crate::shared::files::{clock_ms, now_ms};
use crate::shared::game_instance::GameInstance;
use crate::shared::locked::locked;

const SPAWN_FAILURE_CODE: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExitTrigger {
    CrashEarly,
    Crash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameEnd {
    pub code: Option<i32>,
    pub corruption: Vec<&'static str>,
    pub trigger: Option<ExitTrigger>,
}

impl GameEnd {
    fn of(code: Option<i32>, instance: &GameInstance, started_at_ms: u64) -> Self {
        let since = clock_ms(started_at_ms);
        let early = is_early_crash(code, started_at_ms, now_ms());
        let corruption = if early {
            detect_corruption(&read_crash_evidence(instance, since))
        } else {
            Vec::new()
        };
        let trigger = if code == Some(0) || stopped_cleanly(instance, since) {
            None
        } else if early {
            Some(ExitTrigger::CrashEarly)
        } else {
            Some(ExitTrigger::Crash)
        };
        Self {
            code,
            corruption,
            trigger,
        }
    }
}

pub struct GameEvents {
    pub on_log: Arc<dyn Fn(&str) + Send + Sync>,
    pub on_exit: Box<dyn FnOnce(GameEnd) + Send>,
}

impl fmt::Debug for GameEvents {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GameEvents").finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub(super) struct AccountSeat {
    taken: Arc<Mutex<HashSet<String>>>,
    account: String,
}

impl AccountSeat {
    pub(super) fn take(taken: &Arc<Mutex<HashSet<String>>>, account: &str) -> Option<Self> {
        locked(taken).insert(account.to_owned()).then(|| Self {
            taken: Arc::clone(taken),
            account: account.to_owned(),
        })
    }
}

impl Drop for AccountSeat {
    fn drop(&mut self) {
        locked(&self.taken).remove(&self.account);
    }
}

pub struct PreparedGame {
    pub java: PathBuf,
    pub args: Vec<String>,
    pub dir: PathBuf,
    pub(super) seat: AccountSeat,
}

impl fmt::Debug for PreparedGame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedGame")
            .field("java", &self.java)
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub struct GameProcess {
    pub(super) game: PreparedGame,
    pub(super) running: RunningGame,
    pub(super) instance: GameInstance,
}

impl GameProcess {
    pub fn command(&self) -> &PreparedGame {
        &self.game
    }

    pub fn start(self, events: GameEvents) {
        thread::spawn(move || self.run(events));
    }

    fn run(self, GameEvents { on_log, on_exit }: GameEvents) {
        let Self {
            game,
            running,
            instance,
        } = self;
        let started_at = now_ms();
        let code = spawn(&game).and_then(|mut child| {
            forward_lines(child.stdout.take(), &on_log);
            forward_lines(child.stderr.take(), &on_log);
            child.wait()
        });
        let code = match code {
            Ok(status) => status.code(),
            Err(cause) => {
                on_log(&format!("Erreur Java: {cause}"));
                Some(SPAWN_FAILURE_CODE)
            }
        };
        drop(game.seat);
        drop(running);
        on_exit(GameEnd::of(code, &instance, started_at));
    }
}

fn spawn(game: &PreparedGame) -> io::Result<Child> {
    let mut command = Command::new(&game.java);
    command
        .args(&game.args)
        .current_dir(&game.dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    detached(&mut command).spawn()
}

fn forward_lines(
    stream: Option<impl Read + Send + 'static>,
    on_line: &Arc<dyn Fn(&str) + Send + Sync>,
) {
    let Some(stream) = stream else {
        return;
    };
    let on_line = Arc::clone(on_line);
    thread::spawn(move || for_each_line(stream, on_line.as_ref()));
}

fn for_each_line(stream: impl Read, on_line: &dyn Fn(&str)) {
    let mut reader = BufReader::new(stream);
    let mut line = Vec::new();
    while reader
        .read_until(b'\n', &mut line)
        .is_ok_and(|read| read > 0)
    {
        let text = String::from_utf8_lossy(&line);
        let text = text.trim_end_matches(['\r', '\n']);
        if !text.trim().is_empty() {
            on_line(text);
        }
        line.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use super::super::InstanceSession;
    use super::*;

    #[test]
    fn output_is_cut_into_lines_without_the_empty_ones() {
        let lines = Mutex::new(Vec::new());
        for_each_line("un\r\n\n  \ndeux\nfin".as_bytes(), &|line| {
            locked(&lines).push(line.to_owned());
        });
        assert_eq!(lines.into_inner().unwrap(), ["un", "deux", "fin"]);
    }

    fn end_of(java: &str, args: &[&str]) -> (GameEnd, Vec<String>, bool) {
        let dir = tempfile::tempdir().unwrap();
        let session = Arc::new(InstanceSession::new(GameInstance::new(dir.path())));
        let taken = Arc::new(Mutex::new(HashSet::new()));
        let process = GameProcess {
            game: PreparedGame {
                java: PathBuf::from(java),
                args: args.iter().map(|arg| (*arg).to_owned()).collect(),
                dir: dir.path().to_owned(),
                seat: AccountSeat::take(&taken, "a").unwrap(),
            },
            running: Arc::clone(&session).game_started(),
            instance: GameInstance::new(dir.path()),
        };
        assert!(AccountSeat::take(&taken, "a").is_none());
        let lines = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&lines);
        let (ended, end) = mpsc::channel();
        process.start(GameEvents {
            on_log: Arc::new(move |line| locked(&seen).push(line.to_owned())),
            on_exit: Box::new(move |end| ended.send(end).unwrap()),
        });
        let end = end.recv_timeout(Duration::from_secs(10)).unwrap();
        let free = !session.game_running() && AccountSeat::take(&taken, "a").is_some();
        (end, locked(&lines).clone(), free)
    }

    #[test]
    fn a_java_that_does_not_start_ends_the_game() {
        let (end, lines, free) = end_of("/nulle/part/java", &[]);
        assert_eq!(
            (end.code, end.trigger, free),
            (Some(-1), Some(ExitTrigger::CrashEarly), true)
        );
        assert!(lines.concat().starts_with("Erreur Java: "));
    }

    #[cfg(unix)]
    #[test]
    fn the_exit_code_decides_whether_it_crashed() {
        let clean = end_of("/bin/sh", &["-c", "exit 0"]).0;
        assert_eq!((clean.code, clean.trigger), (Some(0), None));
        let crash = end_of("/bin/sh", &["-c", "exit 3"]).0;
        assert_eq!(
            (crash.code, crash.trigger),
            (Some(3), Some(ExitTrigger::CrashEarly))
        );
    }
}
