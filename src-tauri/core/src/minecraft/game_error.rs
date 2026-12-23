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

#[derive(Debug, Error)]
pub enum GameError {
    #[error("{0} téléchargé invalide ou incomplet")]
    Incomplete(String),
    #[error("{0} : empreinte SHA-1 invalide")]
    WrongDigest(String),
    #[error("Version Minecraft introuvable dans le manifest : {0}")]
    UnknownVersion(String),
    #[error("Version sans mainClass: JSON corrompu")]
    NoMainClass,
    #[error(
        "Minecraft est déjà lancé avec {0}. Sa fenêtre peut mettre plusieurs minutes à s'ouvrir la première fois. Pour une deuxième partie, change de compte."
    )]
    AccountInGame(String),
    #[error("{0}")]
    GameRunning(&'static str),
    #[error(transparent)]
    Joined(Arc<Self>),
    #[error(transparent)]
    PackSync(Box<Self>),
    #[error(transparent)]
    Auth(#[from] AuthError),
    #[error(transparent)]
    Java(#[from] JavaError),
    #[error(transparent)]
    Horizon(#[from] HorizonError),
    #[error(transparent)]
    Pack(#[from] PackError),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Durable(#[from] DurableFileError),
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
