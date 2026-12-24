use std::collections::HashSet;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

use super::horizon::HorizonSession;
use super::instance_session::RunningGame;
use crate::integrity::crash_diagnosis::{
    detect_corruption, is_early_crash, read_crash_evidence, stopped_cleanly,
};
use crate::shared::child_process::detached;
use crate::shared::files::{clock_ms, now_ms};
use crate::shared::game_client::GameClient;
use crate::shared::game_instance::GameInstance;
use crate::shared::locked::locked;

const SPAWN_FAILURE_CODE: i32 = -1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExitTrigger {
    CrashEarly,
    Crash,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameEnd {
    pub(crate) client: GameClient,
    pub(crate) code: Option<i32>,
    pub(crate) corruption: Vec<&'static str>,
    pub(crate) trigger: Option<ExitTrigger>,
}

impl GameEnd {
    fn of(
        client: GameClient,
        code: Option<i32>,
        instance: &GameInstance,
        started_at_ms: u64,
    ) -> Self {
        let since = clock_ms(started_at_ms);
        let early = is_early_crash(code, started_at_ms, now_ms());
        let corruption = if early && client == GameClient::Java {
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
            client,
            code,
            corruption,
            trigger,
        }
    }
}

/// What to call while a game runs and when it ends.
pub struct GameEvents {
    pub(crate) on_log: Arc<dyn Fn(&str) + Send + Sync>,
    pub(crate) on_exit: Box<dyn FnOnce(GameEnd) + Send>,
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

/// A game ready to start: its command and the folder it runs in.
pub struct PreparedGame {
    /// The program to run.
    pub program: PathBuf,
    /// Its arguments, access token included.
    pub args: Vec<String>,
    /// The folder the program starts in.
    pub dir: PathBuf,
    pub(super) session: Option<HorizonSession>,
    pub(super) seat: AccountSeat,
}

impl fmt::Debug for PreparedGame {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PreparedGame")
            .field("program", &self.program)
            .field("dir", &self.dir)
            .finish_non_exhaustive()
    }
}

/// A prepared game, not started yet.
#[derive(Debug)]
pub struct GameProcess {
    pub(crate) client: GameClient,
    pub(super) game: PreparedGame,
    pub(super) running: RunningGame,
    pub(super) instance: GameInstance,
}

impl GameProcess {
    /// The command that starts this game.
    pub fn command(&self) -> &PreparedGame {
        &self.game
    }

    pub(crate) fn start(self, events: GameEvents) {
        thread::spawn(move || self.run(events));
    }

    fn run(self, GameEvents { on_log, on_exit }: GameEvents) {
        let Self {
            client,
            game,
            running,
            instance,
        } = self;
        let started_at = now_ms();
        let on_log = without_token(on_log, game.session.as_ref());
        let code = spawn(&game).and_then(|mut child| {
            forward_lines(child.stdout.take(), &on_log);
            forward_lines(child.stderr.take(), &on_log);
            if let Some(session) = &game.session
                && let Err(cause) = hand_over(session, child.stdin.take())
            {
                on_log(&format!("Session non transmise au jeu : {cause}"));
            }
            child.wait()
        });
        let code = match code {
            Ok(status) => status.code(),
            Err(cause) => {
                on_log(&format!("Erreur {}: {cause}", client.label()));
                Some(SPAWN_FAILURE_CODE)
            }
        };
        drop(game.seat);
        drop(running);
        on_exit(GameEnd::of(client, code, &instance, started_at));
    }
}

fn spawn(game: &PreparedGame) -> io::Result<Child> {
    let mut command = Command::new(&game.program);
    command
        .args(&game.args)
        .current_dir(&game.dir)
        .stdin(if game.session.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    detached(&mut command).spawn()
}

fn hand_over(session: &HorizonSession, stdin: Option<ChildStdin>) -> io::Result<()> {
    stdin.map_or(Ok(()), |mut stdin| {
        stdin.write_all(session.to_json().as_bytes())
    })
}

type OnLine = Arc<dyn Fn(&str) + Send + Sync>;

fn without_token(on_log: OnLine, session: Option<&HorizonSession>) -> OnLine {
    let Some(session) = session else {
        return on_log;
    };
    let token = session.access_token.clone();
    Arc::new(move |line| on_log(&line.replace(&token, "***")))
}

fn forward_lines(stream: Option<impl Read + Send + 'static>, on_line: &OnLine) {
    let Some(stream) = stream else {
        return;
    };
    let on_line = Arc::clone(on_line);
    thread::spawn(move || for_each_line(stream, on_line.as_ref()));
}

pub(super) fn for_each_line(stream: impl Read, on_line: &dyn Fn(&str)) {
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
        end_with(GameClient::Java, java, args, None)
    }

    fn end_with(
        client: GameClient,
        program: &str,
        args: &[&str],
        session_json: Option<HorizonSession>,
    ) -> (GameEnd, Vec<String>, bool) {
        let dir = tempfile::tempdir().unwrap();
        let session = Arc::new(InstanceSession::new(GameInstance::new(dir.path())));
        let taken = Arc::new(Mutex::new(HashSet::new()));
        let process = GameProcess {
            client,
            game: PreparedGame {
                program: PathBuf::from(program),
                args: args.iter().map(|arg| (*arg).to_owned()).collect(),
                dir: dir.path().to_owned(),
                session: session_json,
                seat: AccountSeat::take(&taken, "a").unwrap(),
            },
            running: Arc::clone(&session).game_started(),
            instance: GameInstance::new(dir.path()),
        };
        assert!(AccountSeat::take(&taken, "a").is_none());
        let lines = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&lines);
        let (ended, ends) = mpsc::channel();
        process.start(GameEvents {
            on_log: Arc::new(move |line| locked(&seen).push(line.to_owned())),
            on_exit: Box::new(move |exit| ended.send(exit).unwrap()),
        });
        let end = ends.recv_timeout(Duration::from_secs(10)).unwrap();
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

    #[cfg(unix)]
    #[test]
    fn horizon_receives_its_session_on_stdin_and_the_token_never_reaches_the_console() {
        let session = HorizonSession {
            name: "Joueur".to_owned(),
            uuid: "u".to_owned(),
            access_token: "jeton-secret".to_owned(),
        };
        assert!(!format!("{session:?}").contains("jeton-secret"));
        let args = ["-c", "cat; echo; echo jeton-secret; sleep 0.2; exit 1"];
        let (end, lines, _) = end_with(GameClient::Horizon, "/bin/sh", &args, Some(session));
        assert_eq!((end.client, end.code), (GameClient::Horizon, Some(1)));
        assert_eq!(end.corruption, [""; 0]);
        assert_eq!(
            lines,
            [
                r#"{"name":"Joueur","uuid":"u","access_token":"***","user_type":"msa"}"#,
                "***"
            ]
        );
    }
}
