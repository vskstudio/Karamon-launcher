use std::fmt;
use std::sync::{Arc, Mutex};

use serde::Serialize;

use super::account_store::{AccountStore, Active};
use super::microsoft_auth::{LoginAttempt, MicrosoftAuth, MicrosoftToken};
use super::offline_account::{NameStatus, OFFLINE_ACCESS_TOKEN, name_status, require_valid_name};
use super::token_store::TokenStore;
use super::{AccountKind, AuthError, MinecraftProfile, minecraft_auth, xbox_auth};
use crate::shared::files::now_ms;
use crate::shared::http::HttpClient;
use crate::shared::locked::locked;

const REFRESH_LEEWAY_MS: u64 = 60_000;

/// The accounts known to the launcher, as the interface lists them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Accounts {
    /// The account the next game starts with, if one is chosen.
    pub active: Option<MinecraftProfile>,
    pub(crate) accounts: Vec<MinecraftProfile>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UserType {
    Msa,
    Legacy,
}

impl UserType {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::Msa => "msa",
            Self::Legacy => "legacy",
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct ActiveSession {
    pub(crate) profile: MinecraftProfile,
    pub(crate) access_token: String,
    pub(crate) user_type: UserType,
    expires_at_ms: u64,
}

impl fmt::Debug for ActiveSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ActiveSession")
            .field("profile", &self.profile)
            .field("user_type", &self.user_type)
            .finish_non_exhaustive()
    }
}

/// Signs players in and out, and remembers which account plays.
#[derive(Debug)]
pub struct AuthSession {
    http: Arc<HttpClient>,
    store: Mutex<TokenStore>,
    accounts: Mutex<AccountStore>,
    current: Mutex<Option<ActiveSession>>,
}

impl AuthSession {
    /// Builds a session on the stored tokens and accounts. Nothing is read yet.
    pub fn new(http: Arc<HttpClient>, store: TokenStore, accounts: AccountStore) -> Self {
        Self {
            http,
            store: Mutex::new(store),
            accounts: Mutex::new(accounts),
            current: Mutex::new(None),
        }
    }

    /// Says whether an offline name is free, taken by an official account, or unverified.
    pub fn check_name(&self, name: &str) -> NameStatus {
        name_status(name, &self.http)
    }

    /// Reads the known accounts and the active one.
    pub fn state(&self) -> Accounts {
        let microsoft = self.microsoft_profile();
        let saved = locked(&self.accounts).load();
        let active = match saved.active {
            Active::Microsoft => microsoft.clone(),
            Active::Offline(id) => saved
                .offline
                .iter()
                .find(|account| account.id == id)
                .cloned(),
            Active::Nobody => None,
        };
        Accounts {
            active,
            accounts: microsoft.into_iter().chain(saved.offline).collect(),
        }
    }

    /// Signs in with Microsoft and makes that account the active one.
    ///
    /// `browse` shows the page of the attempt and returns the authorization code.
    ///
    /// # Errors
    ///
    /// Returns the error of `browse`, or the [`AuthError`] of the step that failed:
    /// random bytes, Microsoft, Xbox Live, XSTS, Minecraft, or saving the session.
    pub fn login<E: From<AuthError>>(
        &self,
        browse: impl FnOnce(&LoginAttempt) -> Result<String, E>,
    ) -> Result<MinecraftProfile, E> {
        let code = browse(&LoginAttempt::new()?)?;
        Ok(self.redeem(&code)?)
    }

    fn redeem(&self, code: &str) -> Result<MinecraftProfile, AuthError> {
        let token = MicrosoftAuth::new(&self.http).exchange(code)?;
        let session = self.complete(&token)?;
        locked(&self.accounts).set_active(Active::Microsoft)?;
        Ok(session.profile)
    }

    /// Adds an offline account and makes it the active one.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::OfflineName`] for a name that breaks the rules,
    /// [`AuthError::NameTaken`] for the name of an official account, and
    /// [`AuthError::Durable`] when the accounts cannot be saved.
    pub fn login_offline(&self, name: &str) -> Result<MinecraftProfile, AuthError> {
        require_valid_name(name)?;
        if name_status(name, &self.http) == NameStatus::Taken {
            return Err(AuthError::NameTaken);
        }
        locked(&self.accounts).add_offline(name)
    }

    /// Makes a saved account the active one.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::UnknownAccount`] when no saved account has this id, and
    /// [`AuthError::Durable`] when the choice cannot be saved.
    pub fn switch_to(&self, account_id: &str) -> Result<Accounts, AuthError> {
        let known = self.state().accounts;
        let target = known
            .into_iter()
            .find(|account| account.id == account_id)
            .ok_or(AuthError::UnknownAccount)?;
        let active = match target.kind {
            AccountKind::Microsoft => Active::Microsoft,
            AccountKind::Offline => Active::Offline(target.id),
        };
        locked(&self.accounts).set_active(active)?;
        Ok(self.state())
    }

    pub(crate) fn active_session(&self) -> Result<ActiveSession, AuthError> {
        let profile = self.state().active.ok_or(AuthError::NoActiveAccount)?;
        if profile.kind == AccountKind::Offline {
            return Ok(ActiveSession {
                profile,
                access_token: OFFLINE_ACCESS_TOKEN.to_owned(),
                user_type: UserType::Legacy,
                expires_at_ms: u64::MAX,
            });
        }
        let still_valid_at = now_ms().saturating_add(REFRESH_LEEWAY_MS);
        let current = locked(&self.current).clone();
        match current.filter(|session| session.expires_at_ms > still_valid_at) {
            Some(session) => Ok(session),
            None => self.refresh(),
        }
    }

