use std::path::Path;
use std::sync::Arc;

use super::GameError;
use super::cached_json::cached_json;
use super::version_resolver::VersionJson;
use crate::shared::fabric_version::FabricVersion;
use crate::shared::http::{HttpClient, RequestOptions};

#[derive(Debug, Clone)]
pub(crate) struct FabricInstaller {
    http: Arc<HttpClient>,
    version_id: String,
    profile_url: String,
}

impl FabricInstaller {
    pub(super) fn new(http: Arc<HttpClient>, minecraft: &str, fabric: &FabricVersion) -> Self {
        Self {
            http,
            version_id: format!("fabric-loader-{fabric}-{minecraft}"),
            profile_url: format!(
                "https://meta.fabricmc.net/v2/versions/loader/{minecraft}/{fabric}/profile/json"
            ),
        }
    }

    pub(super) fn version_id(&self) -> &str {
        &self.version_id
    }

    pub(super) fn profile(&self, versions_dir: &Path) -> Result<VersionJson, GameError> {
        let file = versions_dir
            .join(&self.version_id)
            .join(format!("{}.json", self.version_id));
        cached_json(
            &file,
            |json, _| json.get("id").is_some_and(|id| *id == self.version_id),
            || {
                Ok(self.http.retry_refusals(|| {
                    self.http
                        .get_text(&self.profile_url, &RequestOptions::default())
                })?)
            },
        )
    }

    pub(super) fn ensure_version(&self, launcher_dir: &Path) -> Result<(), GameError> {
        self.profile(&launcher_dir.join("versions")).map(drop)
    }
}
