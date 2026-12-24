use std::path::PathBuf;

use serde_json::{Map, Value, json};

use super::offline_account::{is_valid_name, offline_uuid};
use super::{AccountKind, AuthError, MinecraftProfile};
use crate::shared::durable_file::{
    DurableFileError, FileState, JsonFile, UnreadableCause, UnreadablePolicy,
};
use crate::shared::files;

const MICROSOFT_ACTIVE: &str = "microsoft";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Active {
    Microsoft,
    Offline(String),
    Nobody,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct SavedAccounts {
    pub(super) active: Active,
    pub(super) offline: Vec<MinecraftProfile>,
}

/// The saved offline accounts and the choice of the active one, in `accounts.json`.
#[derive(Debug)]
pub struct AccountStore {
    file: JsonFile,
}

impl AccountStore {
    /// Opens the store kept at `path`. Nothing is read before the first use.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            file: JsonFile::new(path, UnreadablePolicy::SetAside),
        }
    }

    pub(super) fn load(&mut self) -> SavedAccounts {
        self.file
            .read()
            .value()
            .map_or_else(SavedAccounts::none, |raw| SavedAccounts::parse(&raw))
    }

    pub(super) fn set_active(&mut self, active: Active) -> Result<(), AuthError> {
        let saved = self.load_for_update()?;
        self.write(&SavedAccounts { active, ..saved })
    }

    pub(super) fn add_offline(&mut self, name: &str) -> Result<MinecraftProfile, AuthError> {
        let profile = offline_profile(name);
        let mut saved = self.load_for_update()?;
        saved.offline.retain(|known| known.id != profile.id);
        saved.offline.push(profile.clone());
        saved.active = Active::Offline(profile.id.clone());
        self.write(&saved)?;
        Ok(profile)
    }

    pub(super) fn remove_offline(&mut self, id: &str) -> Result<(), AuthError> {
        let mut saved = self.load_for_update()?;
        saved.offline.retain(|known| known.id != id);
        if saved.active == Active::Offline(id.to_owned()) {
            saved.active = Active::Nobody;
        }
        self.write(&saved)
    }

    fn load_for_update(&mut self) -> Result<SavedAccounts, AuthError> {
        match self.file.read() {
            FileState::Read(raw) => Ok(SavedAccounts::parse(&raw)),
            FileState::Unreadable {
                cause: UnreadableCause::Io,
                reason,
            } => Err(DurableFileError::Unreadable {
                name: files::file_name(self.file.path()),
                reason,
            }
            .into()),
            FileState::Missing | FileState::Unreadable { .. } => Ok(SavedAccounts::none()),
        }
    }

    fn write(&mut self, saved: &SavedAccounts) -> Result<(), AuthError> {
        let offline: Vec<Value> = saved
            .offline
            .iter()
            .map(|account| json!({ "id": account.id, "name": account.name }))
            .collect();
        let active = match &saved.active {
            Active::Microsoft => json!(MICROSOFT_ACTIVE),
            Active::Offline(id) => json!(id),
            Active::Nobody => Value::Null,
        };
        self.file
            .write(&json!({ "active": active, "offline": offline }))?;
        Ok(())
    }
}

impl SavedAccounts {
    fn none() -> Self {
        Self {
            active: Active::Microsoft,
            offline: Vec::new(),
        }
    }

    fn parse(raw: &Value) -> Self {
        let nothing = Map::new();
        let data = raw.as_object().unwrap_or(&nothing);
        let offline = data
            .get("offline")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|account| account.get("name").and_then(Value::as_str))
            .filter(|name| is_valid_name(name))
            .map(offline_profile)
            .collect();
        let active = match data.get("active").and_then(Value::as_str) {
            Some(MICROSOFT_ACTIVE) => Active::Microsoft,
            Some(id) => Active::Offline(id.to_owned()),
            None => Active::Nobody,
        };
        Self { active, offline }
    }
}

fn offline_profile(name: &str) -> MinecraftProfile {
    MinecraftProfile {
        id: offline_uuid(name),
        name: name.to_owned(),
        kind: AccountKind::Offline,
    }
}
