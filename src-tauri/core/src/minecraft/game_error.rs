use std::sync::Arc;

use thiserror::Error;

use super::horizon::HorizonError;
use crate::auth::AuthError;
use crate::java::JavaError;
use crate::modpack::PackError;
use crate::shared::durable_file::DurableFileError;
use crate::shared::files::FileError;
use crate::shared::http::HttpError;
use crate::shared::zip::ZipError;

/// Why the game could not be installed, repaired or started, worded for the player.
#[derive(Debug, Error)]
pub enum GameError {
    /// This downloaded file is not the expected document.
    #[error("{0} téléchargé invalide ou incomplet")]
    Incomplete(String),
    /// This downloaded file does not match its SHA-1 digest.
    #[error("{0} : empreinte SHA-1 invalide")]
    WrongDigest(String),
    /// Mojang does not list this Minecraft version.
    #[error("Version Minecraft introuvable dans le manifest : {0}")]
    UnknownVersion(String),
    /// The version document does not name the class to start.
    #[error("Version sans mainClass: JSON corrompu")]
    NoMainClass,
    /// The account of this name already plays on this machine.
    #[error(
        "Minecraft est déjà lancé avec {0}. Sa fenêtre peut mettre plusieurs minutes à s'ouvrir la première fois. Pour une deuxième partie, change de compte."
    )]
    AccountInGame(String),
    /// The operation needs a closed game. The text says which one.
    #[error("{0}")]
    GameRunning(&'static str),
    /// The same operation was already running, and it failed.
    #[error(transparent)]
    Joined(Arc<Self>),
    /// The pack could not be synchronised during a launch.
    #[error(transparent)]
    PackSync(Box<Self>),
    /// The account cannot play.
    #[error(transparent)]
    Auth(#[from] AuthError),
    /// No suitable Java is available.
    #[error(transparent)]
    Java(#[from] JavaError),
    /// Horizon cannot be installed or started.
    #[error(transparent)]
    Horizon(#[from] HorizonError),
    /// The pack could not be synchronised.
    #[error(transparent)]
    Pack(#[from] PackError),
    /// A server could not be reached or a download failed.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// A game file could not be read or written.
    #[error(transparent)]
    File(#[from] FileError),
    /// A settings file of the game could not be rewritten safely.
    #[error(transparent)]
    Durable(#[from] DurableFileError),
    /// An archive is damaged.
    #[error(transparent)]
    Zip(#[from] ZipError),
}

impl GameError {
    pub(crate) fn is_pack_sync(&self) -> bool {
        if let Self::Joined(cause) = self {
            return cause.is_pack_sync();
        }
        matches!(self, Self::PackSync(_))
    }

    pub(crate) fn is_already_in_game(&self) -> bool {
        matches!(self, Self::AccountInGame(_))
    }

    pub(crate) fn is_horizon_account_refusal(&self) -> bool {
        matches!(
            self,
            Self::Horizon(HorizonError::OfflineAccount | HorizonError::NotOwned)
        )
    }
}
