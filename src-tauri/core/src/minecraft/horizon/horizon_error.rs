use std::io;

use thiserror::Error;

use super::horizon_engine::LOCK;
use crate::shared::archive::ArchiveError;
use crate::shared::files::FileError;

/// Why Horizon cannot be installed or started, worded for the player.
#[derive(Debug, Error)]
pub enum HorizonError {
    /// Horizon is not offered to players right now.
    #[error("Horizon n'est pas disponible pour le moment. Joue avec le client Java.")]
    Unavailable,
    /// No Horizon build exists for this system.
    #[error("Aucune version d'Horizon n'est publiée pour ce système.")]
    NoBuild,
    /// The active account is an offline one.
    #[error(
        "Horizon demande un compte Microsoft qui possède Minecraft Java. Un compte hors ligne joue avec le client Java."
    )]
    OfflineAccount,
    /// The active account does not own Minecraft Java Edition.
    #[error(
        "Horizon demande un compte Microsoft qui possède Minecraft Java : ce n'est pas le cas de celui-ci."
    )]
    NotOwned,
    /// The installation lacks this part.
    #[error("Installation d'Horizon incomplète : {0} manque.")]
    Incomplete(&'static str),
    /// The list of game files of the installation cannot be read.
    #[error("Installation d'Horizon incomplète : {} manque.", LOCK)]
    LockFile(#[source] FileError),
    /// The list of game files of the installation is not valid.
    #[error("Installation d'Horizon incomplète : {} manque.", LOCK)]
    Lock(#[source] serde_json::Error),
    /// The Horizon archive could not be unpacked.
    #[error("Extraction d'Horizon impossible : {0}")]
    Unpack(#[from] ArchiveError),
    /// A program of Horizon does not start.
    #[error("{program} ne démarre pas : {source}")]
    Start {
        /// Which program was started.
        program: &'static str,
        /// Why the system refused.
        source: io::Error,
    },
    /// The preparation of the game files failed with this message.
    #[error("Préparation d'Horizon impossible : {0}")]
    Preparation(String),
}
