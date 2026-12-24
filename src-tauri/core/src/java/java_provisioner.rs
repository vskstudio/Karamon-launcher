use std::env::consts::ARCH;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use super::JavaDetector;
use super::java_runtime::{CHOSEN_JAVA_TIMEOUT, JAVA_EXECUTABLE, executables_under, probe};
use crate::shared::archive::{ArchiveError, unpack};
use crate::shared::digest::{Checksum, is_sha256};
use crate::shared::feedback::Feedback;
use crate::shared::files::{self, FileError};
use crate::shared::http::{Download, HttpClient, HttpError};
use crate::shared::paths::Paths;

const ADOPTIUM_API: &str = "https://api.adoptium.net/v3/assets/latest";
const ADOPTIUM_RESPONSE_TIMEOUT: Duration = Duration::from_secs(600);

/// Why no suitable Java could be prepared, worded for the player.
#[derive(Debug, Error)]
pub enum JavaError {
    /// No runtime of this major version is offered for this system.
    #[error(
        "Java {0} requis et non détecté. Installe-le depuis adoptium.net puis relance le launcher."
    )]
    UnsupportedSystem(u32),
    /// Adoptium has no archive of this major version for this processor.
    #[error("Aucune archive Java {0} disponible chez Adoptium pour cette architecture.")]
    NoArchive(u32),
    /// Adoptium gave no SHA-256 digest, so its archive is not trusted.
    #[error("Adoptium n'a pas fourni de somme de contrôle SHA256 : téléchargement refusé.")]
    NoChecksum,
    /// The archive could not be unpacked.
    #[error("Extraction de Java {major} impossible : {source}")]
    Unpack {
        /// The Java major version of the archive.
        major: u32,
        /// Why the unpacking failed.
        source: ArchiveError,
    },
    /// The unpacked runtime has no Java program.
    #[error("Extraction terminée mais {JAVA_EXECUTABLE} introuvable dans le runtime.")]
    NotInRuntime,
    /// The unpacked runtime is another Java than the one asked for.
    #[error("Le runtime extrait n'est pas Java {expected} (détecté: {}).", found.map_or_else(|| "?".to_owned(), |major| major.to_string()))]
    WrongMajor {
        /// The major version asked for.
        expected: u32,
        /// The major version found, if the program told it.
        found: Option<u32>,
    },
    /// Adoptium could not be reached or the download failed.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// The runtime could not be written to the disk.
    #[error(transparent)]
    File(#[from] FileError),
}

#[derive(Debug, Clone, Copy)]
struct AdoptiumPlatform {
    os: &'static str,
    archive_ext: &'static str,
}

const PLATFORM: Option<AdoptiumPlatform> = if cfg!(windows) {
    Some(AdoptiumPlatform {
        os: "windows",
        archive_ext: ".zip",
    })
} else if cfg!(target_os = "linux") {
    Some(AdoptiumPlatform {
        os: "linux",
        archive_ext: ".tar.gz",
    })
} else if cfg!(target_os = "macos") {
    Some(AdoptiumPlatform {
        os: "mac",
        archive_ext: ".tar.gz",
    })
} else {
    None
};

#[derive(Debug, Deserialize)]
struct Asset {
    binary: Binary,
    version: Version,
}

#[derive(Debug, Deserialize)]
struct Binary {
    package: Package,
}

#[derive(Debug, Deserialize)]
struct Package {
    link: String,
    name: String,
    checksum: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Version {
    semver: Option<String>,
    openjdk_version: Option<String>,
}

/// Finds a suitable Java, or installs one from Adoptium.
#[derive(Debug)]
pub struct JavaProvisioner {
    http: Arc<HttpClient>,
    detector: Arc<JavaDetector>,
    major: u32,
    runtime_root: PathBuf,
    cache_dir: PathBuf,
}

impl JavaProvisioner {
    /// Provides Java `major`, from `detector` first and from Adoptium otherwise.
    pub fn new(
        paths: &Paths,
        http: Arc<HttpClient>,
        detector: Arc<JavaDetector>,
        major: u32,
    ) -> Self {
        Self {
            http,
            detector,
            major,
            runtime_root: paths.java_runtime_dir(major),
            cache_dir: paths.cache_dir(),
        }
    }

    #[must_use]
    pub(crate) fn for_major(&self, paths: &Paths, major: u32) -> Self {
        Self::new(
            paths,
            Arc::clone(&self.http),
            Arc::clone(&self.detector),
            major,
        )
    }

