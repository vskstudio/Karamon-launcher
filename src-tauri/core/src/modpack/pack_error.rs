use thiserror::Error;

use crate::shared::files::FileError;
use crate::shared::http::HttpError;
use crate::shared::zip::ZipError;

/// Why the pack could not be synchronised, worded for the player.
#[derive(Debug, Error)]
pub enum PackError {
    /// A server could not be reached or a download failed.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// An archive of the pack is damaged.
    #[error(transparent)]
    Zip(#[from] ZipError),
    /// A pack file could not be read or written.
    #[error(transparent)]
    File(#[from] FileError),
    /// A manifest of the pack is not valid JSON.
    #[error("Manifest {name} illisible: {source}")]
    UnreadableManifest {
        /// The name of the manifest.
        name: String,
        /// Where the JSON stops being valid.
        #[source]
        source: serde_json::Error,
    },
    /// The manifest of this name is not a list.
    #[error("Manifest {0} invalide (attendu: tableau)")]
    InvalidManifest(String),
    /// `assets.zip` does not hold this file.
    #[error("Asset manquant dans assets.zip: {0}")]
    MissingAsset(String),
    /// These files could not be downloaded.
    #[error("{} téléchargement(s) échoué(s): {}", .0.len(), .0.join(", "))]
    Downloads(Vec<String>),
    /// The pack server does not answer.
    #[error(
        "Impossible de joindre le serveur du pack ({source}{}). Vérifie ta connexion, ton antivirus ou ton pare-feu.",
        .github.as_ref().map_or_default(|reason| format!(" ; {reason}"))
    )]
    Unreachable {
        /// The failure of the pack server.
        source: HttpError,
        /// Why the GitHub API could not answer either, when it was asked.
        github: Option<String>,
    },
    /// The pack server gives nothing to recognise the version of `mods.zip`.
    #[error("mods.zip indisponible (ETag/Last-Modified manquant)")]
    NoKey,
    /// `mods.zip` holds no mod.
    #[error("mods.zip ne contient aucun .jar")]
    NoJar,
    /// A downloaded file does not have the announced size.
    #[error("{name}: taille {actual} au lieu de {expected}")]
    WrongSize {
        /// The name of the file.
        name: String,
        /// The size received, in bytes.
        actual: u64,
        /// The size announced, in bytes.
        expected: u64,
    },
    /// The file of this name does not match its SHA-1 digest.
    #[error("{0}: empreinte SHA-1 invalide")]
    WrongDigest(String),
    /// The pack was republished during the synchronisation.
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

    pub(crate) fn is_offline(&self) -> bool {
        matches!(
            self,
            Self::Unreachable {
                source: HttpError::Network { .. } | HttpError::Timeout { .. },
                ..
            }
        )
    }

    pub(super) fn range_unsupported(&self) -> bool {
        self.http().is_some_and(HttpError::refuses_ranges)
    }
}
