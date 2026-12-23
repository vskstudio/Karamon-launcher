use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use super::GameError;
use crate::shared::digest::{Checksum, sha1_hex};
use crate::shared::files;

pub(super) fn sha1_matches(text: &str, expected: &str) -> bool {
    Checksum::sha1(expected).is_none_or(|checksum| checksum.accepts(&sha1_hex(text.as_bytes())))
}

pub(super) fn cached_json<T: DeserializeOwned>(
    file: &Path,
    check: impl Fn(&Map<String, Value>, &str) -> bool,
    fetch: impl FnOnce() -> Result<String, GameError>,
) -> Result<T, GameError> {
    let parse = |text: &str| {
        let json: Map<String, Value> = serde_json::from_str(text).ok()?;
        if !check(&json, text) {
            return None;
        }
        serde_json::from_value(Value::Object(json)).ok()
    };
    if let Some(cached) = files::read_text(file).ok().and_then(|text| parse(&text)) {
        return Ok(cached);
    }
    let text = fetch()?;
    let parsed = parse(&text).ok_or_else(|| GameError::Incomplete(files::file_name(file)))?;
    files::write_atomic(file, text.as_bytes())?;
    Ok(parsed)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn read(file: &Path, fetched: &str) -> Result<Value, GameError> {
        cached_json(
            file,
            |json, _| json.contains_key("id"),
            || Ok(fetched.to_owned()),
        )
    }

    #[test]
    fn a_damaged_cached_file_is_fetched_again() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("v").join("v.json");
        assert_eq!(read(&file, r#"{"id":1}"#).unwrap()["id"], 1);
        assert_eq!(read(&file, r#"{"id":2}"#).unwrap()["id"], 1);
        fs::write(&file, r#"{"id":"#).unwrap();
        assert_eq!(read(&file, r#"{"id":3}"#).unwrap()["id"], 3);
        assert_eq!(fs::read_to_string(&file).unwrap(), r#"{"id":3}"#);
    }

    #[test]
    fn an_incomplete_download_is_never_kept() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("v.json");
        let refused = read(&file, r#"{"autre":1}"#).unwrap_err();
        assert_eq!(
            refused.to_string(),
            "v.json téléchargé invalide ou incomplet"
        );
        assert!(!file.exists());
    }

    #[test]
    fn the_digest_is_compared_without_case() {
        assert!(sha1_matches(
            "abc",
            "A9993E364706816ABA3E25717850C26C9CD0D89D"
        ));
        assert!(sha1_matches("abc", ""));
        assert!(!sha1_matches(
            "abd",
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        ));
    }
}
