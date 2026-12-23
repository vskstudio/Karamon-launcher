use std::fmt;
use std::io::{Read, Write};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::pipe::{self, Connection, DiscordError, LocalPipe};
use crate::shared::file_log::FileLog;
use crate::shared::files;
use crate::shared::identity::{PROFILE_NAME, SERVER_HOST};

const APP_ID: &str = "1550981242508410994";
const LARGE_IMAGE: &str = "karamon";
const COUNT_INTERVAL: Duration = Duration::from_mins(1);
const RECONNECT_INTERVAL: Duration = Duration::from_secs(30);

/// What the Discord presence needs from the launcher.
pub struct DiscordOptions {
    /// Where the connections and refusals of Discord are noted.
    pub log: Arc<FileLog>,
    /// Counts the players online, or returns `None` when the server does not answer.
    pub player_count: Box<dyn Fn() -> Option<i64> + Send>,
}

impl fmt::Debug for DiscordOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DiscordOptions").finish_non_exhaustive()
    }
}

/// The handle of the thread that shows Karamon on the Discord profile.
#[derive(Debug, Clone)]
pub struct DiscordPresence {
    signals: Sender<Signal>,
}

impl DiscordPresence {
    /// Starts the thread. It waits for Discord and reconnects by itself.
    pub fn start(options: DiscordOptions) -> Self {
        let (sender, signals) = mpsc::channel();
        thread::spawn(move || Session::new(options).follow(&signals));
        Self { signals: sender }
    }

    /// Tells Discord whether the player is in the game or in the launcher.
    pub fn game_running(&self, running: bool) {
        drop(self.signals.send(if running {
            Signal::GameStarted
        } else {
            Signal::GameStopped
        }));
    }
}

#[derive(Debug)]
enum Signal {
    GameStarted,
    GameStopped,
}

#[derive(Debug)]
struct Session {
    options: DiscordOptions,
    connection: Option<Connection<LocalPipe>>,
    players: Option<i64>,
    last_line: String,
}

impl Session {
    fn new(options: DiscordOptions) -> Self {
        Self {
            options,
            connection: None,
            players: None,
            last_line: String::new(),
        }
    }

    fn follow(mut self, signals: &Receiver<Signal>) {
        let mut playing = false;
        let mut counted: Option<Instant> = None;
        loop {
            if !playing && counted.is_none_or(|last| last.elapsed() >= COUNT_INTERVAL) {
                self.players = (self.options.player_count)();
                counted = Some(Instant::now());
            }
            if self.connection.is_none() {
                self.connect();
            }
            if !playing {
                self.show_menu();
            }
            match signals.recv_timeout(RECONNECT_INTERVAL) {
                Ok(Signal::GameStarted) => playing = true,
                Ok(Signal::GameStopped) => {
                    playing = false;
                    counted = None;
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    fn connect(&mut self) {
        match pipe::connect(APP_ID) {
            Ok(connection) => {
                self.log(format!(
                    "[Discord] connecté en tant que {}",
                    connection.user()
                ));
                self.connection = Some(connection);
            }
            Err(cause) => self.log(format!("[Discord] connexion impossible : {cause}")),
        }
    }

    fn show_menu(&mut self) {
        let Some(connection) = &mut self.connection else {
            return;
        };
        match show(connection, self.players) {
            Ok(line) => self.log(line),
            Err(cause) => {
                self.log(format!("[Discord] déconnecté : {cause}"));
                self.connection = None;
            }
        }
    }

    fn log(&mut self, line: String) {
        if line != self.last_line {
            self.options.log.info(&line);
            self.last_line = line;
        }
    }
}

fn show<P: Read + Write>(
    connection: &mut Connection<P>,
    players: Option<i64>,
) -> Result<String, DiscordError> {
    let state = players_text(players);
    let bare = json!({
        "type": 0,
        "created_at": files::now_ms(),
        "details": "Sur le launcher",
        "state": state,
        "instance": false,
    });
    let mut pictured = bare.clone();
    if let Value::Object(fields) = &mut pictured {
        let title = format!("{PROFILE_NAME} · {SERVER_HOST}");
        fields.insert(
            "assets".to_owned(),
            json!({ "large_image": LARGE_IMAGE, "large_text": title }),
        );
    }
    match connection.show(&pictured) {
        Ok(()) => Ok(format!("[Discord] activité: menu, {state}")),
        Err(DiscordError::Refused(image_reason)) => match connection.show(&bare) {
            Ok(()) => Ok(format!(
                "[Discord] activité (sans image): menu, image refusée : {image_reason}"
            )),
            Err(DiscordError::Refused(reason)) => {
                Ok(format!("[Discord] activité refusée : {reason}"))
            }
            Err(cause) => Err(cause),
        },
        Err(cause) => Err(cause),
    }
}

fn players_text(players: Option<i64>) -> String {
    match players {
        Some(1) => format!("1 joueur en ligne · {SERVER_HOST}"),
        Some(count) => format!("{count} joueurs en ligne · {SERVER_HOST}"),
        None => SERVER_HOST.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_activity_counts_the_players() {
        assert_eq!(players_text(None), "play.karamon.fr");
        assert_eq!(players_text(Some(1)), "1 joueur en ligne · play.karamon.fr");
        assert_eq!(
            players_text(Some(0)),
            "0 joueurs en ligne · play.karamon.fr"
        );
    }
}
