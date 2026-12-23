use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::server_ping::{PingResult, ping};
use crate::config::ServerInfo;
use crate::shared::identity::{PUBLIC_SERVER_HOST, SERVER_HOST};

const PING_TIMEOUT: Duration = Duration::from_secs(5);

/// Asks a game server for its state, as the game does.
#[derive(Debug, Clone, Copy)]
pub struct ServerStatus {
    protocol: u32,
}

impl ServerStatus {
    /// Speaks the Minecraft protocol of this number.
    pub fn new(protocol: u32) -> Self {
        Self { protocol }
    }

    /// Asks every address of `server` at once and keeps the first real answer.
    pub fn ping(self, server: &ServerInfo) -> PingResult {
        let (answered, answers) = mpsc::channel();
        for host in candidate_hosts(&server.host) {
            let answered = answered.clone();
            let port = server.port;
            thread::spawn(move || answered.send(ping(&host, port, self.protocol, PING_TIMEOUT)));
        }
        drop(answered);
        answers
            .into_iter()
            .find(|answer| *answer != PingResult::Offline)
            .unwrap_or(PingResult::Offline)
    }
}

fn candidate_hosts(configured: &str) -> Vec<String> {
    let host = if configured.is_empty() {
        PUBLIC_SERVER_HOST
    } else {
        configured
    };
    let host = host.trim().to_lowercase();
    if host == PUBLIC_SERVER_HOST && SERVER_HOST != PUBLIC_SERVER_HOST {
        vec![SERVER_HOST.to_owned(), host]
    } else {
        vec![host]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_public_address_also_tries_the_direct_one() {
        assert_eq!(candidate_hosts(""), [SERVER_HOST, PUBLIC_SERVER_HOST]);
        assert_eq!(candidate_hosts(" LOCALHOST "), ["localhost"]);
    }
}
