use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::GameError;
use super::argument_resolver::{ArgumentVars, CLASSPATH_SEPARATOR, resolve};
use super::asset_downloader::download_assets;
use super::fabric_installer::FabricInstaller;
use super::game_process::{AccountSeat, PreparedGame};
use super::library_downloader::{classpath, download_libraries, extract_natives};
use super::version_resolver::{GameVersion, VersionResolver};
use crate::auth::{ActiveSession, AuthSession};
use crate::shared::dev_mode::DEV_JVM_FLAG;
use crate::shared::feedback::Feedback;
use crate::shared::http::{Download, HttpClient};
use crate::shared::identity::LAUNCHER_NAME;
use crate::shared::paths::Paths;
use crate::shared::profile::KaramonProfile;

#[derive(Debug)]
pub(super) struct LaunchSpec<'run> {
    pub(super) java: PathBuf,
    pub(super) memory_mb: u64,
    pub(super) jvm_args: &'run str,
    pub(super) game_dir: &'run Path,
    pub(super) dev_mode: bool,
}

#[derive(Debug)]
pub(super) struct GameLauncher {
    paths: Paths,
    http: Arc<HttpClient>,
    auth: Arc<AuthSession>,
    resolver: VersionResolver,
    fabric: FabricInstaller,
    launcher_version: String,
    accounts_in_game: Arc<Mutex<HashSet<String>>>,
}

impl GameLauncher {
    pub(super) fn new(
        paths: Paths,
        http: Arc<HttpClient>,
        auth: Arc<AuthSession>,
        profile: &KaramonProfile,
        launcher_version: &str,
    ) -> Self {
        Self {
            resolver: VersionResolver::new(Arc::clone(&http), paths.versions_dir()),
            fabric: FabricInstaller::new(
                Arc::clone(&http),
                &profile.minecraft,
                &profile.fabric_version,
            ),
            paths,
            http,
            auth,
            launcher_version: launcher_version.to_owned(),
            accounts_in_game: Arc::default(),
        }
    }

    pub(super) fn prepare(
        &self,
        spec: LaunchSpec<'_>,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<PreparedGame, GameError> {
        feedback.status("Authentification...");
        let session = self.auth.active_session()?;
        let seat = AccountSeat::take(&self.accounts_in_game, &session.profile.id)
            .ok_or_else(|| GameError::AccountInGame(session.profile.name.clone()))?;
        feedback.status("Préparation de la version...");
        let version = self.install(feedback, log)?;
        feedback.status("Construction de la commande...");
        let args = self.command(&version, &spec, &session)?;
        feedback.progress(1.0);
        feedback.status("Lancement de Minecraft...");
        Ok(PreparedGame {
            java: spec.java,
            args,
            dir: spec.game_dir.to_owned(),
            seat,
        })
    }

    fn install(
        &self,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<GameVersion, GameError> {
        let version = self
            .resolver
            .resolve(self.fabric.profile(&self.paths.versions_dir())?)?;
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

    fn client_jar(&self, version: &GameVersion) -> PathBuf {
        let jar = &version.jar;
        self.paths
            .versions_dir()
            .join(jar)
            .join(format!("{jar}.jar"))
    }

    fn command(
        &self,
        version: &GameVersion,
        spec: &LaunchSpec<'_>,
        session: &ActiveSession,
    ) -> Result<Vec<String>, GameError> {
        let mut jars = classpath(&version.libraries, &self.paths.libraries_dir())?;
        jars.push(self.client_jar(version));
        let jars: Vec<_> = jars.iter().map(|jar| text(jar)).collect();
        let index = version.asset_index.as_ref().map(|index| &index.id);
        let vars = ArgumentVars {
            player_name: session.profile.name.clone(),
            player_uuid: dashed_uuid(&session.profile.id),
            access_token: session.access_token.clone(),
            user_type: session.user_type.name().to_owned(),
            version_name: version.id.clone(),
            version_type: version.kind.clone().unwrap_or_else(|| "release".to_owned()),
            game_dir: text(spec.game_dir),
            assets_root: text(&self.paths.assets_dir()),
            assets_index: version
                .assets
                .as_ref()
                .or(index)
                .map_or_else(|| "legacy".to_owned(), Clone::clone),
            classpath: jars.join(CLASSPATH_SEPARATOR),
            natives_dir: text(&self.paths.natives_dir(&version.id)),
            launcher_name: LAUNCHER_NAME.to_owned(),
            launcher_version: self.launcher_version.clone(),
        };
        let arguments = resolve(version, &vars);
        let main_class = version.main_class.clone().ok_or(GameError::NoMainClass)?;

        let mut args = vec![format!("-Xmx{}m", spec.memory_mb), "-Xms512m".to_owned()];
        args.extend(spec.jvm_args.split_whitespace().map(str::to_owned));
        args.extend(spec.dev_mode.then(|| DEV_JVM_FLAG.to_owned()));
        args.extend(arguments.jvm);
        args.push(main_class);
        args.extend(arguments.game);
        Ok(args)
    }
}

fn text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn dashed_uuid(raw: &str) -> String {
    let part = |from: usize, to: usize| raw.get(from..to);
    let parts = [
        part(0, 8),
        part(8, 12),
        part(12, 16),
        part(16, 20),
        part(20, 32),
    ];
    match parts.into_iter().collect::<Option<Vec<_>>>() {
        Some(parts) if raw.len() == 32 && !raw.contains('-') => parts.join("-"),
        _ => raw.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_uuid_gets_its_dashes() {
        let dashed = "0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0";
        assert_eq!(dashed_uuid("0f1e2d3c4b5a69788796a5b4c3d2e1f0"), dashed);
        assert_eq!(dashed_uuid(dashed), dashed);
        assert_eq!(dashed_uuid("court"), "court");
    }
}