    pub(crate) fn ensure(
        &self,
        configured: &str,
        feedback: Feedback<'_>,
    ) -> Result<PathBuf, JavaError> {
        let configured =
            Some(PathBuf::from(configured)).filter(|path| !path.as_os_str().is_empty());
        if let Some(java) = configured
            .into_iter()
            .chain(self.managed_java())
            .find(|java| major_of(java) == Some(self.major))
        {
            return Ok(java);
        }
        if let Some(java) = self
            .detector
            .detect()
            .into_iter()
            .find(|java| java.major == self.major)
        {
            return Ok(PathBuf::from(java.path));
        }
        let installed = self.install(
            PLATFORM.ok_or(JavaError::UnsupportedSystem(self.major))?,
            feedback,
        )?;
        self.detector.invalidate();
        Ok(installed)
    }

    fn install(
        &self,
        platform: AdoptiumPlatform,
        feedback: Feedback<'_>,
    ) -> Result<PathBuf, JavaError> {
        let major = self.major;
        feedback.status(format!("Recherche de Java {major} (Adoptium Temurin)..."));
        let assets = self.http.get_json(&api_url(platform.os, major))?;
        let Asset { binary, version } =
            pick_archive(assets, platform.archive_ext).ok_or(JavaError::NoArchive(major))?;
        let label = version
            .semver
            .or(version.openjdk_version)
            .unwrap_or_else(|| "inconnu".to_owned());
        feedback.status(format!(
            "Téléchargement de Java {major} ({label}, ~45 Mo)..."
        ));
        let checksum = binary
            .package
            .checksum
            .filter(|sum| is_sha256(sum))
            .ok_or(JavaError::NoChecksum)?;

        let archive = self
            .cache_dir
            .join(files::file_name(Path::new(&binary.package.name)));
        self.http.download(
            &binary.package.link,
            &archive,
            Download {
                checksum: Checksum::sha256(&checksum),
                label: &format!("Java {major}"),
                response_timeout: Some(ADOPTIUM_RESPONSE_TIMEOUT),
                on_progress: Some(&|fraction| feedback.progress(fraction)),
                ..Download::default()
            },
        )?;

        feedback.status(format!("Extraction de Java {major}..."));
        unpack(&archive, &self.runtime_root)
            .map_err(|source| JavaError::Unpack { major, source })?;
        files::remove_file(&archive)?;

        let java = self.managed_java().ok_or(JavaError::NotInRuntime)?;
        let found = major_of(&java);
        if found != Some(major) {
            return Err(JavaError::WrongMajor {
                expected: major,
                found,
            });
        }
        feedback.status(format!("Java {major} prêt."));
        Ok(java)
    }

    fn managed_java(&self) -> Option<PathBuf> {
        executables_under(&self.runtime_root).into_iter().next()
    }
}

fn api_url(os: &str, major: u32) -> String {
    let arch = if ARCH == "aarch64" { "aarch64" } else { "x64" };
    format!(
        "{ADOPTIUM_API}/{major}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    )
}

fn major_of(java: &Path) -> Option<u32> {
    probe(java, CHOSEN_JAVA_TIMEOUT).map(|install| install.major)
}

fn pick_archive(assets: Vec<Asset>, archive_ext: &str) -> Option<Asset> {
    assets.into_iter().find(|asset| {
        asset
            .binary
            .package
            .name
            .to_lowercase()
            .ends_with(archive_ext)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> Vec<Asset> {
        serde_json::from_str(
            r#"[
                {"binary":{"package":{"link":"https://a/x.msi","name":"x.msi"}},"version":{"semver":"21.0.5+11"}},
                {"binary":{"package":{"link":"https://a/x.zip","name":"X.ZIP","checksum":"ab"}},"version":{}}
            ]"#,
        )
        .unwrap()
    }

    #[test]
    fn only_an_archive_of_this_system_is_picked() {
        assert_eq!(
            pick_archive(assets(), ".zip").unwrap().binary.package.link,
            "https://a/x.zip"
        );
        assert!(pick_archive(assets(), ".tar.gz").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn the_configured_java_is_kept_when_it_is_the_right_one() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let home = tempfile::tempdir().unwrap();
        let java = home.path().join("java");
        fs::write(&java, "#!/bin/sh\necho 'openjdk version \"21.0.5\"' >&2\n").unwrap();
        fs::set_permissions(&java, fs::Permissions::from_mode(0o755)).unwrap();
        let provisioner = JavaProvisioner::new(
            &Paths::new(home.path()),
            Arc::new(HttpClient::for_local_tests()),
            Arc::new(JavaDetector::new(Vec::new())),
            21,
        );
        let kept = provisioner
            .ensure(java.to_str().unwrap(), Feedback::new(&|_| {}, &|_| {}))
            .unwrap();
        assert_eq!(kept, java);
    }
}
