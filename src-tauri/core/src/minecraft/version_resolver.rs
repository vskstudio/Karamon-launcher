use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde::Deserialize;

use super::GameError;
use super::cached_json::{cached_json, sha1_matches};
use super::rule_evaluator::Rule;
use crate::shared::http::{HttpClient, RequestOptions};

const MANIFEST_URL: &str = "https://launchermeta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Artifact {
    #[serde(default)]
    pub(super) path: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) sha1: String,
    pub(super) size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Library {
    pub(super) name: String,
    #[serde(default)]
    pub(super) url: String,
    #[serde(default)]
    pub(super) rules: Vec<Rule>,
    pub(super) natives: Option<BTreeMap<String, String>>,
    pub(super) extract: Option<Extract>,
    #[serde(default)]
    pub(super) downloads: LibraryDownloads,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Extract {
    pub(super) exclude: Option<Vec<String>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct LibraryDownloads {
    pub(super) artifact: Option<Artifact>,
    #[serde(default)]
    pub(super) classifiers: BTreeMap<String, Artifact>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum RawArgument {
    Plain(String),
    Ruled {
        #[serde(default)]
        rules: Vec<Rule>,
        value: OneOrMany,
    },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(super) enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct AssetIndex {
    pub(super) id: String,
    pub(super) url: String,
    #[serde(default)]
    pub(super) sha1: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(super) struct Arguments {
    #[serde(default)]
    pub(super) game: Vec<RawArgument>,
    #[serde(default)]
    pub(super) jvm: Vec<RawArgument>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct VersionDownloads {
    client: Option<Artifact>,
    server: Option<Artifact>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct VersionJson {
    id: String,
    jar: Option<String>,
    #[serde(rename = "type")]
    kind: Option<String>,
    inherits_from: Option<String>,
    main_class: Option<String>,
    minecraft_arguments: Option<String>,
    arguments: Arguments,
    libraries: Vec<Library>,
    asset_index: Option<AssetIndex>,
    assets: Option<String>,
    downloads: Option<VersionDownloads>,
}

impl VersionJson {
    pub(super) fn vanilla(version: &str) -> Self {
        Self {
            inherits_from: Some(version.to_owned()),
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct GameVersion {
    pub(super) id: String,
    pub(super) jar: String,
    pub(super) kind: Option<String>,
    pub(super) main_class: Option<String>,
    pub(super) minecraft_arguments: Option<String>,
    pub(super) arguments: Arguments,
    pub(super) libraries: Vec<Library>,
    pub(super) asset_index: Option<AssetIndex>,
    pub(super) assets: Option<String>,
    pub(super) client: Option<Artifact>,
    pub(super) server: Option<Artifact>,
}

#[derive(Debug, Deserialize)]
struct Manifest {
    versions: Vec<ManifestEntry>,
}

#[derive(Debug, Deserialize)]
struct ManifestEntry {
    id: String,
    url: String,
    #[serde(default)]
    sha1: String,
}

#[derive(Debug)]
pub(super) struct VersionResolver {
    http: Arc<HttpClient>,
    versions_dir: PathBuf,
}

impl VersionResolver {
    pub(super) fn new(http: Arc<HttpClient>, versions_dir: PathBuf) -> Self {
        Self { http, versions_dir }
    }

    pub(super) fn resolve(&self, root: VersionJson) -> Result<GameVersion, GameError> {
        let mut chain = vec![root];
        while let Some(parent) = chain
            .last()
            .and_then(|child| child.inherits_from.clone())
            .filter(|parent| !parent.is_empty())
        {
            if chain.iter().any(|known| known.id == parent) {
                return Err(GameError::Incomplete(format!("{parent}.json")));
            }
            chain.push(self.mojang_version(&parent)?);
        }
        chain.reverse();
        Ok(merge(chain))
    }

    fn mojang_version(&self, id: &str) -> Result<VersionJson, GameError> {
        let file = self.versions_dir.join(id).join(format!("{id}.json"));
        cached_json(
            &file,
            |json, _| json.get("id").is_some_and(|found| found == id),
            || {
                let manifest: Manifest = self
                    .http
                    .retry_refusals(|| self.http.get_json(MANIFEST_URL))?;
                let entry = manifest
                    .versions
                    .into_iter()
                    .find(|version| version.id == id)
                    .ok_or_else(|| GameError::UnknownVersion(id.to_owned()))?;
                let text = self.http.retry_refusals(|| {
                    self.http.get_text(&entry.url, &RequestOptions::default())
                })?;
                if sha1_matches(&text, &entry.sha1) {
                    Ok(text)
                } else {
                    Err(GameError::WrongDigest(format!("{id}.json")))
                }
            },
        )
    }
}

fn merge(chain: Vec<VersionJson>) -> GameVersion {
    let mut merged = GameVersion {
        jar: chain.first().map_or_default(|root| root.id.clone()),
        ..GameVersion::default()
    };
    for version in chain {
        if !version.id.is_empty() {
            merged.id = version.id;
        }
        if let Some(jar) = given(version.jar) {
            merged.jar = jar;
        }
        merged.kind = given(version.kind).or(merged.kind);
        merged.main_class = given(version.main_class).or(merged.main_class);
        merged.minecraft_arguments =
            given(version.minecraft_arguments).or(merged.minecraft_arguments);
        merged.asset_index = version.asset_index.or(merged.asset_index);
        merged.assets = given(version.assets).or(merged.assets);
        if let Some(downloads) = version.downloads {
            merged.client = downloads.client;
            merged.server = downloads.server;
        }
        merged.libraries.extend(version.libraries);
        merged.arguments.game.extend(version.arguments.game);
        merged.arguments.jvm.extend(version.arguments.jvm);
    }
    merged
}

fn given(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const PARENT: &str = r#"{"id":"1.21.1","type":"release","mainClass":"net.minecraft.Main","assets":"17",
        "libraries":[{"name":"a:b:1"}],"arguments":{"game":["--a"],"jvm":["-b"]},
        "downloads":{"client":{"url":"https://x/client.jar","sha1":"ab","size":1}}}"#;
    const CHILD: &str = r#"{"id":"fabric","inheritsFrom":"1.21.1","mainClass":"net.fabricmc.Knot",
        "libraries":[{"name":"c:d:2","url":"https://maven/"}],"arguments":{"game":[],"jvm":["-c"]}}"#;

    #[test]
    fn a_child_completes_its_parent() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("1.21.1")).unwrap();
        fs::write(dir.path().join("1.21.1/1.21.1.json"), PARENT).unwrap();
        let resolver = VersionResolver::new(
            Arc::new(HttpClient::for_local_tests()),
            dir.path().to_owned(),
        );

        let version = resolver
            .resolve(serde_json::from_str(CHILD).unwrap())
            .unwrap();

        assert_eq!(
            (version.id.as_str(), version.jar.as_str()),
            ("fabric", "1.21.1")
        );
        assert_eq!(version.main_class.as_deref(), Some("net.fabricmc.Knot"));
        assert_eq!(version.client.unwrap().url, "https://x/client.jar");
        let names: Vec<_> = version
            .libraries
            .iter()
            .map(|library| library.name.as_str())
            .collect();
        assert_eq!(names, ["a:b:1", "c:d:2"]);
        assert_eq!(
            (version.arguments.game.len(), version.arguments.jvm.len()),
            (1, 2)
        );
    }

    #[test]
    fn a_version_inheriting_from_itself_is_refused() {
        let resolver =
            VersionResolver::new(Arc::new(HttpClient::for_local_tests()), PathBuf::new());
        let looped = serde_json::from_str(r#"{"id":"x","inheritsFrom":"x"}"#).unwrap();
        assert!(matches!(
            resolver.resolve(looped),
            Err(GameError::Incomplete(_))
        ));
    }
}
