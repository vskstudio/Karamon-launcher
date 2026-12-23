use std::ops::Not;
use std::path::{Path, PathBuf};
use std::process;

use serde::Serialize;

use super::files::{self, FileError};
use super::pattern::Pattern;
use super::safe_remove::{Expected, Removal, remove_inside};

pub(crate) const PARKED_JAR_SUFFIX: &str = ".disabled";

static LEFTOVER_TEMP_FILE: Pattern = Pattern::new(
    r"^\.karamon-(\d+-\d+-\d+-.+\.tmp(\.tmp)?|(extract|delta)-\d+-.+|(mods|assets)\.zip(\.tmp)?)$",
);
const LEGACY_ASSETS_FOLDER: &str = ".karamon-assets";

/// A mod of the game folder, enabled or not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledMod {
    pub(crate) name: String,
    pub(crate) size: u64,
    #[serde(skip_serializing_if = "Not::not")]
    pub(crate) disabled: bool,
}

/// A game folder and the places inside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameInstance {
    dir: PathBuf,
}

impl GameInstance {
    pub(crate) fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The game folder itself.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The folder of the mods.
    pub fn mods_dir(&self) -> PathBuf {
        self.dir.join("mods")
    }

    pub(crate) fn pack_disabled_mods_dir(&self) -> PathBuf {
        self.mods_dir().join("mods-disabled")
    }

    pub(crate) fn config_dir(&self) -> PathBuf {
        self.dir.join("config")
    }

    pub(crate) fn resource_packs_dir(&self) -> PathBuf {
        self.dir.join("resourcepacks")
    }

    pub(crate) fn shader_packs_dir(&self) -> PathBuf {
        self.dir.join("shaderpacks")
    }

    pub(crate) fn screenshots_dir(&self) -> PathBuf {
        self.dir.join("screenshots")
    }

    pub(crate) fn crash_reports_dir(&self) -> PathBuf {
        self.dir.join("crash-reports")
    }

    pub(crate) fn logs_dir(&self) -> PathBuf {
        self.dir.join("logs")
    }

    pub(crate) fn latest_log(&self) -> PathBuf {
        self.logs_dir().join("latest.log")
    }

    pub(crate) fn skins_dir(&self) -> PathBuf {
        self.dir.join("karamon").join("skins")
    }

    pub(crate) fn options_file(&self) -> PathBuf {
        self.dir.join("options.txt")
    }

    pub(crate) fn iris_properties(&self) -> PathBuf {
        self.config_dir().join("iris.properties")
    }

    pub(crate) fn sync_state(&self) -> PathBuf {
        self.dir.join(".karamon-sync-cache.json")
    }

    pub(crate) fn overrides_archive(&self) -> PathBuf {
        self.dir.join(".karamon-overrides.zip")
    }

    pub(crate) fn integrity_cache(&self) -> PathBuf {
        self.dir.join(".karamon-integrity-cache.json")
    }

    pub(crate) fn shader_state(&self) -> PathBuf {
        self.dir.join(".karamon-shader-state.json")
    }

    pub(crate) fn potato_state(&self) -> PathBuf {
        self.dir.join(".karamon-potato-state.json")
    }

    pub(crate) fn mod_toggles_state(&self) -> PathBuf {
        self.dir.join(".karamon-mod-toggles.json")
    }

    pub(crate) fn legacy_sodium_state(&self) -> PathBuf {
        self.dir.join(".karamon-sodium-state.json")
    }

    pub(crate) fn legacy_client_options(&self) -> PathBuf {
        self.dir.join(".karamon-client-options.json")
    }

    pub(crate) fn relative(&self, file: &Path) -> String {
        file.strip_prefix(&self.dir)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/")
    }

    pub(crate) fn temp_file(&self, label: &str) -> PathBuf {
        Self::temp_file_in(&self.dir, label)
    }

    pub(crate) fn temp_file_in(dir: &Path, label: &str) -> PathBuf {
        dir.join(format!(
            ".karamon-{}-{}-{}-{}.tmp",
            process::id(),
            files::now_ms(),
            files::next_counter(),
            files::file_name(Path::new(label))
        ))
    }

