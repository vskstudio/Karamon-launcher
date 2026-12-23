use std::path::PathBuf;
use std::sync::Arc;

use super::GameError;
use super::asset_downloader::{asset_sizes, download_assets};
use super::game_files_cleanup::{NeededAssets, NeededGameFiles, remove_unused_game_files};
use super::library_downloader::{download_libraries, extract_natives, library_files};
use super::version_resolver::{GameVersion, VersionJson, VersionResolver};
use crate::shared::digest::Checksum;
use crate::shared::feedback::Feedback;
use crate::shared::http::{Download, HttpClient};
use crate::shared::paths::Paths;

#[derive(Debug)]
pub(super) struct GameFiles {
    pub(super) paths: Paths,
    http: Arc<HttpClient>,
    resolver: VersionResolver,
}

impl GameFiles {
    pub(super) fn new(paths: Paths, http: Arc<HttpClient>) -> Self {
        Self {
            resolver: VersionResolver::new(Arc::clone(&http), paths.versions_dir()),
            paths,
            http,
        }
    }

    pub(super) fn install(
        &self,
        root: VersionJson,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameVersion, GameError> {
        let version = self.resolver.resolve(root)?;
        let client_jar = self.client_jar(&version);
        if let Some(client) = version
            .client
            .as_ref()
            .filter(|client| !client.sha1.is_empty() || !client_jar.exists())
        {
            feedback.status(if client_jar.exists() {
                "Vérification du client Minecraft..."
            } else {
                "Téléchargement du client Minecraft..."
            });
            feedback.progress(0.05);
            self.http.download(
                &client.url,
                &client_jar,
                Download {
                    checksum: Checksum::sha1(&client.sha1),
                    label: "client.jar",
                    expected_size: client.size,
                    ..Download::default()
                },
            )?;
        }

        feedback.status("Téléchargement des librairies...");
        let libraries_dir = self.paths.libraries_dir();
        download_libraries(
            &self.http,
            &version.libraries,
            &libraries_dir,
            &|done, label| {
                feedback.progress(done.mul_add(0.3, 0.1));
                log(&format!("Librairies: {label}"));
            },
        )?;

        feedback.status("Extraction des natives...");
        extract_natives(
            &version.libraries,
            &libraries_dir,
            &self.paths.natives_dir(&version.id),
        )?;
        feedback.progress(0.45);

        if let Some(index) = &version.asset_index {
            feedback.status("Téléchargement des assets...");
            download_assets(
                &self.http,
                index,
                &self.paths.assets_dir(),
                &|done, label| {
                    feedback.progress(done.mul_add(0.5, 0.45));
                    log(label);
                },
            )?;
        }
        Ok(version)
    }

    pub(super) fn remove_unused(
        &self,
        version: &GameVersion,
        fabric_version: &str,
        feedback: Feedback<'_>,
    ) {
        let Ok(libraries) = library_files(&version.libraries, &self.paths.libraries_dir()) else {
            return;
        };
        let assets = version.asset_index.as_ref().and_then(|index| {
            let sizes = asset_sizes(&self.http, index, &self.paths.assets_dir()).ok()?;
            Some(NeededAssets {
                index: &index.id,
                hashes: sizes.into_keys().collect(),
            })
        });
        let needed = NeededGameFiles {
            versions: &[&version.id, &version.jar, fabric_version],
            libraries: &libraries,
            assets,
        };
        remove_unused_game_files(&self.paths, &needed, feedback);
    }

    pub(super) fn client_jar(&self, version: &GameVersion) -> PathBuf {
        let jar = &version.jar;
        self.paths
            .versions_dir()
            .join(jar)
            .join(format!("{jar}.jar"))
    }
}
