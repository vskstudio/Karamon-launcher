use std::io;

use thiserror::Error;

use super::horizon_engine::LOCK;
use crate::shared::archive::ArchiveError;
use crate::shared::files::FileError;

#[derive(Debug, Error)]
pub enum HorizonError {
    #[error("Horizon n'est pas disponible pour le moment. Joue avec le client Java.")]
    Unavailable,
    #[error("Aucune version d'Horizon n'est publiée pour ce système.")]
    NoBuild,
    #[error(
        "Horizon demande un compte Microsoft qui possède Minecraft Java. Un compte hors ligne joue avec le client Java."
    )]
    OfflineAccount,
    #[error(
        "Horizon demande un compte Microsoft qui possède Minecraft Java : ce n'est pas le cas de celui-ci."
    )]
    NotOwned,
    #[error("Installation d'Horizon incomplète : {0} manque.")]
    Incomplete(&'static str),
    #[error("Installation d'Horizon incomplète : {} manque.", LOCK)]
    LockFile(#[source] FileError),
    #[error("Installation d'Horizon incomplète : {} manque.", LOCK)]
    Lock(#[source] serde_json::Error),
    #[error("Extraction d'Horizon impossible : {0}")]
    Unpack(#[from] ArchiveError),
    #[error("{program} ne démarre pas : {source}")]
    Start {
        program: &'static str,
        source: io::Error,
    },
    #[error("Préparation d'Horizon impossible : {0}")]
    Preparation(String),
}
