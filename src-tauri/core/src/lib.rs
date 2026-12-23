//! Everything the Karamon launcher does, without a window.
//!
//! Owns the accounts, the settings, the mod pack, the installation and the
//! start of the game, the failure reports, the shop and the wiki. It knows
//! nothing of Tauri: what must be shown goes through traits such as
//! [`play::PlayEvents`] and [`reports::ReportEvents`].
//!
//! Library half of the `karamon-launcher` desktop app, its only user besides
//! the `essai` example. Calls block, so the app makes them from a worker
//! thread.
//!
//! ```
//! use std::env;
//! use std::sync::Arc;
//!
//! use karamon_core::config::Config;
//! use karamon_core::shared::file_log::FileLog;
//! use karamon_core::shared::paths::Paths;
//!
//! let paths = Paths::new(env::temp_dir().join("karamon-launcher-example"));
//! let log = Arc::new(FileLog::new(paths.launcher_log()));
//! let config = Config::load(paths.config_file(), log);
//! assert!(config.is_first_run());
//! ```

/// Player accounts: Microsoft sign-in, offline names and skins.
pub mod auth;
/// Backups of the worlds and settings.
pub mod backup;
/// The settings of the player and their first values.
pub mod config;
/// What the launcher shows after a crash of the game.
pub mod crashes;
/// The presence shown on the Discord profile of the player.
pub mod discord;
/// The removal of the former Electron launcher.
pub mod electron_install;
mod integrity;
/// Finding Java on the machine, or installing it.
pub mod java;
/// Preparing, starting and repairing the game.
pub mod minecraft;
/// The mod pack: what is published, installed and known offline.
pub mod modpack;
mod modtoggles;
/// What the play button does, from the click to the end of the game.
pub mod play;
mod potato;
/// Reports of failures, sent to the team with the consent of the player.
pub mod reports;
/// The screenshots taken in the game.
pub mod screenshots;
/// The state of the game server.
pub mod server;
/// What every part of the launcher relies on: files, network, archives, paths.
pub mod shared;
/// The Karamon shop and its payment page.
pub mod shop;
/// The play time of the player.
pub mod stats;
/// What the machine is made of.
pub mod system;
/// The download of a new launcher version.
pub mod updates;
/// The wiki of the server, readable offline once visited.
pub mod wiki;
