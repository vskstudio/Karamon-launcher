use std::path::{Path, PathBuf};

use jiff::Timestamp;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use thiserror::Error;

use super::files::{self, FileError};

/// Why a file of the player could not be rewritten without risk.
#[derive(Debug, Error)]
pub enum DurableFileError {
    /// The current file cannot be read, so it is left as it is.
    #[error("{name} illisible, laissé tel quel ({reason})")]
    Unreadable {
        /// The name of the file.
        name: String,
        /// Why it cannot be read.
        reason: String,
    },
    /// The file could not be written.
    #[error(transparent)]
    File(#[from] FileError),
    /// The value could not be turned into JSON.
    #[error("valeur impossible à écrire : {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum FileState<T> {
    Missing,
    Read(T),
    Unreadable {
        cause: UnreadableCause,
        reason: String,
    },
}

impl<T> FileState<T> {
    pub(crate) fn value(self) -> Option<T> {
        match self {
            Self::Read(value) => Some(value),
            Self::Missing | Self::Unreadable { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnreadableCause {
    Io,
    Content,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum UnreadablePolicy {
    Replace,
    SetAside,
    Refuse,
}

#[derive(Debug)]
pub(crate) struct JsonFile {
    path: PathBuf,
    policy: UnreadablePolicy,
    indented: bool,
    unreadable_seen: Option<String>,
}

pub(crate) const NOT_AN_OBJECT: &str = "le contenu n’est pas un objet JSON";

impl JsonFile {
    pub(crate) fn new(path: impl Into<PathBuf>, policy: UnreadablePolicy) -> Self {
        Self {
            path: path.into(),
            policy,
            indented: true,
            unreadable_seen: None,
        }
    }

    #[must_use]
    pub(crate) fn compact(mut self) -> Self {
        self.indented = false;
        self
    }

    pub(crate) fn path(&self) -> &Path {
        &self.path
    }

    pub(crate) fn read(&mut self) -> FileState<Value> {
        let state = self.read_from_disk();
        self.unreadable_seen = match &state {
            FileState::Unreadable { reason, .. } => Some(reason.clone()),
            FileState::Missing | FileState::Read(_) => None,
        };
        state
    }

    pub(crate) fn read_object(&mut self) -> FileState<Map<String, Value>> {
        match self.read() {
            FileState::Read(Value::Object(object)) => FileState::Read(object),
            FileState::Read(_) => {
                self.unreadable_seen = Some(NOT_AN_OBJECT.to_owned());
                FileState::Unreadable {
                    cause: UnreadableCause::Content,
                    reason: NOT_AN_OBJECT.to_owned(),
                }
            }
            FileState::Missing => FileState::Missing,
            FileState::Unreadable { cause, reason } => FileState::Unreadable { cause, reason },
        }
    }

    pub(crate) fn write(&mut self, value: &Value) -> Result<Option<PathBuf>, DurableFileError> {
        let encoded = if self.indented {
            serde_json::to_vec_pretty(value)?
        } else {
            serde_json::to_vec(value)?
        };
        let kept = self.make_way_for_write()?;
        files::write_atomic(&self.path, &encoded)?;
        self.unreadable_seen = None;
        Ok(kept)
    }

    pub(crate) fn remove(&self) -> Result<(), FileError> {
        files::remove_file(&self.path)
    }

    fn read_from_disk(&self) -> FileState<Value> {
        let bytes = match files::read(&self.path) {
            Ok(bytes) => bytes,
            Err(cause) if cause.is_missing() => return FileState::Missing,
            Err(cause) => {
                return FileState::Unreadable {
                    cause: UnreadableCause::Io,
                    reason: cause.to_string(),
                };
            }
        };
        let text = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
        match serde_json::from_slice(text) {
            Ok(value) => FileState::Read(value),
            Err(cause) => FileState::Unreadable {
                cause: UnreadableCause::Content,
                reason: cause.to_string(),
            },
        }
    }

    fn unreadable(&self, reason: String) -> DurableFileError {
        DurableFileError::Unreadable {
            name: files::file_name(&self.path),
            reason,
        }
    }

    fn make_way_for_write(&self) -> Result<Option<PathBuf>, DurableFileError> {
        if self.policy == UnreadablePolicy::Replace {
            return Ok(None);
        }
        let reason = match self.read_from_disk() {
            FileState::Missing => return Ok(None),
            FileState::Unreadable {
                cause: UnreadableCause::Io,
                reason,
            } => return Err(self.unreadable(reason)),
            FileState::Unreadable { reason, .. } => Some(reason),
            FileState::Read(_) => self.unreadable_seen.clone(),
        };
        let Some(reason) = reason else {
            return Ok(None);
        };
        if self.policy == UnreadablePolicy::Refuse {
            return Err(self.unreadable(reason));
        }
        let stamp = Timestamp::now().strftime("%Y-%m-%dT%H-%M-%S-%3fZ");
        let aside = files::with_suffix(&self.path, &format!(".illisible-{stamp}"));
        files::rename(&self.path, &aside)?;
        Ok(Some(aside))
    }
}

pub(crate) fn decode<T: DeserializeOwned>(state: FileState<Value>) -> Option<T> {
    state
        .value()
        .and_then(|value| serde_json::from_value(value).ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fs;

    #[test]
    fn an_unreadable_file_is_set_aside_before_the_first_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{\"theme\": ").unwrap();
        let mut file = JsonFile::new(&path, UnreadablePolicy::SetAside);
        assert!(matches!(
            file.read_object(),
            FileState::Unreadable {
                cause: UnreadableCause::Content,
                ..
            }
        ));
        let kept = file.write(&json!({"a": 1})).unwrap().unwrap();
        assert_eq!(fs::read_to_string(kept).unwrap(), "{\"theme\": ");
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\n  \"a\": 1\n}");
        assert_eq!(file.write(&json!({})).unwrap(), None);
    }

    #[test]
    fn a_file_that_must_not_be_lost_refuses_the_write() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("accounts.json");
        fs::write(&path, "[1]").unwrap();
        let mut file = JsonFile::new(&path, UnreadablePolicy::Refuse);
        assert!(file.read_object().value().is_none());
        assert!(matches!(
            file.write(&json!({})),
            Err(DurableFileError::Unreadable { .. })
        ));
        assert_eq!(fs::read_to_string(&path).unwrap(), "[1]");
    }

    #[test]
    fn a_byte_order_mark_is_ignored_and_key_order_is_kept() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "\u{feff}{\"z\":1,\"a\":2}").unwrap();
        let mut file = JsonFile::new(&path, UnreadablePolicy::SetAside).compact();
        let value = file.read().value().unwrap();
        file.write(&value).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "{\"z\":1,\"a\":2}");
    }
}
