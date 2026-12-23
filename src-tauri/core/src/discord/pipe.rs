#[cfg(unix)]
use std::env;
#[cfg(windows)]
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process;
#[cfg(unix)]
use std::time::Duration;

use serde_json::{Value, json};
use thiserror::Error;

use crate::shared::files;

const PROTOCOL_VERSION: u32 = 1;
const MAX_FRAME_BYTES: u32 = 1024 * 1024;
const PIPES: u32 = 10;
const CLOSE: u32 = 2;
const PING: u32 = 3;
#[cfg(unix)]
const ANSWER_TIMEOUT: Duration = Duration::from_secs(10);

#[cfg(unix)]
pub(super) type LocalPipe = UnixStream;
#[cfg(windows)]
pub(super) type LocalPipe = File;

#[derive(Debug, Error)]
pub(super) enum DiscordError {
    #[error("Discord n'est pas ouvert")]
    NotRunning,
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error("réponse de Discord illisible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("réponse de Discord trop longue")]
    TooLong,
    #[error("connexion fermée par Discord : {0}")]
    Closed(String),
    #[error("{0}")]
    Refused(String),
}

#[derive(Debug, Clone, Copy)]
enum Opcode {
    Handshake,
    Frame,
    Pong,
}

impl Opcode {
    fn code(self) -> u32 {
        match self {
            Self::Handshake => 0,
            Self::Frame => 1,
            Self::Pong => 4,
        }
    }
}

#[derive(Debug)]
pub(super) struct Connection<P> {
    pipe: P,
    user: String,
}

impl<P: Read + Write> Connection<P> {
    pub(super) fn open(pipe: P, client_id: &str) -> Result<Self, DiscordError> {
        let mut connection = Self {
            pipe,
            user: String::new(),
        };
        connection.write(
            Opcode::Handshake,
            &json!({ "v": PROTOCOL_VERSION, "client_id": client_id }),
        )?;
        let ready = connection.read_until(|message| {
            message.pointer("/evt").and_then(Value::as_str) == Some("READY")
        })?;
        ready
            .pointer("/data/user/username")
            .and_then(Value::as_str)
            .unwrap_or("inconnu")
            .clone_into(&mut connection.user);
        Ok(connection)
    }

    pub(super) fn user(&self) -> &str {
        &self.user
    }

    pub(super) fn show(&mut self, activity: &Value) -> Result<(), DiscordError> {
        let nonce = files::next_counter().to_string();
        self.write(
            Opcode::Frame,
            &json!({
                "cmd": "SET_ACTIVITY",
                "args": { "pid": process::id(), "activity": activity },
                "nonce": nonce,
            }),
        )?;
        let answer = self.read_until(|message| {
            message.pointer("/nonce").and_then(Value::as_str) == Some(nonce.as_str())
        })?;
        if answer.pointer("/evt").and_then(Value::as_str) == Some("ERROR") {
            return Err(DiscordError::Refused(message_of(
                answer.pointer("/data/message"),
            )));
        }
        Ok(())
    }

    fn write(&mut self, opcode: Opcode, message: &Value) -> Result<(), DiscordError> {
        let body = serde_json::to_vec(message)?;
        let length = u32::try_from(body.len()).or(Err(DiscordError::TooLong))?;
        let mut frame = opcode.code().to_le_bytes().to_vec();
        frame.extend(length.to_le_bytes());
        frame.extend(body);
        self.pipe.write_all(&frame)?;
        Ok(self.pipe.flush()?)
    }

    fn read_until(&mut self, wanted: impl Fn(&Value) -> bool) -> Result<Value, DiscordError> {
        loop {
            let opcode = self.read_number()?;
            let length = self.read_number()?;
            if length > MAX_FRAME_BYTES {
                return Err(DiscordError::TooLong);
            }
            let mut body = vec![0; usize::try_from(length).or(Err(DiscordError::TooLong))?];
            self.pipe.read_exact(&mut body)?;
            let message: Value = serde_json::from_slice(&body)?;
            match opcode {
                CLOSE => {
                    return Err(DiscordError::Closed(message_of(
                        message.pointer("/message"),
                    )));
                }
                PING => self.write(Opcode::Pong, &message)?,
                _ if wanted(&message) => return Ok(message),
                _ => {}
            }
        }
    }

