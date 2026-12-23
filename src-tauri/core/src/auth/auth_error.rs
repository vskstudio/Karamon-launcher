use getrandom::Error as RandomError;
use thiserror::Error;

use super::offline_account::NameProblem;
use super::offline_skin::SkinProblem;
use super::safe_storage::StorageError;
use super::xbox_auth::XstsRefusal;
use crate::shared::durable_file::DurableFileError;
use crate::shared::files::FileError;
use crate::shared::http::HttpError;

#[derive(Debug, Error)]
pub enum AuthError {
    #[error(transparent)]
    OfflineName(#[from] NameProblem),
    #[error("Ce pseudo appartient à un compte Minecraft officiel : choisis-en un autre.")]
    NameTaken,
    #[error("Ce compte n’est plus enregistré dans le launcher.")]
    UnknownAccount,
    #[error("Aucun compte connecté, connexion requise")]
    NoActiveAccount,
    #[error("Aucune session stockée, connexion requise")]
    NoStoredSession,
    #[error("Ta connexion Microsoft a expiré, reconnecte-toi pour jouer.")]
    SessionExpired,
    #[error("Microsoft: {0}")]
    MicrosoftRefused(String),
    #[error("Connexion annulée")]
    LoginCancelled,
    #[error("Délai de connexion dépassé (5 min)")]
    LoginTimedOut,
    #[error("Impossible de charger la page Microsoft: {0}")]
    LoginPage(String),
    #[error("État OAuth invalide")]
    WrongState,
    #[error("Code manquant dans la réponse")]
    MissingCode,
    #[error("Microsoft a refusé le code (HTTP {0})")]
    CodeRefused(u16),
    #[error("Microsoft a refusé le rafraîchissement (HTTP {0})")]
    RefreshRefused(u16),
    #[error("Réponse Microsoft invalide (jetons manquants)")]
    InvalidMicrosoftAnswer,
    #[error("Xbox Live a refusé l'authentification (HTTP {0})")]
    XboxRefused(u16),
    #[error("XSTS a échoué (HTTP {0})")]
    XstsFailed(u16),
    #[error(transparent)]
    XstsRefused(#[from] XstsRefusal),
    #[error("Réponse Xbox invalide")]
    InvalidXboxAnswer,
    #[error("Minecraft a refusé l'authentification (HTTP {status}){detail}")]
    MinecraftRefused { status: u16, detail: String },
    #[error("Réponse Minecraft invalide (jeton manquant)")]
    InvalidMinecraftAnswer,
    #[error("Ce compte ne possède pas Minecraft Java Edition.")]
    GameNotOwned,
    #[error("Profil Minecraft introuvable (HTTP {0})")]
    ProfileMissing(u16),
    #[error("Impossible de vérifier que ce compte possède Minecraft Java (HTTP {0})")]
    OwnershipUnknown(u16),
    #[error("Profil Minecraft invalide")]
    InvalidProfile,
    #[error(transparent)]
    Skin(#[from] SkinProblem),
    #[error("nombre aléatoire indisponible : {0}")]
    Random(#[from] RandomError),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error(transparent)]
    Durable(#[from] DurableFileError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error("valeur impossible à écrire : {0}")]
    Encode(#[from] serde_json::Error),
}
