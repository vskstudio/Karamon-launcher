use getrandom::Error as RandomError;
use thiserror::Error;

use super::offline_account::NameProblem;
use super::offline_skin::SkinProblem;
use super::safe_storage::StorageError;
use super::xbox_auth::XstsRefusal;
use crate::shared::durable_file::DurableFileError;
use crate::shared::files::FileError;
use crate::shared::http::HttpError;

/// Why a sign-in, an account change or a skin change failed, worded for the player.
#[derive(Debug, Error)]
pub enum AuthError {
    /// The offline name breaks the naming rules.
    #[error(transparent)]
    OfflineName(#[from] NameProblem),
    /// The offline name belongs to an official Minecraft account.
    #[error("Ce pseudo appartient à un compte Minecraft officiel : choisis-en un autre.")]
    NameTaken,
    /// No saved account has the asked id.
    #[error("Ce compte n’est plus enregistré dans le launcher.")]
    UnknownAccount,
    /// Nobody is signed in.
    #[error("Aucun compte connecté, connexion requise")]
    NoActiveAccount,
    /// No Microsoft session is stored on this machine.
    #[error("Aucune session stockée, connexion requise")]
    NoStoredSession,
    /// Microsoft refused to renew the stored session: the player must sign in again.
    #[error("Ta connexion Microsoft a expiré, reconnecte-toi pour jouer.")]
    SessionExpired,
    /// Microsoft ended the sign-in with this message.
    #[error("Microsoft: {0}")]
    MicrosoftRefused(String),
    /// The player closed the sign-in window.
    #[error("Connexion annulée")]
    LoginCancelled,
    /// The player did not finish signing in within five minutes.
    #[error("Délai de connexion dépassé (5 min)")]
    LoginTimedOut,
    /// The answer does not carry the `state` value of this attempt.
    #[error("État OAuth invalide")]
    WrongState,
    /// The answer carries no authorization code.
    #[error("Code manquant dans la réponse")]
    MissingCode,
    /// Microsoft refused the authorization code, with this HTTP status.
    #[error("Microsoft a refusé le code (HTTP {0})")]
    CodeRefused(u16),
    /// Microsoft refused the refresh token, with this HTTP status.
    #[error("Microsoft a refusé le rafraîchissement (HTTP {0})")]
    RefreshRefused(u16),
    /// Microsoft answered without the expected tokens.
    #[error("Réponse Microsoft invalide (jetons manquants)")]
    InvalidMicrosoftAnswer,
    /// Xbox Live refused the Microsoft token, with this HTTP status.
    #[error("Xbox Live a refusé l'authentification (HTTP {0})")]
    XboxRefused(u16),
    /// XSTS failed without explaining itself, with this HTTP status.
    #[error("XSTS a échoué (HTTP {0})")]
    XstsFailed(u16),
    /// XSTS refused the account and said why.
    #[error(transparent)]
    XstsRefused(#[from] XstsRefusal),
    /// Xbox Live or XSTS answered without the expected token.
    #[error("Réponse Xbox invalide")]
    InvalidXboxAnswer,
    /// Minecraft services refused the XSTS token.
    #[error("Minecraft a refusé l'authentification (HTTP {status}){detail}")]
    MinecraftRefused {
        /// The HTTP status of the refusal.
        status: u16,
        /// The explanation of the service, ready to follow the status, or nothing.
        detail: String,
    },
    /// Minecraft services answered without an access token.
    #[error("Réponse Minecraft invalide (jeton manquant)")]
    InvalidMinecraftAnswer,
    /// The account does not own Minecraft Java Edition.
    #[error("Ce compte ne possède pas Minecraft Java Edition.")]
    GameNotOwned,
    /// The account has no Minecraft profile, with this HTTP status.
    #[error("Profil Minecraft introuvable (HTTP {0})")]
    ProfileMissing(u16),
    /// The ownership check failed, with this HTTP status, so nothing is concluded.
    #[error("Impossible de vérifier que ce compte possède Minecraft Java (HTTP {0})")]
    OwnershipUnknown(u16),
    /// The Minecraft profile lacks an id or a name.
    #[error("Profil Minecraft invalide")]
    InvalidProfile,
    /// The skin was refused before it was saved.
    #[error(transparent)]
    Skin(#[from] SkinProblem),
    /// The system gave no random bytes for the sign-in attempt.
    #[error("nombre aléatoire indisponible : {0}")]
    Random(#[from] RandomError),
    /// A service could not be reached or answered with an unexpected status.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// The stored session could not be encrypted or decrypted.
    #[error(transparent)]
    Storage(#[from] StorageError),
    /// An account file could not be rewritten safely.
    #[error(transparent)]
    Durable(#[from] DurableFileError),
    /// A skin file could not be read or written.
    #[error(transparent)]
    File(#[from] FileError),
    /// A value could not be turned into JSON.
    #[error("valeur impossible à écrire : {0}")]
    Encode(#[from] serde_json::Error),
}
