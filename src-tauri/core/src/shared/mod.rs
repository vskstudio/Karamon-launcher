/// Unpacking of `tar` and zip archives.
pub mod archive;
pub(crate) mod child_process;
pub(crate) mod client_options;
pub(crate) mod dev_mode;
/// Digests of files and bytes.
pub mod digest;
/// Files of the player, never replaced when they cannot be read.
pub mod durable_file;
/// The version of the Fabric loader.
pub mod fabric_version;
/// The steps and the progress of a long operation.
pub mod feedback;
/// The log of the launcher.
pub mod file_log;
/// Files and folders, with the path in every error.
pub mod files;
pub(crate) mod game_client;
/// The places inside a game folder.
pub mod game_instance;
pub(crate) mod github_pack;
pub(crate) mod graphics_preset;
/// The network client.
pub mod http;
/// The addresses and versions that define Karamon.
pub mod identity;
/// Locks that survive a panic.
pub mod locked;
pub(crate) mod parallel;
/// Where the launcher keeps its files.
pub mod paths;
pub(crate) mod pattern;
/// File names given by the interface, kept inside their folder.
pub mod player_file_name;
/// The pack this launcher was built with.
pub mod profile;
pub(crate) mod remote_zip;
pub(crate) mod safe_remove;
#[cfg(test)]
pub(crate) mod test_launcher;
/// The size of the window for each screen.
pub mod window_size;
/// Reading of zip archives, from the disk or from a server.
pub mod zip;
pub(crate) mod zip_writer;
