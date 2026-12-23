use std::fmt;
use std::path::PathBuf;
use std::sync::OnceLock;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use super::safe_storage::{StorageError, StorageKey, keys_of_this_system};
use super::{AccountKind, AuthError, MinecraftProfile};
use crate::shared::durable_file::{JsonFile, UnreadablePolicy};
use crate::shared::files;

/// The Microsoft session, encrypted in `auth.json` with a key of the system.
pub struct TokenStore {
    file: JsonFile,
    keys: OnceLock<Vec<StorageKey>>,
}

impl fmt::Debug for TokenStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenStore")
            .field("file", &self.file)
            .finish_non_exhaustive()
    }
}

struct StoredSession {
    sealed_token: Vec<u8>,
    profile: MinecraftProfile,
}

impl TokenStore {
    /// Opens the store kept at `path`. Neither the file nor the key is read yet.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            file: JsonFile::new(path, UnreadablePolicy::Replace),
            keys: OnceLock::new(),
        }
    }

    pub(super) fn save(
        &mut self,
        refresh_token: &str,
        profile: &MinecraftProfile,
    ) -> Result<(), AuthError> {
        let key = self.keys().first().ok_or(StorageError::Unavailable)?;
        let sealed = STANDARD.encode(key.seal(refresh_token)?);
        self.file.write(&json!({
            "refreshTokenEnc": sealed,
            "profile": profile,
            "savedAt": files::now_ms(),
        }))?;
        Ok(())
    }

    pub(super) fn stored_profile(&mut self) -> Option<MinecraftProfile> {
        self.read().map(|stored| stored.profile)
    }

    pub(super) fn refresh_token(&mut self) -> Option<String> {
        let stored = self.read()?;
        self.keys()
            .iter()
            .find_map(|key| key.open(&stored.sealed_token))
    }

    pub(super) fn clear(&self) -> Result<(), AuthError> {
        Ok(self.file.remove()?)
    }

    fn keys(&self) -> &[StorageKey] {
        if let Some(keys) = self.keys.get() {
            return keys;
        }
        let found = keys_of_this_system();
        if found.is_empty() {
            return &[];
        }
        self.keys.get_or_init(|| found)
    }

    fn read(&mut self) -> Option<StoredSession> {
        let raw = self.file.read().value()?;
        let text = |value: Option<&Value>| {
            value
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let profile = raw.get("profile")?;
        Some(StoredSession {
            sealed_token: STANDARD
                .decode(text(raw.get("refreshTokenEnc"))?)
                .unwrap_or_default(),
            profile: MinecraftProfile {
                id: text(profile.get("id"))?,
                name: text(profile.get("name"))?,
                kind: AccountKind::Microsoft,
            },
        })
    }
}
