use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::shared::game_client::GameClient;
use crate::shared::graphics_preset::GraphicsPreset;
use crate::shared::identity::{DEFAULT_MEMORY_MB, SERVER_HOST, SERVER_PORT};

const MAX_TEXT_LENGTH: usize = 4096;
const MIN_MEMORY_MB: u64 = 512;
const MAX_MEMORY_MB: u64 = 1024 * 1024;
const SECOND_INSTANCE_MEMORY_MB: u64 = 6144;

/// The game server the launcher joins and watches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ServerInfo {
    pub(crate) host: String,
    pub(crate) port: u16,
}

impl Default for ServerInfo {
    fn default() -> Self {
        Self {
            host: SERVER_HOST.to_owned(),
            port: SERVER_PORT,
        }
    }
}

/// Every setting of the player, under the names used by `config.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppConfig {
    pub(crate) mc_game_dir: String,
    pub(crate) memory_mb: u64,
    pub(crate) second_instance_memory_mb: u64,
    pub(crate) java_path: String,
    pub(crate) jvm_args: String,
    pub(crate) close_launcher_on_game_start: bool,
    pub(crate) dev_mode: bool,
    pub(crate) client: GameClient,
    pub(crate) graphics_preset: GraphicsPreset,
    pub(crate) potato_hint_dismissed: bool,
    /// Whether the memory was already sized to the RAM of this machine.
    pub memory_sized_to_machine: bool,
    pub(crate) disable_sodium: bool,
    pub(crate) auto_send_reports: bool,
    /// The server to join.
    pub server: ServerInfo,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            mc_game_dir: String::new(),
            memory_mb: DEFAULT_MEMORY_MB.into(),
            second_instance_memory_mb: SECOND_INSTANCE_MEMORY_MB,
            java_path: String::new(),
            jvm_args: String::new(),
            close_launcher_on_game_start: false,
            dev_mode: false,
            client: GameClient::Java,
            graphics_preset: GraphicsPreset::Full,
            potato_hint_dismissed: false,
            memory_sized_to_machine: false,
            disable_sodium: false,
            auto_send_reports: false,
            server: ServerInfo::default(),
        }
    }
}

impl AppConfig {
    #[must_use]
    pub(crate) fn updated(&self, updates: &Map<String, Value>) -> Self {
        let text = |key, current: &str| text(updates.get(key), current);
        let flag = |key, current| updates.get(key).and_then(Value::as_bool).unwrap_or(current);
        let memory = |key, current, default| {
            whole_number(
                updates.get(key),
                current,
                default,
                MIN_MEMORY_MB,
                MAX_MEMORY_MB,
            )
        };
        let defaults = Self::default();
        Self {
            mc_game_dir: text("mcGameDir", &self.mc_game_dir),
            memory_mb: memory("memoryMb", self.memory_mb, defaults.memory_mb),
            second_instance_memory_mb: memory(
                "secondInstanceMemoryMb",
                self.second_instance_memory_mb,
                defaults.second_instance_memory_mb,
            ),
            java_path: text("javaPath", &self.java_path),
            jvm_args: text("jvmArgs", &self.jvm_args),
            close_launcher_on_game_start: flag(
                "closeLauncherOnGameStart",
                self.close_launcher_on_game_start,
            ),
            dev_mode: flag("devMode", self.dev_mode),
            client: updates
                .get("client")
                .and_then(|client| GameClient::deserialize(client).ok())
                .unwrap_or(self.client),
            graphics_preset: graphics_preset(updates).unwrap_or(self.graphics_preset),
            potato_hint_dismissed: flag("potatoHintDismissed", self.potato_hint_dismissed),
            memory_sized_to_machine: flag("memorySizedToMachine", self.memory_sized_to_machine),
            disable_sodium: flag("disableSodium", self.disable_sodium),
            auto_send_reports: flag("autoSendReports", self.auto_send_reports),
            server: self.server.updated(updates.get("server")),
        }
    }
}

impl ServerInfo {
    fn updated(&self, updates: Option<&Value>) -> Self {
        let field = |key| updates.and_then(|server| server.get(key));
        let defaults = Self::default();
        let host = text(field("host"), &self.host).trim().to_owned();
        let port = whole_number(
            field("port"),
            self.port.into(),
            defaults.port.into(),
            1,
            u16::MAX.into(),
        );
        Self {
            host: if host.is_empty() { defaults.host } else { host },
            port: u16::try_from(port).unwrap_or(defaults.port),
        }
    }
}

fn graphics_preset(updates: &Map<String, Value>) -> Option<GraphicsPreset> {
    let chosen = updates
        .get("graphicsPreset")
        .and_then(|preset| GraphicsPreset::deserialize(preset).ok());
    let was_potato = updates.get("potatoMode").and_then(Value::as_bool) == Some(true);
    chosen.or(was_potato.then_some(GraphicsPreset::Light))
}

fn text(value: Option<&Value>, current: &str) -> String {
    match value.and_then(Value::as_str) {
        Some(text) => text.chars().take(MAX_TEXT_LENGTH).collect(),
        None => current.to_owned(),
    }
}

fn whole_number(value: Option<&Value>, current: u64, default: u64, min: u64, max: u64) -> u64 {
    let Some(number) = value.and_then(Value::as_f64) else {
        return current;
    };
    format!("{:.0}", number.trunc())
        .parse()
        .ok()
        .filter(|whole| (min..=max).contains(whole))
        .unwrap_or(default)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn read(raw: &Value) -> AppConfig {
        AppConfig::default().updated(raw.as_object().unwrap())
    }

    #[test]
    fn invalid_values_take_their_default() {
        let config = read(&json!({
            "memoryMb": 100, "secondInstanceMemoryMb": "beaucoup", "javaPath": 12, "devMode": "oui",
            "graphicsPreset": "ultra", "server": {"host": "  ", "port": 70000}, "inconnu": true,
        }));
        assert_eq!(config, AppConfig::default());
    }

    #[test]
    fn numbers_lose_their_fraction_and_text_its_excess() {
        let config = read(
            &json!({"memoryMb": 8192.9, "jvmArgs": "é".repeat(5000), "server": {"port": 25566.5}}),
        );
        assert_eq!(config.memory_mb, 8192);
        assert_eq!(config.jvm_args.chars().count(), MAX_TEXT_LENGTH);
        assert_eq!(config.server.port, 25566);
        assert_eq!(config.server.host, SERVER_HOST);
    }

    #[test]
    fn the_former_potato_mode_becomes_the_light_preset() {
        assert_eq!(
            read(&json!({"potatoMode": true})).graphics_preset,
            GraphicsPreset::Light
        );
        assert_eq!(
            read(&json!({"potatoMode": true, "graphicsPreset": "balanced"})).graphics_preset,
            GraphicsPreset::Balanced
        );
    }

    #[test]
    fn the_interface_finds_every_field_under_its_name() {
        let written = serde_json::to_value(AppConfig::default()).unwrap();
        let contract = include_str!("../../../../src/ipc/AppConfig.ts");
        for key in written.as_object().unwrap().keys() {
            assert!(contract.contains(&format!("{key}:")), "{key}");
        }
    }
}
