use std::collections::{BTreeMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::pack_description::{
    GroupManifest, ManifestEntry, OverridesManifest, PackDescription, PerGroup,
};
use super::sync::lower_set;
use crate::shared::client_options::ClientOptions;
use crate::shared::durable_file::DurableFileError;
use crate::shared::fabric_version::FabricVersion;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;

const OVERRIDES_NAME_BEFORE_IT_WAS_STORED: &str = "overrides.zip";

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InstalledGroup {
    pub(super) key: Option<String>,
    pub(super) folders: Option<Vec<String>>,
    pub(super) shipped: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct InstalledPack {
    pub(super) mods_key: Option<String>,
    pub(super) jar_names: Option<Vec<String>>,
    pub(super) disabled_jars: Option<Vec<String>>,
    pub(super) assets_key: Option<String>,
    pub(super) description: Option<PackDescription>,
    pub(super) groups: PerGroup<InstalledGroup>,
    pub(super) overrides_key: Option<String>,
    pub(super) extracted_crc: BTreeMap<String, u32>,
    pub(super) client_options: Option<ClientOptions>,
    pub(super) fabric: Option<FabricVersion>,
    pub(super) stale: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredSnapshot {
    resource_packs: Vec<ManifestEntry>,
    shader_packs: Vec<ManifestEntry>,
    overrides_present: bool,
    overrides_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overrides_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overrides_size: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    overrides_sha1: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct StoredFiles {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    resourcepacks: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    shaderpacks: Option<Vec<String>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct StoredState {
    #[serde(skip_serializing_if = "Option::is_none")]
    mods_etag: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    jar_names: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    disabled_jars: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mods_manifest: Option<Vec<ManifestEntry>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assets_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    assets_snapshot: Option<StoredSnapshot>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resource_packs_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    resource_pack_folders: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shader_packs_key: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shader_pack_folders: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    overrides_key: Option<String>,
    extracted_crc: BTreeMap<String, u32>,
    shipped_files: StoredFiles,
    #[serde(skip_serializing_if = "Option::is_none")]
    client_options: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    loader_version: Option<Value>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    stale: Vec<String>,
    synced_at: u64,
}

#[derive(Debug)]
pub(super) enum InstalledPackRead {
    Nothing,
    Unreadable(String),
    Read(Box<InstalledPack>),
}

impl InstalledPack {
    pub(super) fn read(instance: &GameInstance) -> InstalledPackRead {
        let Ok(text) = files::read_text(&instance.sync_state()) else {
            return InstalledPackRead::Nothing;
        };
        match serde_json::from_str::<StoredState>(&text) {
            Err(cause) => InstalledPackRead::Unreadable(cause.to_string()),
            Ok(mut stored) => {
                if stored.client_options.is_none() {
                    stored.client_options = files::read_text(&instance.legacy_client_options())
                        .ok()
                        .and_then(|options| serde_json::from_str(&options).ok());
                }
                InstalledPackRead::Read(Box::new(stored.into()))
            }
        }
    }

    pub(super) fn write(self, instance: &GameInstance) -> Result<(), DurableFileError> {
        let stored = StoredState::from(self);
        let text = serde_json::to_vec(&stored)?;
        files::write_atomic(&instance.sync_state(), &text)?;
        Ok(files::remove_file(&instance.legacy_client_options())?)
    }
}

impl From<StoredState> for InstalledPack {
    fn from(stored: StoredState) -> Self {
        let client_options = stored
            .client_options
            .and_then(|options| ClientOptions::parse(&options.to_string()));
        let description = stored.assets_snapshot.map(|snapshot| PackDescription {
            mods: stored.mods_manifest,
            groups: PerGroup {
                resource_packs: Some(GroupManifest::of(snapshot.resource_packs)),
                shader_packs: Some(GroupManifest::of(snapshot.shader_packs)),
            },
            overrides: snapshot.overrides_present.then(|| OverridesManifest {
                key: snapshot.overrides_key,
                name: snapshot
                    .overrides_name
                    .unwrap_or_else(|| OVERRIDES_NAME_BEFORE_IT_WAS_STORED.to_owned()),
                size: snapshot.overrides_size.unwrap_or(0),
                sha1: snapshot.overrides_sha1,
            }),
            client_options: client_options.clone(),
        });
        Self {
            mods_key: stored.mods_etag,
            jar_names: stored.jar_names,
            disabled_jars: stored.disabled_jars,
            assets_key: stored.assets_key,
            description,
            groups: PerGroup {
                resource_packs: InstalledGroup {
                    key: stored.resource_packs_key,
                    folders: stored.resource_pack_folders,
                    shipped: stored.shipped_files.resourcepacks,
                },
                shader_packs: InstalledGroup {
                    key: stored.shader_packs_key,
                    folders: stored.shader_pack_folders,
                    shipped: stored.shipped_files.shaderpacks,
                },
            },
            overrides_key: stored.overrides_key,
            extracted_crc: stored.extracted_crc,
            client_options,
            fabric: stored
                .loader_version
                .as_ref()
                .and_then(Value::as_str)
                .and_then(FabricVersion::parse),
            stale: stored.stale,
        }
    }
}

impl From<InstalledPack> for StoredState {
    fn from(pack: InstalledPack) -> Self {
        let entries = |group: Option<GroupManifest>| group.map_or_default(|group| group.entries);
        let (mods_manifest, snapshot) = pack.description.map_or((None, None), |description| {
            let overrides = description.overrides;
            let snapshot = StoredSnapshot {
                resource_packs: entries(description.groups.resource_packs),
                shader_packs: entries(description.groups.shader_packs),
                overrides_present: overrides.is_some(),
                overrides_key: overrides.as_ref().map_or_default(|found| found.key.clone()),
                overrides_name: overrides.as_ref().map(|found| found.name.clone()),
                overrides_size: overrides.as_ref().map(|found| found.size),
                overrides_sha1: overrides.and_then(|found| found.sha1),
            };
            (description.mods, Some(snapshot))
        });
        let PerGroup {
            resource_packs,
            shader_packs,
        } = pack.groups;
        Self {
            mods_etag: pack.mods_key,
            jar_names: pack.jar_names,
            disabled_jars: pack.disabled_jars,
            mods_manifest,
            assets_snapshot: snapshot.filter(|_| pack.assets_key.is_some()),
            assets_key: pack.assets_key,
            resource_packs_key: resource_packs.key,
            resource_pack_folders: resource_packs.folders,
            shader_packs_key: shader_packs.key,
            shader_pack_folders: shader_packs.folders,
            overrides_key: pack.overrides_key,
            extracted_crc: pack.extracted_crc,
            shipped_files: StoredFiles {
                resourcepacks: resource_packs.shipped,
                shaderpacks: shader_packs.shipped,
            },
            client_options: pack
                .client_options
                .and_then(|options| serde_json::to_value(options).ok()),
            loader_version: pack.fabric.map(|fabric| Value::from(fabric.as_str())),
            stale: pack.stale,
            synced_at: files::now_ms(),
        }
    }
}

fn installed_pack(instance: &GameInstance) -> Option<InstalledPack> {
    if let InstalledPackRead::Read(pack) = InstalledPack::read(instance) {
        Some(*pack)
    } else {
        None
    }
}

pub(crate) fn installed_pack_jars(instance: &GameInstance) -> Option<HashSet<String>> {
    installed_pack(instance)?
        .jar_names
        .as_deref()
        .map(lower_set)
}

pub(crate) fn installed_fabric(instance: &GameInstance) -> Option<FabricVersion> {
    installed_pack(instance)?.fabric
}

pub(crate) fn has_whole_pack(instance: &GameInstance) -> bool {
    installed_pack(instance).is_some_and(|pack| pack.mods_key.is_some() && pack.stale.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const STORED: &str = r#"{"modsEtag":"\"m\"","jarNames":["Sodium.jar"],"modsManifest":[{"name":"Sodium.jar","size":4}],"assetsKey":"\"a\"","assetsSnapshot":{"resourcePacks":[{"name":"P.zip","size":2,"extract":true}],"shaderPacks":[],"overridesPresent":true,"overridesKey":"k","overridesSize":9},"resourcePacksKey":"r","resourcePackFolders":["P"],"extractedCrc":{"resourcepacks/P":4294967295},"shippedFiles":{"resourcepacks":[]},"syncedAt":1766000000000}"#;

    fn instance() -> (tempfile::TempDir, GameInstance) {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        (dir, instance)
    }

    fn read(instance: &GameInstance) -> InstalledPack {
        match InstalledPack::read(instance) {
            InstalledPackRead::Read(pack) => *pack,
            other @ (InstalledPackRead::Nothing | InstalledPackRead::Unreadable(_)) => {
                panic!("{other:?}")
            }
        }
    }

    #[test]
    fn a_state_written_by_the_electron_launcher_survives_a_round_trip() {
        let (_dir, instance) = instance();
        files::write_atomic(&instance.sync_state(), STORED.as_bytes()).unwrap();
        files::write_atomic(
            &instance.legacy_client_options(),
            br#"{"resourcePacks":["vanilla"],"shaderPack":"S"}"#,
        )
        .unwrap();
        let first = read(&instance);
        assert_eq!(first.client_options.as_ref().unwrap().shader_pack, "S");
        assert_eq!(
            first
                .description
                .as_ref()
                .unwrap()
                .overrides
                .as_ref()
                .unwrap()
                .name,
            "overrides.zip"
        );
        assert_eq!(first.extracted_crc["resourcepacks/P"], u32::MAX);
        first.clone().write(&instance).unwrap();
        assert_eq!(read(&instance), first);
        assert!(!instance.legacy_client_options().exists());
    }

    #[test]
    fn jar_names_are_compared_in_lower_case() {
        let (_dir, instance) = instance();
        assert_eq!(installed_pack_jars(&instance), None);
        files::write_atomic(&instance.sync_state(), STORED.as_bytes()).unwrap();
        assert_eq!(
            installed_pack_jars(&instance),
            Some(HashSet::from(["sodium.jar".to_owned()]))
        );
    }

    #[test]
    fn the_loader_version_is_checked_again_when_it_is_read() {
        let (_dir, instance) = instance();
        for (stored, expected) in [
            (r#""0.19.5""#, FabricVersion::parse("0.19.5")),
            (r#""../../x""#, None),
            ("19", None),
        ] {
            let state = format!(r#"{{"modsEtag":"m","loaderVersion":{stored}}}"#);
            files::write_atomic(&instance.sync_state(), state.as_bytes()).unwrap();
            assert_eq!(installed_fabric(&instance), expected);
            assert!(has_whole_pack(&instance));
            read(&instance).write(&instance).unwrap();
            assert_eq!(installed_fabric(&instance), expected);
        }
    }

    #[test]
    fn a_pack_with_an_unfinished_update_is_not_whole() {
        let (_dir, instance) = instance();
        assert!(!has_whole_pack(&instance));
        for state in [
            r#"{"stale":["mods/a.jar"]}"#,
            r#"{"modsEtag":"m","stale":["mods/a.jar"]}"#,
        ] {
            files::write_atomic(&instance.sync_state(), state.as_bytes()).unwrap();
            assert!(!has_whole_pack(&instance));
        }
    }

    #[test]
    fn a_damaged_state_is_reported() {
        let (_dir, instance) = instance();
        files::write_atomic(&instance.sync_state(), b"[").unwrap();
        assert!(matches!(
            InstalledPack::read(&instance),
            InstalledPackRead::Unreadable(_)
        ));
    }
}
