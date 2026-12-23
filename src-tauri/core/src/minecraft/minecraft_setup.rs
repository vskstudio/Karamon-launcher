use std::path::PathBuf;
use std::sync::Mutex;

use serde::Serialize;

use super::launcher_profile::ProfileSpec;
use super::{FabricInstaller, LauncherProfile, MinecraftLauncher};
use crate::config::{Config, ConfigError};
use crate::shared::identity::PROFILE_NAME;
use crate::shared::locked::locked;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SetupResult {
    pub(crate) ok: bool,
    pub(crate) details: String,
    pub(crate) path: String,
}

#[derive(Debug)]
pub struct MinecraftSetup {
    fabric: FabricInstaller,
    official_dir: PathBuf,
}

impl MinecraftSetup {
    pub fn new(fabric: FabricInstaller, official_dir: impl Into<PathBuf>) -> Self {
        Self {
            fabric,
            official_dir: official_dir.into(),
        }
    }

    pub fn run(
        &self,
        settings: &Mutex<Config>,
        minecraft: &MinecraftLauncher,
    ) -> Result<SetupResult, ConfigError> {
        let read = locked(settings).get_read();
        let config = match read {
            Ok(readable) => readable,
            Err(cause @ ConfigError::NotReadableYet) => {
                return Ok(SetupResult {
                    ok: false,
                    details: format!("{cause} Rien n'a été écrit."),
                    path: String::new(),
                });
            }
            Err(cause) => return Err(cause),
        };
        let game_dir = minecraft.instance_dir(&config);

        let lists = minecraft.ensure_server_lists(&game_dir, &config);
        let failures: Vec<String> = lists
            .iter()
            .filter_map(|list| {
                Some(format!(
                    "{}: {}",
                    list.dir.display(),
                    list.result.as_ref().err()?
                ))
            })
            .collect();
        let servers = if failures.is_empty() {
            Ok(format!("servers.dat OK ({} emplacement(s))", lists.len()))
        } else {
            Err(format!("servers.dat ERREUR {}", failures.join("; ")))
        };
        let fabric = self
            .fabric
            .ensure_version(&self.official_dir)
            .map(|()| "Fabric OK".to_owned())
            .map_err(|cause| format!("Fabric ERREUR {cause}"));
        let profile = LauncherProfile::new(&self.official_dir)
            .ensure(ProfileSpec {
                name: PROFILE_NAME,
                version_id: self.fabric.version_id(),
                game_dir: &game_dir,
                memory_mb: config.memory_mb,
                jvm_args: &config.jvm_args,
            })
            .map(|()| "Profil OK".to_owned())
            .map_err(|cause| format!("Profil ERREUR {cause}"));

        let steps = [servers, fabric, profile];
        Ok(SetupResult {
            ok: steps.iter().all(Result::is_ok),
            details: steps
                .map(|step| step.unwrap_or_else(|failure| failure))
                .join(" | "),
            path: game_dir.to_string_lossy().into_owned(),
        })
    }
}