    pub(crate) fn owns_java_edition(&self, session: &ActiveSession) -> Result<bool, AuthError> {
        if session.profile.kind == AccountKind::Offline {
            return Ok(false);
        }
        minecraft_auth::owns_java_edition(&self.http, &session.access_token)
    }

    /// Forgets the active account and returns the accounts left.
    ///
    /// # Errors
    ///
    /// Returns [`AuthError::Durable`] or [`AuthError::File`] when the account
    /// cannot be erased from the disk.
    pub fn logout(&self) -> Result<Accounts, AuthError> {
        if let Some(active) = self.state().active {
            match active.kind {
                AccountKind::Offline => locked(&self.accounts).remove_offline(&active.id)?,
                AccountKind::Microsoft => self.forget_microsoft()?,
            }
        }
        Ok(self.state())
    }

    fn microsoft_profile(&self) -> Option<MinecraftProfile> {
        let current = locked(&self.current)
            .as_ref()
            .map(|session| session.profile.clone());
        current.or_else(|| locked(&self.store).stored_profile())
    }

    fn refresh(&self) -> Result<ActiveSession, AuthError> {
        let (profile, refresh_token) = {
            let mut store = locked(&self.store);
            let profile = store.stored_profile().ok_or(AuthError::NoStoredSession)?;
            (
                profile,
                store.refresh_token().ok_or(AuthError::NoStoredSession)?,
            )
        };
        let token = match MicrosoftAuth::new(&self.http).refresh(&refresh_token) {
            Err(AuthError::SessionExpired) => {
                self.forget_microsoft()?;
                return Err(AuthError::SessionExpired);
            }
            answer => answer?,
        };
        locked(&self.store).save(&token.refresh, &profile)?;
        self.complete(&token)
    }

    fn forget_microsoft(&self) -> Result<(), AuthError> {
        locked(&self.store).clear()?;
        *locked(&self.current) = None;
        let mut accounts = locked(&self.accounts);
        if accounts.load().active == Active::Microsoft {
            accounts.set_active(Active::Nobody)?;
        }
        Ok(())
    }

    fn complete(&self, token: &MicrosoftToken) -> Result<ActiveSession, AuthError> {
        let xbox = xbox_auth::authenticate(&self.http, &token.access)?;
        let minecraft = minecraft_auth::login(&self.http, &xbox)?;
        let profile = minecraft_auth::fetch_profile(&self.http, &minecraft.access)?;
        locked(&self.store).save(&token.refresh, &profile)?;
        let session = ActiveSession {
            profile,
            access_token: minecraft.access,
            user_type: UserType::Msa,
            expires_at_ms: minecraft.expires_at_ms,
        };
        *locked(&self.current) = Some(session.clone());
        Ok(session)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::*;

    fn session_in(dir: &Path) -> AuthSession {
        AuthSession::new(
            Arc::new(HttpClient::for_local_tests()),
            TokenStore::new(dir.join("auth.json")),
            AccountStore::new(dir.join("accounts.json")),
        )
    }

    fn microsoft() -> MinecraftProfile {
        MinecraftProfile {
            id: "069a79f444e94726a5befca90e38aaf5".to_owned(),
            name: "Licence".to_owned(),
            kind: AccountKind::Microsoft,
        }
    }

    #[test]
    fn nobody_is_connected_at_first() {
        let dir = tempfile::tempdir().unwrap();
        let auth = session_in(dir.path());
        assert_eq!(auth.state().active, None);
        assert!(matches!(
            auth.active_session(),
            Err(AuthError::NoActiveAccount)
        ));
    }

    #[test]
    fn an_account_file_of_the_electron_launcher_is_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("accounts.json"),
            r#"{"active":"b50ad385-829d-3141-a216-7e7d7539ba7f","offline":[{"id":"faux","name":"Notch"},{"name":"a b"}]}"#,
        )
        .unwrap();
        let session = session_in(dir.path()).active_session().unwrap();
        assert_eq!(session.profile.name, "Notch");
        assert_eq!(session.access_token, "0");
        assert_eq!(session.user_type.name(), "legacy");
    }

    #[test]
    fn accounts_live_side_by_side_and_leave_one_by_one() {
        let dir = tempfile::tempdir().unwrap();
        let auth = session_in(dir.path());
        locked(&auth.store).save("jeton", &microsoft()).unwrap();
        let offline = locked(&auth.accounts).add_offline("Joueur").unwrap();
        assert_eq!(auth.state().active, Some(offline.clone()));
        assert_eq!(auth.state().accounts, [microsoft(), offline.clone()]);

        assert_eq!(
            auth.switch_to(&microsoft().id).unwrap().active,
            Some(microsoft())
        );
        assert!(matches!(
            auth.switch_to("inconnu"),
            Err(AuthError::UnknownAccount)
        ));
        let left = auth.logout().unwrap();
        assert_eq!((left.active, left.accounts), (None, vec![offline]));
        assert!(!dir.path().join("auth.json").exists());
    }

    #[test]
    fn the_token_is_sealed_on_disk_and_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let auth = session_in(dir.path());
        locked(&auth.store)
            .save("jeton-secret", &microsoft())
            .unwrap();
        let written = fs::read_to_string(dir.path().join("auth.json")).unwrap();
        assert!(!written.contains("jeton-secret"));
        assert_eq!(
            TokenStore::new(dir.path().join("auth.json"))
                .refresh_token()
                .as_deref(),
            Some("jeton-secret")
        );
    }
}
