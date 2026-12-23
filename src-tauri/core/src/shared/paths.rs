use std::env;
use std::path::{Path, PathBuf};

const DATA_DIR_NAME: &str = ".karamon-launcher";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    root: PathBuf,
}

impl Paths {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn of_this_user() -> Self {
        Self::new(user_data_root().join(DATA_DIR_NAME))
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.root
    }

    pub fn auth_cache(&self) -> PathBuf {
        self.root.join("auth.json")
    }

    pub fn accounts_file(&self) -> PathBuf {
        self.root.join("accounts.json")
    }

    pub fn config_file(&self) -> PathBuf {
        self.root.join("config.json")
    }

    pub(crate) fn horizon_dir(&self) -> PathBuf {
        self.root.join("horizon")
    }

    pub(crate) fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub(crate) fn libraries_dir(&self) -> PathBuf {
        self.root.join("libraries")
    }

    pub(crate) fn assets_dir(&self) -> PathBuf {
        self.root.join("assets")
    }

    pub(crate) fn cache_dir(&self) -> PathBuf {
        self.root.join("cache")
    }

    pub fn wiki_cache_dir(&self) -> PathBuf {
        self.cache_dir().join("wiki")
    }

    pub fn updates_dir(&self) -> PathBuf {
        self.root.join("updates")
    }

    pub fn stats_file(&self) -> PathBuf {
        self.root.join("stats.json")
    }

    pub fn backups_dir(&self) -> PathBuf {
        self.root.join("backups")
    }

    pub fn reports_dir(&self) -> PathBuf {
        self.root.join("reports")
    }

    pub fn launcher_log(&self) -> PathBuf {
        self.root.join("logs").join("launcher.log")
    }

    pub fn pack_versions_file(&self) -> PathBuf {
        self.root.join("pack-versions.json")
    }

    pub(crate) fn instance_dir(&self, name: &str) -> PathBuf {
        self.root.join("instances").join(name)
    }

    pub(crate) fn java_runtime_dir(&self, major: u32) -> PathBuf {
        self.root.join("runtime").join(format!("jre-{major}"))
    }

    pub(crate) fn natives_dir(&self, version_id: &str) -> PathBuf {
        self.versions_dir().join(version_id).join("natives")
    }
}

pub(crate) fn home_dir() -> PathBuf {
    env::home_dir().unwrap_or_default()
}

pub fn official_minecraft_dir() -> PathBuf {
    if cfg!(target_os = "macos") {
        user_data_root().join("minecraft")
    } else if cfg!(windows) {
        user_data_root().join(".minecraft")
    } else {
        home_dir().join(".minecraft")
    }
}

pub(crate) fn user_data_root() -> PathBuf {
    if cfg!(target_os = "macos") {
        home_dir().join("Library").join("Application Support")
    } else if cfg!(windows) {
        home_dir().join("AppData").join("Roaming")
    } else {
        env::var_os("XDG_CONFIG_HOME")
            .filter(|dir| !dir.is_empty())
            .map_or_else(|| home_dir().join(".config"), PathBuf::from)
    }
}
