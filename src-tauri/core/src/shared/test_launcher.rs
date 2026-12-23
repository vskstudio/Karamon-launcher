use std::fs;
use std::sync::{Arc, Mutex};

use serde_json::json;
use tempfile::TempDir;

use crate::auth::offline_account::offline_uuid;
use crate::auth::{AccountStore, AuthSession, TokenStore};
use crate::config::Config;
use crate::java::{JavaDetector, JavaProvisioner};
use crate::minecraft::{MinecraftLauncher, MinecraftLauncherOptions};
use crate::modpack::PackManifest;
use crate::reports::{LauncherReports, LauncherReportsOptions, ReportEvents};
use crate::shared::file_log::FileLog;
use crate::shared::http::HttpClient;
use crate::shared::identity::JAVA_MAJOR;
use crate::shared::paths::Paths;
use crate::shared::profile::KaramonProfile;

const NOWHERE: &str = "http://127.0.0.1:9/";

pub(crate) struct TestLauncher {
    pub(crate) dir: TempDir,
    pub(crate) paths: Paths,
    pub(crate) http: Arc<HttpClient>,
    pub(crate) config: Arc<Mutex<Config>>,
    pub(crate) pack_manifest: Arc<PackManifest>,
    pub(crate) minecraft: Arc<MinecraftLauncher>,
    pub(crate) auth: Arc<AuthSession>,
}

impl TestLauncher {
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path().join("launcher"));
        let http = Arc::new(HttpClient::for_local_tests());
        let auth = Arc::new(AuthSession::new(
            Arc::clone(&http),
            TokenStore::new(paths.auth_cache()),
            AccountStore::new(paths.accounts_file()),
        ));
        let mut profile = KaramonProfile::embedded();
        NOWHERE.clone_into(&mut profile.cdn_base_url);
        let config = Config::load(
            paths.config_file(),
            Arc::new(FileLog::new(paths.launcher_log())),
        );
        let pack_manifest = PackManifest::new(
            format!("{NOWHERE}pack.json"),
            paths.pack_versions_file(),
            profile.minecraft.clone(),
            profile.fabric_version.clone(),
        );
        let minecraft = MinecraftLauncher::new(MinecraftLauncherOptions {
            java: JavaProvisioner::new(
                &paths,
                Arc::clone(&http),
                Arc::new(JavaDetector::new(Vec::new())),
                JAVA_MAJOR,
            ),
            paths: paths.clone(),
            http: Arc::clone(&http),
            auth: Arc::clone(&auth),
            profile,
            official_dir: dir.path().join("minecraft"),
            launcher_version: "2.0.11".to_owned(),
        });
        Self {
            dir,
            paths,
            http,
            config: Arc::new(Mutex::new(config)),
            pack_manifest: Arc::new(pack_manifest),
            minecraft: Arc::new(minecraft),
            auth,
        }
    }

    pub(crate) fn use_offline_account(&self) {
        let account = offline_uuid("Joueur");
        let saved = json!({ "active": account, "offline": [{ "id": account, "name": "Joueur" }] });
        let file = self.paths.accounts_file();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, saved.to_string()).unwrap();
    }

    pub(crate) fn reports(
        &self,
        reports_url: String,
        events: Arc<dyn ReportEvents>,
    ) -> Arc<LauncherReports> {
        Arc::new(LauncherReports::new(LauncherReportsOptions {
            reports_url,
            reports_dir: self.paths.reports_dir(),
            launcher_log: self.paths.launcher_log(),
            launcher_version: "2.0.11".to_owned(),
            bundled_pack_version: "0.9".to_owned(),
            pack_manifest: Arc::clone(&self.pack_manifest),
            http: Arc::clone(&self.http),
            config: Arc::clone(&self.config),
            javas: Arc::new(JavaDetector::new(Vec::new())),
            auth: Arc::clone(&self.auth),
            minecraft: Arc::clone(&self.minecraft),
            events,
        }))
    }
}
