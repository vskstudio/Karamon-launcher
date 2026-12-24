use std::ops::Not;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::PackError;
use crate::integrity::file_verifier::ExpectedFile;
use crate::shared::client_options::ClientOptions;
use crate::shared::digest::sha1_hex;
use crate::shared::game_instance::GameInstance;

pub(super) const MODS_ZIP: &str = "mods.zip";
pub(super) const ASSETS_ZIP: &str = "assets.zip";
const MODS_MANIFEST: &str = "mods-manifest.json";
const OVERRIDES_MANIFEST: &str = "overrides-manifest.json";
const CLIENT_OPTIONS: &str = "client-options.json";
const SHA1_LENGTH: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ManifestEntry {
    pub(super) name: String,
    pub(super) size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Not::not")]
    pub(super) extract: bool,
}

impl ManifestEntry {
    fn parse(value: &Value) -> Option<Self> {
        Some(Self {
            name: value.get("name")?.as_str()?.to_owned(),
            size: value.get("size")?.as_u64()?,
            sha1: parse_sha1(value.get("sha1")),
            extract: value.get("extract") == Some(&Value::Bool(true)),
        })
    }

    pub(super) fn expected(&self) -> ExpectedFile {
        ExpectedFile {
            size: Some(self.size),
            sha1: self.sha1.clone(),
        }
    }

