use thiserror::Error;

use crate::shared::files::FileError;
use crate::shared::http::HttpError;
use crate::shared::zip::ZipError;

#[derive(Debug, Error)]
pub enum PackError {
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    Zip(#[from] ZipError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error("Manifest {name} illisible: {source}")]
    UnreadableManifest {
        name: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("Manifest {0} invalide (attendu: tableau)")]
    InvalidManifest(String),
    #[error("Asset manquant dans assets.zip: {0}")]
    MissingAsset(String),
    #[error("{} téléchargement(s) échoué(s): {}", .0.len(), .0.join(", "))]
    Downloads(Vec<String>),
    #[error(
        "Impossible de joindre le serveur du pack ({source}{}). Vérifie ta connexion, ton antivirus ou ton pare-feu.",
        .github.as_ref().map_or_default(|reason| format!(" ; {reason}"))
    )]
    Unreachable {
        source: HttpError,
        github: Option<String>,
    },
    #[error("mods.zip indisponible (ETag/Last-Modified manquant)")]
    NoKey,
    #[error("mods.zip ne contient aucun .jar")]
    NoJar,
    #[error("{name}: taille {actual} au lieu de {expected}")]
    WrongSize {
        name: String,
        actual: u64,
        expected: u64,
    },
    #[error("{0}: empreinte SHA-1 invalide")]
    WrongDigest(String),
    #[error(
        "Le pack change en ce moment sur le serveur. Relance la synchronisation dans quelques minutes."
    )]
    Unstable,
}

impl PackError {
    fn http(&self) -> Option<&HttpError> {
        if let Self::Http(cause) | Self::Zip(ZipError::Http(cause)) = self {
            Some(cause)
        } else {
            None
        }
    }

    pub(super) fn pack_changed(&self) -> bool {
        matches!(self.http(), Some(HttpError::Changed(_)))
    }

    pub(super) fn range_unsupported(&self) -> bool {
        self.http().is_some_and(HttpError::refuses_ranges)
    }
}
