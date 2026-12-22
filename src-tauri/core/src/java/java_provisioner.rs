use std::env::consts::ARCH;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use thiserror::Error;

use super::JavaDetector;
use super::java_runtime::{JAVA_EXECUTABLE, executables_under, probe};
use crate::shared::child_process::without_console;
use crate::shared::feedback::Feedback;
use crate::shared::files::{self, FileError};
use crate::shared::http::{Download, HttpClient, HttpError};
use crate::shared::identity::JAVA_MAJOR;
use crate::shared::paths::Paths;
use crate::shared::zip::{ExtractOptions, ZipError, extract_zip_to_dir};

const ADOPTIUM_API: &str = "https://api.adoptium.net/v3/assets/latest";
const ADOPTIUM_RESPONSE_TIMEOUT: Duration = Duration::from_secs(600);
const SHA256_HEX_LENGTH: usize = 64;

#[derive(Debug, Error)]
pub enum JavaError {
    #[error(
        "Java {JAVA_MAJOR} requis et non détecté. Installe-le depuis adoptium.net puis relance le launcher."
    )]
    UnsupportedSystem,
    #[error("Aucune archive Java {JAVA_MAJOR} disponible chez Adoptium pour cette architecture.")]
    NoArchive,
    #[error("Adoptium n'a pas fourni de somme de contrôle SHA256 : téléchargement refusé.")]
    NoChecksum,
    #[error("Extraction de Java {JAVA_MAJOR} impossible : {0}")]
    Unpack(String),
    #[error("Extraction terminée mais {JAVA_EXECUTABLE} introuvable dans le runtime.")]
    NotInRuntime,
    #[error("Le runtime extrait n'est pas Java {JAVA_MAJOR} (détecté: {}).", found.map_or_else(|| "?".to_owned(), |major| major.to_string()))]
    WrongMajor { found: Option<u32> },
    #[error("tar indisponible : {0}")]
    Tar(#[from] io::Error),
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    File(#[from] FileError),
    #[error(transparent)]
    Zip(#[from] ZipError),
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

#[derive(Debug)]
pub struct JavaProvisioner {
    http: Arc<HttpClient>,
    detector: Arc<JavaDetector>,
    runtime_root: PathBuf,
    cache_dir: PathBuf,
}

impl JavaProvisioner {
    pub fn new(paths: &Paths, http: Arc<HttpClient>, detector: Arc<JavaDetector>) -> Self {
        Self {
            http,
            detector,
            runtime_root: paths.java_runtime_dir(JAVA_MAJOR),
            cache_dir: paths.cache_dir(),
        }
    }

    pub fn ensure(&self, configured: &str, feedback: Feedback<'_>) -> Result<PathBuf, JavaError> {
        let configured =
            Some(PathBuf::from(configured)).filter(|path| !path.as_os_str().is_empty());
        if let Some(java) = configured
            .into_iter()
            .chain(self.managed_java())
            .find(|java| major_of(java) == Some(JAVA_MAJOR))
        {
            return Ok(java);
        }
        if let Some(java) = self
            .detector
            .detect()
            .into_iter()
            .find(|java| java.major == JAVA_MAJOR)
        {
            return Ok(PathBuf::from(java.path));
        }
        let installed = self.install(PLATFORM.ok_or(JavaError::UnsupportedSystem)?, feedback)?;
        self.detector.invalidate();
        Ok(installed)
    }

    fn install(
        &self,
        platform: AdoptiumPlatform,
        feedback: Feedback<'_>,
    ) -> Result<PathBuf, JavaError> {
        feedback.status(format!(
            "Recherche de Java {JAVA_MAJOR} (Adoptium Temurin)..."
        ));
        let assets = self.http.get_json(&api_url(platform.os))?;
        let Asset { binary, version } =
            pick_archive(assets, platform.archive_ext).ok_or(JavaError::NoArchive)?;
        let label = version
            .semver
            .or(version.openjdk_version)
            .unwrap_or_else(|| "inconnu".to_owned());
        feedback.status(format!(
            "Téléchargement de Java {JAVA_MAJOR} ({label}, ~45 Mo)..."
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
                sha256: &checksum,
                label: &format!("Java {JAVA_MAJOR}"),
                response_timeout: Some(ADOPTIUM_RESPONSE_TIMEOUT),
                on_progress: Some(&|fraction| feedback.progress(fraction)),
                ..Download::default()
            },
        )?;

        feedback.status(format!("Extraction de Java {JAVA_MAJOR}..."));
        self.unpack(&archive, platform.archive_ext)?;
        files::remove_file(&archive)?;

        let java = self.managed_java().ok_or(JavaError::NotInRuntime)?;
        let found = major_of(&java);
        if found != Some(JAVA_MAJOR) {
            return Err(JavaError::WrongMajor { found });
        }
        feedback.status(format!("Java {JAVA_MAJOR} prêt."));
        Ok(java)
    }

    fn unpack(&self, archive: &Path, archive_ext: &str) -> Result<(), JavaError> {
        files::remove_tree(&self.runtime_root)?;
        files::create_dirs(&self.runtime_root)?;
        if archive_ext == ".zip" {
            extract_zip_to_dir(archive, &self.runtime_root, ExtractOptions::default())?;
            return Ok(());
        }
        let mut tar = Command::new("tar");
        tar.arg("-xzf")
            .arg(archive)
            .arg("-C")
            .arg(&self.runtime_root);
        let output = without_console(&mut tar).output()?;
        if output.status.success() {
            Ok(())
        } else {
            Err(JavaError::Unpack(
                String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            ))
        }
    }

    fn managed_java(&self) -> Option<PathBuf> {
        executables_under(&self.runtime_root).into_iter().next()
    }
}

fn api_url(os: &str) -> String {
    let arch = if ARCH == "aarch64" { "aarch64" } else { "x64" };
    format!(
        "{ADOPTIUM_API}/{JAVA_MAJOR}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    )
}

fn major_of(java: &Path) -> Option<u32> {
    probe(java).map(|install| install.major)
}

fn is_sha256(text: &str) -> bool {
    text.len() == SHA256_HEX_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit())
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

    #[test]
    fn a_checksum_is_64_hexadecimal_digits() {
        assert!(is_sha256(&"aF".repeat(32)));
        assert!(!is_sha256(&"zz".repeat(32)));
        assert!(!is_sha256("ab"));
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
        );
        let kept = provisioner
            .ensure(java.to_str().unwrap(), Feedback::new(&|_| {}, &|_| {}))
            .unwrap();
        assert_eq!(kept, java);
    }
}