    pub(super) fn installed_name(&self) -> &str {
        if self.extract {
            folder_name_for(&self.name)
        } else {
            &self.name
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GroupManifest {
    pub(super) key: String,
    pub(super) entries: Vec<ManifestEntry>,
}

impl GroupManifest {
    pub(super) fn of(entries: Vec<ManifestEntry>) -> Self {
        let text = serde_json::to_string(&entries).unwrap_or_default();
        Self {
            key: sha1_hex(text.as_bytes()),
            entries,
        }
    }

    pub(super) fn extracted_folders(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| entry.extract)
            .map(|entry| entry.installed_name().to_owned())
            .collect()
    }

    pub(super) fn plain_files(&self) -> Vec<String> {
        self.entries
            .iter()
            .filter(|entry| !entry.extract)
            .map(|entry| entry.name.clone())
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OverridesManifest {
    pub(super) key: String,
    pub(super) name: String,
    pub(super) size: u64,
    pub(super) sha1: Option<String>,
}

impl OverridesManifest {
    fn parse(text: &str) -> Result<Option<Self>, PackError> {
        let raw = json(text, OVERRIDES_MANIFEST)?;
        let name = raw.get("name").and_then(Value::as_str);
        let size = raw
            .get("size")
            .and_then(Value::as_u64)
            .filter(|size| *size > 0);
        Ok(name.zip(size).map(|(name, size)| Self {
            key: sha1_hex(text.as_bytes()),
            name: name.to_owned(),
            size,
            sha1: parse_sha1(raw.get("sha1")),
        }))
    }

    pub(super) fn expected(&self) -> ExpectedFile {
        ExpectedFile {
            size: Some(self.size),
            sha1: self.sha1.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum AssetGroup {
    ResourcePacks,
    ShaderPacks,
}

impl AssetGroup {
    pub(super) const ALL: &[Self] = &[Self::ResourcePacks, Self::ShaderPacks];

    pub(super) fn manifest(self) -> &'static str {
        match self {
            Self::ResourcePacks => "resourcepacks-manifest.json",
            Self::ShaderPacks => "shaderpacks-manifest.json",
        }
    }

    pub(super) fn path_prefix(self) -> &'static str {
        match self {
            Self::ResourcePacks => "resourcepacks/",
            Self::ShaderPacks => "shaderpacks/",
        }
    }

    pub(super) fn count_label(self) -> &'static str {
        match self {
            Self::ResourcePacks => "resource packs",
            Self::ShaderPacks => "shaders",
        }
    }

    pub(super) fn removed_label(self) -> &'static str {
        match self {
            Self::ResourcePacks => "Resource pack supprimé",
            Self::ShaderPacks => "Shader pack supprimé",
        }
    }

    pub(super) fn dir_in(self, instance: &GameInstance) -> PathBuf {
        match self {
            Self::ResourcePacks => instance.resource_packs_dir(),
            Self::ShaderPacks => instance.shader_packs_dir(),
        }
    }

    pub(super) fn is_player_settings(self, name: &str) -> bool {
        self == Self::ShaderPacks && name.to_lowercase().ends_with(".txt")
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct PerGroup<T> {
    pub(super) resource_packs: T,
    pub(super) shader_packs: T,
}

impl<T> PerGroup<T> {
    pub(super) fn of(&self, group: AssetGroup) -> &T {
        match group {
            AssetGroup::ResourcePacks => &self.resource_packs,
            AssetGroup::ShaderPacks => &self.shader_packs,
        }
    }

    pub(super) fn from_fn(mut make: impl FnMut(AssetGroup) -> T) -> Self {
        Self {
            resource_packs: make(AssetGroup::ResourcePacks),
            shader_packs: make(AssetGroup::ShaderPacks),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct PackDescription {
    pub(super) mods: Option<Vec<ManifestEntry>>,
    pub(super) groups: PerGroup<Option<GroupManifest>>,
    pub(super) overrides: Option<OverridesManifest>,
    pub(super) client_options: Option<ClientOptions>,
}

impl PackDescription {
    pub(super) fn read(
        read: impl Fn(&str) -> Result<Option<String>, PackError>,
    ) -> Result<Self, PackError> {
        let entries = |name: &str| {
            read(name)?
                .map(|text| parse_manifest(&text, name))
                .transpose()
        };
        Ok(Self {
            mods: entries(MODS_MANIFEST)?,
            groups: PerGroup {
                resource_packs: entries(AssetGroup::ResourcePacks.manifest())?
                    .map(GroupManifest::of),
                shader_packs: entries(AssetGroup::ShaderPacks.manifest())?.map(GroupManifest::of),
            },
            overrides: read(OVERRIDES_MANIFEST)?
                .map(|text| OverridesManifest::parse(&text))
                .transpose()?
                .flatten(),
            client_options: read(CLIENT_OPTIONS)?.and_then(|text| ClientOptions::parse(&text)),
        })
    }

    pub(super) fn present_groups(&self) -> impl Iterator<Item = (AssetGroup, &GroupManifest)> {
        AssetGroup::ALL.iter().copied().filter_map(|group| {
            self.groups
                .of(group)
                .as_ref()
                .map(|manifest| (group, manifest))
        })
    }
}

fn folder_name_for(zip_name: &str) -> &str {
    zip_name
        .rsplit_once('.')
        .filter(|(_, extension)| extension.eq_ignore_ascii_case("zip"))
        .map_or(zip_name, |(stem, _)| stem)
}

fn parse_sha1(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_str)
        .filter(|text| {
            text.len() == SHA1_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
        .map(str::to_ascii_lowercase)
}

fn json(text: &str, name: &str) -> Result<Value, PackError> {
    serde_json::from_str(text).map_err(|source| PackError::UnreadableManifest {
        name: name.to_owned(),
        source,
    })
}

fn parse_manifest(text: &str, name: &str) -> Result<Vec<ManifestEntry>, PackError> {
    match json(text, name)? {
        Value::Array(items) => Ok(items.iter().filter_map(ManifestEntry::parse).collect()),
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Object(_) => {
            Err(PackError::InvalidManifest(name.to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn describe(name: &'static str, text: &'static str) -> Result<PackDescription, PackError> {
        PackDescription::read(|asked| Ok((asked == name).then(|| text.to_owned())))
    }

    #[test]
    fn a_group_key_is_the_one_the_electron_launcher_stored() {
        let pack = describe(
            "resourcepacks-manifest.json",
            r#"[{"extract":true,"size":3,"name":"A.zip","sha1":"zz"},{"name":"B.zip"},4]"#,
        )
        .unwrap();
        let group = pack.groups.resource_packs.unwrap();
        assert_eq!(
            group.key,
            sha1_hex(br#"[{"name":"A.zip","size":3,"extract":true}]"#)
        );
        assert_eq!(group.extracted_folders(), ["A"]);
    }

    #[test]
    fn an_empty_archive_of_configs_counts_as_absent() {
        let pack = describe("overrides-manifest.json", r#"{"name":"o.zip","size":0}"#).unwrap();
        assert_eq!(pack.overrides, None);
    }

    #[test]
    fn a_broken_manifest_is_refused() {
        assert!(matches!(
            describe("mods-manifest.json", "{"),
            Err(PackError::UnreadableManifest { .. })
        ));
        assert!(matches!(
            describe("mods-manifest.json", "{}"),
            Err(PackError::InvalidManifest(_))
        ));
    }
}
