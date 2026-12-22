use std::path::PathBuf;
use std::sync::Arc;

use super::GameError;
use super::asset_downloader::download_assets;
use super::library_downloader::{download_libraries, extract_natives};
use super::version_resolver::{GameVersion, VersionJson, VersionResolver};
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
        if let Some(client) = version.client.as_ref().filter(|_| !client_jar.exists()) {
            feedback.status("Téléchargement du client Minecraft...");
            feedback.progress(0.05);
            self.http.download(
                &client.url,
                &client_jar,
                Download {
                    sha1: &client.sha1,
                    label: "client.jar",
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

    pub(super) fn client_jar(&self, version: &GameVersion) -> PathBuf {
        let jar = &version.jar;
        self.paths
            .versions_dir()
            .join(jar)
            .join(format!("{jar}.jar"))
    }
}
