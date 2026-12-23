use std::path::{Path, PathBuf};

use chrono::{SecondsFormat, Utc};
use serde_json::{Map, Value, json};

use crate::shared::durable_file::{
    DurableFileError, FileState, JsonFile, NOT_AN_OBJECT, UnreadablePolicy,
};
use crate::shared::files;
use crate::shared::identity::DEFAULT_MEMORY_MB;

const PROFILE_FILE: &str = "launcher_profiles.json";
const PROFILE_FILE_VERSION: u32 = 3;
const BASE_JVM_FLAGS: &str = "-Xms512m -XX:+UseG1GC -XX:MaxGCPauseMillis=50";

#[derive(Debug, Clone, Copy)]
pub(crate) struct ProfileSpec<'run> {
    pub(crate) name: &'run str,
    pub(crate) version_id: &'run str,
    pub(crate) game_dir: &'run Path,
    pub(crate) memory_mb: u64,
    pub(crate) jvm_args: &'run str,
}

#[derive(Debug)]
pub(crate) struct LauncherProfile {
    dir: PathBuf,
}

impl LauncherProfile {
    pub(crate) fn new(official_dir: impl Into<PathBuf>) -> Self {
        Self {
            dir: official_dir.into(),
        }
    }

    pub(crate) fn ensure(&self, spec: ProfileSpec<'_>) -> Result<(), DurableFileError> {
        let path = self.dir.join(PROFILE_FILE);
        let unreadable = |reason: String| DurableFileError::Unreadable {
            name: files::file_name(&path),
            reason,
        };
        let mut file = JsonFile::new(&path, UnreadablePolicy::Refuse);
        let mut data = match file.read_object() {
            FileState::Read(data) => data,
            FileState::Missing => Map::from_iter([
                ("profiles".to_owned(), json!({})),
                ("settings".to_owned(), json!({})),
                ("version".to_owned(), json!(PROFILE_FILE_VERSION)),
            ]),
            FileState::Unreadable { reason, .. } => return Err(unreadable(reason)),
        };
        let Value::Object(profiles) = data.entry("profiles").or_insert_with(|| json!({})) else {
            return Err(unreadable(NOT_AN_OBJECT.to_owned()));
        };
        self.update(profiles, spec);
        file.write(&Value::Object(data))?;
        Ok(())
    }

    fn update(&self, profiles: &mut Map<String, Value>, spec: ProfileSpec<'_>) {
        let now = Utc::now().to_rfc3339_opts(SecondsFormat::Millis, true);
        let key = profiles
            .iter()
            .find(|(key, profile)| {
                *key == spec.name || profile.get("name").and_then(Value::as_str) == Some(spec.name)
            })
            .map_or_else(|| spec.name.to_owned(), |(key, _)| key.clone());
        let mut profile = match profiles.get(&key) {
            Some(Value::Object(known)) => known.clone(),
            _ => Map::from_iter([
                ("created".to_owned(), json!(now)),
                ("icon".to_owned(), json!("Grass")),
                ("name".to_owned(), json!(spec.name)),
                ("type".to_owned(), json!("custom")),
            ]),
        };
        profile.insert(
            "javaArgs".to_owned(),
            json!(java_args(spec.memory_mb, spec.jvm_args)),
        );
        profile.insert("lastVersionId".to_owned(), json!(spec.version_id));
        profile.insert("lastUsed".to_owned(), json!(now));
        if spec.game_dir == self.dir {
            profile.shift_remove("gameDir");
        } else {
            profile.insert("gameDir".to_owned(), json!(spec.game_dir.to_string_lossy()));
        }
        profiles.insert(key, Value::Object(profile));
    }
}

fn java_args(memory_mb: u64, extra: &str) -> String {
    let memory_mb = if memory_mb == 0 {
        DEFAULT_MEMORY_MB.into()
    } else {
        memory_mb
    };
    let base = format!("-Xmx{memory_mb}m {BASE_JVM_FLAGS}");
    if extra.is_empty() {
        base
    } else {
        format!("{base} {extra}")
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn spec(game_dir: &Path) -> ProfileSpec<'_> {
        ProfileSpec {
            name: "Karamon",
            version_id: "fabric-loader-0.18.4-1.21.1",
            game_dir,
            memory_mb: 6144,
            jvm_args: "-Dx=1",
        }
    }

    fn ensured(
        before: Option<&str>,
        game_dir: Option<&Path>,
    ) -> (Result<(), DurableFileError>, String) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(PROFILE_FILE);
        if let Some(before) = before {
            fs::write(&file, before).unwrap();
        }
        let result = LauncherProfile::new(dir.path()).ensure(spec(game_dir.unwrap_or(dir.path())));
        (result, fs::read_to_string(file).unwrap())
    }

    #[test]
    fn a_new_profile_file_holds_the_profile() {
        let (result, text) = ensured(None, Some(Path::new("/jeu")));
        result.unwrap();
        let data: Value = serde_json::from_str(&text).unwrap();
        let profile = &data["profiles"]["Karamon"];
        assert_eq!(data["version"], 3);
        assert_eq!(profile["gameDir"], "/jeu");
        assert_eq!(profile["icon"], "Grass");
        assert_eq!(
            profile["javaArgs"],
            "-Xmx6144m -Xms512m -XX:+UseG1GC -XX:MaxGCPauseMillis=50 -Dx=1"
        );
    }

    #[test]
    fn the_other_profiles_and_the_known_fields_are_kept() {
        let before = r#"{"profiles":{"autre":{"name":"Autre"},"cle":{"name":"Karamon","icon":"Dirt","gameDir":"/vieux"}},"selectedUser":{"a":1}}"#;
        let (result, text) = ensured(Some(before), None);
        result.unwrap();
        let data: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(data["profiles"]["autre"], json!({"name":"Autre"}));
        assert_eq!(data["profiles"]["cle"]["icon"], "Dirt");
        assert_eq!(data["profiles"]["cle"].get("gameDir"), None);
        assert_eq!(data["profiles"].get("Karamon"), None);
        assert_eq!(data["selectedUser"], json!({"a":1}));
    }

    #[test]
    fn an_unreadable_file_is_left_as_it_is() {
        for broken in ["{pas du json", r#"{"profiles":[]}"#] {
            let (result, text) = ensured(Some(broken), None);
            result.unwrap_err();
            assert_eq!(text, broken);
        }
    }
}
