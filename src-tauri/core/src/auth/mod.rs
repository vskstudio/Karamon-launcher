mod account_store;
mod auth_error;
mod auth_session;
mod microsoft_auth;
mod minecraft_auth;
pub(crate) mod offline_account;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AccountKind {
    Microsoft,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
    pub kind: AccountKind,
}
