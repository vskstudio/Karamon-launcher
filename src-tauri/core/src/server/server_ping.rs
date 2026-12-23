use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

use serde::de::IgnoredAny;
use serde::ser::SerializeMap;
use serde::{Deserialize, Serialize, Serializer};

const HANDSHAKE_NEXT_STATE: u32 = 1;
const STATUS_REQUEST: [u8; 2] = [0x01, 0x00];
const MAX_VAR_INT_BYTES: u32 = 5;
const MAX_ANSWER_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct SamplePlayer {
    pub(crate) name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineServer {
    pub players: i64,
    pub(crate) max_players: i64,
    pub(crate) motd: String,
    pub(crate) version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) sample: Option<Vec<SamplePlayer>>,
}

/// What the game server answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PingResult {
    /// The server answered, with its players.
    Online(OnlineServer),
    /// No address of the server answered in time.
    Offline,
}

impl Serialize for PingResult {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Online<'answer> {
            online: bool,
            #[serde(flatten)]
            server: &'answer OnlineServer,
        }
        match self {
            Self::Online(server) => Online {
                online: true,
                server,
            }
            .serialize(serializer),
            Self::Offline => {
                let mut map = serializer.serialize_map(Some(1))?;
                map.serialize_entry("online", &false)?;
                map.end()
            }
        }
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StatusJson {
    players: StatusPlayers,
    description: Description,
    version: StatusVersion,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StatusPlayers {
    online: i64,
    max: i64,
    sample: Option<Vec<SamplePlayer>>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct StatusVersion {
    name: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Description {
    Plain(String),
    Component {
        #[serde(default)]
        text: String,
    },
    Unknown(IgnoredAny),
}

impl Default for Description {
    fn default() -> Self {
        Self::Plain(String::new())
    }
}

pub(super) fn ping(host: &str, port: u16, protocol: u32, timeout: Duration) -> PingResult {
    ask(host, port, protocol, timeout).map_or(PingResult::Offline, PingResult::Online)
}

fn ask(host: &str, port: u16, protocol: u32, timeout: Duration) -> io::Result<OnlineServer> {
    let mut stream = connect(host, port, timeout)?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    stream.write_all(&handshake(host, port, protocol))?;
    stream.write_all(&STATUS_REQUEST)?;
    read_status(&mut stream.take(MAX_ANSWER_BYTES))
}

fn connect(host: &str, port: u16, timeout: Duration) -> io::Result<TcpStream> {
    let mut failure = io::Error::from(io::ErrorKind::NotFound);
    for address in (host, port).to_socket_addrs()? {
        match TcpStream::connect_timeout(&address, timeout) {
            Ok(stream) => return Ok(stream),
            Err(cause) => failure = cause,
        }
    }
    Err(failure)
}

fn handshake(host: &str, port: u16, protocol: u32) -> Vec<u8> {
    let mut payload = var_int(0);
    payload.extend(var_int(protocol));
    payload.extend(var_int(length(host.as_bytes())));
    payload.extend(host.as_bytes());
    payload.extend(port.to_be_bytes());
    payload.extend(var_int(HANDSHAKE_NEXT_STATE));
    let mut packet = var_int(length(&payload));
    packet.extend(payload);
    packet
}

fn length(bytes: &[u8]) -> u32 {
    u32::try_from(bytes.len()).unwrap_or(u32::MAX)
}

fn var_int(mut value: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let [low, ..] = (value & 0x7f).to_le_bytes();
        value >>= 7;
        if value == 0 {
            bytes.push(low);
            return bytes;
        }
        bytes.push(low | 0x80);
    }
}

fn read_var_int(stream: &mut impl Read) -> io::Result<u32> {
    let mut value = 0;
    for index in 0..MAX_VAR_INT_BYTES {
        let mut byte = [0];
        stream.read_exact(&mut byte)?;
        let [byte] = byte;
        value |= u32::from(byte & 0x7f) << index.saturating_mul(7);
        if byte & 0x80 == 0 {
            break;
        }
    }
    Ok(value)
}

fn read_status(stream: &mut impl Read) -> io::Result<OnlineServer> {
    let _packet_length = read_var_int(stream)?;
    let _packet_id = read_var_int(stream)?;
    let expected = u64::from(read_var_int(stream)?);
    let mut json = Vec::new();
    stream.take(expected).read_to_end(&mut json)?;
    let status: StatusJson = serde_json::from_slice(&json)?;
    let motd = match status.description {
        Description::Plain(text) | Description::Component { text } => text,
        Description::Unknown(_) => String::new(),
    };
    Ok(OnlineServer {
        players: status.players.online,
        max_players: status.players.max,
        motd,
        version: status.version.name,
        sample: status.players.sample,
    })
}

#[cfg(test)]
mod tests {
    use std::net::TcpListener;
    use std::thread;

    use serde_json::json;

    use super::*;

    const LIMIT: Duration = Duration::from_secs(5);

    fn answering(status: &serde_json::Value) -> u16 {
        let text = status.to_string();
        let mut payload = var_int(0);
        payload.extend(var_int(length(text.as_bytes())));
        payload.extend(text.as_bytes());
        let mut packet = var_int(length(&payload));
        packet.extend(payload);
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut asked = [
                handshake("127.0.0.1", port, 767).as_slice(),
                &STATUS_REQUEST,
            ]
            .concat();
            stream.read_exact(&mut asked).unwrap();
            for part in packet.chunks(7) {
                stream.write_all(part).unwrap();
            }
        });
        port
    }

    #[test]
    fn an_online_server_is_described() {
        let port = answering(&json!({
            "players": { "online": 3, "max": 200, "sample": [{ "name": "Kara" }] },
            "description": { "text": "Karamon" },
            "version": { "name": "1.21.1" },
        }));
        let answer = serde_json::to_value(ping("127.0.0.1", port, 767, LIMIT)).unwrap();
        let expected = json!({
            "online": true, "players": 3, "maxPlayers": 200, "motd": "Karamon",
            "version": "1.21.1", "sample": [{ "name": "Kara" }],
        });
        assert_eq!(answer, expected);
    }

    #[test]
    fn an_unusual_description_does_not_hide_an_online_server() {
        for description in [json!(null), json!(["Karamon", { "text": "!" }])] {
            let port = answering(&json!({ "description": description }));
            let answer = ping("127.0.0.1", port, 767, LIMIT);
            assert!(matches!(answer, PingResult::Online(_)), "{answer:?}");
        }
    }

    #[test]
    fn a_server_that_hangs_up_is_offline() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        thread::spawn(move || drop(listener.accept()));
        assert_eq!(ping("127.0.0.1", port, 767, LIMIT), PingResult::Offline);
    }

    #[test]
    fn a_closed_port_is_offline() {
        let port = TcpListener::bind(("127.0.0.1", 0))
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let answer = serde_json::to_value(ping("127.0.0.1", port, 767, LIMIT)).unwrap();
        assert_eq!(answer, json!({ "online": false }));
    }

    #[test]
    fn long_numbers_take_several_bytes() {
        assert_eq!(var_int(767), [0xff, 0x05]);
        assert_eq!(read_var_int(&mut [0xff, 0x05].as_slice()).unwrap(), 767);
    }
}
