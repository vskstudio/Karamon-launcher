mod account_store;
mod auth_error;
mod auth_session;
mod microsoft_auth;
mod minecraft_auth;
pub(crate) mod offline_account;
/// Skins of offline accounts, saved where the Karamon mod reads them.
pub mod offline_skin;
mod safe_storage;
mod skin_lookup;
mod token_store;
mod xbox_auth;

pub use account_store::AccountStore;
pub use auth_error::AuthError;
pub(crate) use auth_session::ActiveSession;
pub use auth_session::{Accounts, AuthSession};
pub use microsoft_auth::LoginAttempt;
pub use offline_account::{NameProblem, NameStatus};
pub use skin_lookup::SkinLookup;
pub use token_store::TokenStore;
pub use xbox_auth::XstsRefusal;

use serde::{Deserialize, Serialize};

/// How the player proved who they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    /// A Microsoft account that owns the game.
    Microsoft,
    /// A name chosen in the launcher, without any proof.
    Offline,
}

/// A player as Minecraft knows them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftProfile {
    /// The player UUID, as text.
    pub id: String,
    /// The name shown in the game.
    pub name: String,
    /// How this account signs in.
    pub kind: AccountKind,
}