    fn read_number(&mut self) -> Result<u32, DiscordError> {
        let mut bytes = [0; 4];
        self.pipe.read_exact(&mut bytes)?;
        Ok(u32::from_le_bytes(bytes))
    }
}

fn message_of(value: Option<&Value>) -> String {
    value
        .and_then(Value::as_str)
        .unwrap_or("sans explication")
        .to_owned()
}

pub(super) fn connect(client_id: &str) -> Result<Connection<LocalPipe>, DiscordError> {
    (0..PIPES)
        .flat_map(pipe_paths)
        .find_map(|path| open_pipe(&path).ok())
        .ok_or(DiscordError::NotRunning)
        .and_then(|pipe| Connection::open(pipe, client_id))
}

#[cfg(windows)]
fn pipe_paths(number: u32) -> Vec<PathBuf> {
    vec![PathBuf::from(format!(r"\\?\pipe\discord-ipc-{number}"))]
}

#[cfg(windows)]
fn open_pipe(path: &Path) -> io::Result<LocalPipe> {
    OpenOptions::new().read(true).write(true).open(path)
}

#[cfg(unix)]
fn pipe_paths(number: u32) -> Vec<PathBuf> {
    const SANDBOXES: [&str; 6] = [
        "",
        "snap.discord",
        "app/com.discordapp.Discord",
        "app/com.discordapp.DiscordCanary",
        "app/com.discordapp.DiscordPTB",
        "app/dev.vencord.Vesktop",
    ];
    let runtime_dir = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .find_map(|name| env::var_os(name).filter(|dir| !dir.is_empty()))
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    SANDBOXES
        .iter()
        .map(|sandbox| {
            runtime_dir
                .join(sandbox)
                .join(format!("discord-ipc-{number}"))
        })
        .collect()
}

#[cfg(unix)]
fn open_pipe(path: &Path) -> io::Result<LocalPipe> {
    let pipe = UnixStream::connect(path)?;
    pipe.set_read_timeout(Some(ANSWER_TIMEOUT))?;
    pipe.set_write_timeout(Some(ANSWER_TIMEOUT))?;
    Ok(pipe)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    #[derive(Debug)]
    struct Discord {
        says: Cursor<Vec<u8>>,
        heard: Vec<u8>,
    }

    impl Read for Discord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.says.read(buf)
        }
    }

    impl Write for Discord {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.heard.extend(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    fn discord_saying(frames: &[(u32, Value)]) -> Discord {
        let mut says = Vec::new();
        for (opcode, message) in frames {
            let body = message.to_string();
            says.extend(opcode.to_le_bytes());
            says.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
            says.extend(body.bytes());
        }
        Discord {
            says: Cursor::new(says),
            heard: Vec::new(),
        }
    }

    fn ready() -> (u32, Value) {
        let user = json!({ "user": { "username": "rayan" } });
        (1, json!({ "evt": "READY", "data": user }))
    }

    #[test]
    fn the_handshake_waits_for_the_player_and_answers_pings() {
        let discord = discord_saying(&[(3, json!({ "t": 1 })), ready()]);
        let connection = Connection::open(discord, "42").unwrap();
        assert_eq!(connection.user(), "rayan");
        let handshake = br#"{"v":1,"client_id":"42"}"#;
        let heard = &connection.pipe.heard;
        assert_eq!(heard[..8], [0, 0, 0, 0, 24, 0, 0, 0]);
        assert_eq!(&heard[8..32], handshake);
        assert_eq!(heard[32..40], [4, 0, 0, 0, 7, 0, 0, 0]);
        assert_eq!(&heard[40..], br#"{"t":1}"#);
    }

    #[test]
    fn a_closed_or_silent_discord_is_an_error() {
        let closed = discord_saying(&[(2, json!({ "message": "Invalid Client ID" }))]);
        let refused = Connection::open(closed, "42").unwrap_err();
        assert_eq!(
            refused.to_string(),
            "connexion fermée par Discord : Invalid Client ID"
        );
        assert!(matches!(
            Connection::open(discord_saying(&[]), "42"),
            Err(DiscordError::Io(_))
        ));
        let mut endless = discord_saying(&[]);
        endless.says = Cursor::new([1_u32.to_le_bytes(), u32::MAX.to_le_bytes()].concat());
        assert!(matches!(
            Connection::open(endless, "42"),
            Err(DiscordError::TooLong)
        ));
    }

    #[test]
    fn a_refused_activity_carries_the_reason() {
        let mut connection = Connection::open(discord_saying(&[ready()]), "42").unwrap();
        let first = files::next_counter();
        let refusals: Vec<(u32, Value)> = (first..first + 200)
            .map(|nonce| {
                let refusal = json!({ "message": "asset inconnu" });
                (
                    1,
                    json!({ "evt": "ERROR", "nonce": nonce.to_string(), "data": refusal }),
                )
            })
            .collect();
        connection.pipe = discord_saying(&refusals);
        let refused = connection.show(&json!({})).unwrap_err();
        assert_eq!(refused.to_string(), "asset inconnu");
    }
}