    pub(crate) fn remove_leftover_temp_files(&self) -> usize {
        [
            self.dir.clone(),
            self.mods_dir(),
            self.pack_disabled_mods_dir(),
            self.config_dir(),
            self.resource_packs_dir(),
            self.shader_packs_dir(),
        ]
        .iter()
        .flat_map(|dir| files::names_in(dir).into_iter().map(|name| dir.join(name)))
        .filter(|file| {
            let name = files::file_name(file);
            LEFTOVER_TEMP_FILE.is_match(&name) || files::is_leftover_atomic_temp(&name)
        })
        .map(|leftover| {
            let expected = if leftover.is_dir() {
                Expected::Folder
            } else {
                Expected::File
            };
            (leftover, expected)
        })
        .chain([(self.dir.join(LEGACY_ASSETS_FOLDER), Expected::Folder)])
        .filter(|(path, expected)| {
            matches!(remove_inside(&self.dir, path, *expected), Removal::Removed)
        })
        .count()
    }

    pub(crate) fn kept_overrides_archive(&self) -> Option<PathBuf> {
        Some(self.overrides_archive()).filter(|archive| archive.exists())
    }

    pub(crate) fn active_jar(&self, name: &str) -> Result<PathBuf, FileError> {
        files::resolve_inside(&self.mods_dir(), name)
    }

    pub(crate) fn parked_jar(&self, name: &str) -> Result<PathBuf, FileError> {
        files::resolve_inside(&self.mods_dir(), &format!("{name}{PARKED_JAR_SUFFIX}"))
    }

    /// Lists the mods of the folder, the disabled ones included.
    pub fn list_mods(&self) -> Vec<InstalledMod> {
        let dir = self.mods_dir();
        let mut mods: Vec<InstalledMod> = files::names_in(&dir)
            .into_iter()
            .filter_map(|file| {
                let size = files::size(&dir.join(&file)).unwrap_or(0);
                let lower = file.to_lowercase();
                if files::is_jar(&file) {
                    return Some(InstalledMod {
                        name: file,
                        size,
                        disabled: false,
                    });
                }
                lower.ends_with(".jar.disabled").then(|| InstalledMod {
                    name: file
                        .get(..file.len().saturating_sub(PARKED_JAR_SUFFIX.len()))
                        .unwrap_or(&file)
                        .to_owned(),
                    size,
                    disabled: true,
                })
            })
            .collect();
        mods.sort_by_cached_key(|installed| {
            (installed.name.to_lowercase(), installed.name.clone())
        });
        mods
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn mods_are_listed_with_the_parked_ones_marked() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(instance.pack_disabled_mods_dir()).unwrap();
        for name in ["Zoom.jar", "appleskin.jar.disabled", "notes.txt"] {
            fs::write(instance.mods_dir().join(name), "x").unwrap();
        }
        let names: Vec<_> = instance
            .list_mods()
            .into_iter()
            .map(|found| (found.name, found.disabled))
            .collect();
        assert_eq!(
            names,
            [
                ("appleskin.jar".to_owned(), true),
                ("Zoom.jar".to_owned(), false)
            ]
        );
    }

    #[test]
    fn only_leftover_temporaries_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::write(instance.temp_file("a/mods.zip"), "x").unwrap();
        fs::write(
            files::with_suffix(&instance.temp_file("mods.zip"), ".tmp"),
            "x",
        )
        .unwrap();
        fs::write(instance.sync_state(), "{}").unwrap();
        assert_eq!(instance.remove_leftover_temp_files(), 2);
        assert_eq!(files::names_in(dir.path()), [".karamon-sync-cache.json"]);
    }

    #[test]
    fn temporaries_of_older_launchers_go_too() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        let own = format!(".a.jar.{}-1.karamon-tmp", process::id());
        for name in [
            ".karamon-mods.zip",
            ".karamon-assets.zip.tmp",
            ".karamon-extract-1766000000000-Pack.zip",
            ".karamon-assets/resourcepacks/P.zip",
            "mods/.a.jar.1-2.karamon-tmp",
            &format!("mods/{own}"),
            "mods/mon.tmp",
            ".karamon-overrides.zip",
        ] {
            files::write_atomic(&dir.path().join(name), b"x").unwrap();
        }
        assert_eq!(instance.remove_leftover_temp_files(), 5);
        let mut root = files::names_in(dir.path());
        root.sort();
        assert_eq!(root, [".karamon-overrides.zip", "mods"]);
        let mut mods = files::names_in(&instance.mods_dir());
        mods.sort();
        assert_eq!(mods, [own, "mon.tmp".to_owned()]);
    }
}
