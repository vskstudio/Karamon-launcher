use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use thiserror::Error;

use crate::shared::files::{self, AtPath, FileError};
use crate::shared::http::{Download, HttpClient, HttpError};

const RESPONSE_TIMEOUT: Duration = Duration::from_mins(1);

type Refusal = Box<dyn Error + Send + Sync>;

/// Why a new launcher version could not be installed.
#[derive(Debug, Error)]
pub enum UpdateError {
    /// The new version could not be downloaded.
    #[error(transparent)]
    Http(#[from] HttpError),
    /// The new version could not be written to the disk.
    #[error(transparent)]
    File(#[from] FileError),
    /// The signature of the new version is wrong.
    #[error("mise à jour refusée, signature invalide : {0}")]
    Refused(#[source] Refusal),
}

/// A new launcher version to download.
#[derive(Debug, Clone, Copy)]
pub struct Installer<'release> {
    /// The version, which names the file kept on the disk.
    pub version: &'release str,
    /// Where the installer is.
    pub url: &'release str,
}

impl Installer<'_> {
    /// Downloads the installer, unless a verified one is already there.
    ///
    /// Installers of other versions are deleted. A file that `verify` refuses never
    /// stays on the disk.
    ///
    /// # Errors
    ///
    /// Returns [`UpdateError::Http`] when the download fails,
    /// [`UpdateError::Refused`] when `verify` refuses it, and [`UpdateError::File`]
    /// when `updates_dir` resists.
    pub fn fetch<E: Into<Refusal>>(
        self,
        http: &HttpClient,
        updates_dir: &Path,
        verify: impl Fn(&[u8]) -> Result<(), E>,
    ) -> Result<PathBuf, UpdateError> {
        let name = format!("installer-{}", self.version);
        let installer = updates_dir.join(&name);
        for stale in files::names_in(updates_dir) {
            if stale != name {
                files::remove_tree(&updates_dir.join(stale))?;
            }
        }
        if files::is_file(&installer) && verify(&files::read(&installer)?).is_ok() {
            return Ok(installer);
        }
        http.download(
            self.url,
            &installer,
            Download {
                label: &name,
                response_timeout: Some(RESPONSE_TIMEOUT),
                ..Download::default()
            },
        )?;
        if let Err(cause) = verify(&files::read(&installer)?) {
            files::remove_file(&installer)?;
            return Err(UpdateError::Refused(cause.into()));
        }
        Ok(installer)
    }
}

/// Replaces a program at once and keeps its permissions.
///
/// # Errors
///
/// Returns [`FileError::Io`] when the new program cannot be written. The old one
/// is then intact.
pub fn replace_program(program: &Path, bytes: &[u8]) -> Result<(), FileError> {
    let next = files::with_suffix(program, ".tmp");
    let replaced = fs::write(&next, bytes)
        .at(&next)
        .and_then(|()| files::sync_file(&next))
        .and_then(|()| {
            fs::metadata(program)
                .and_then(|current| fs::set_permissions(&next, current.permissions()))
                .at(program)
        })
        .and_then(|()| files::rename(&next, program));
    if replaced.is_err() {
        files::remove_file(&next)?;
    }
    replaced
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tempfile::TempDir;

    use super::*;
    use crate::shared::http::test_server::{Reply, serve};

    fn signed(bytes: &[u8]) -> Result<(), io::Error> {
        if bytes.starts_with(b"signed") {
            Ok(())
        } else {
            Err(io::Error::other("mauvaise clé"))
        }
    }

    struct Release {
        dir: TempDir,
        url: String,
        downloads: Arc<AtomicUsize>,
    }

    impl Release {
        fn serving(body: &'static str) -> Self {
            let downloads = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&downloads);
            let origin = serve(move |seen| {
                if seen.method == "GET" {
                    counted.fetch_add(1, Ordering::SeqCst);
                }
                Reply::ok(body)
            });
            Self {
                dir: TempDir::new().unwrap(),
                url: format!("{origin}/setup.exe"),
                downloads,
            }
        }

        fn fetch(&self, version: &str) -> Result<PathBuf, UpdateError> {
            Installer {
                version,
                url: &self.url,
            }
            .fetch(&HttpClient::for_local_tests(), self.dir.path(), signed)
        }
    }

    #[test]
    fn a_finished_download_is_kept_until_another_version_comes() {
        let release = Release::serving("signed v2");
        let first = release.fetch("2.1.0").unwrap();
        assert_eq!(files::read(&first).unwrap(), b"signed v2");
        let downloads = release.downloads.load(Ordering::SeqCst);
        assert_eq!(release.fetch("2.1.0").unwrap(), first);
        assert_eq!(release.downloads.load(Ordering::SeqCst), downloads);

        release.fetch("2.2.0").unwrap();
        assert_eq!(files::names_in(release.dir.path()), ["installer-2.2.0"]);
    }

    #[test]
    fn a_damaged_installer_is_downloaded_again() {
        let release = Release::serving("signed v2");
        fs::write(release.dir.path().join("installer-2.1.0"), "sig").unwrap();
        let installer = release.fetch("2.1.0").unwrap();
        assert_eq!(files::read(&installer).unwrap(), b"signed v2");
    }

    #[test]
    fn an_installer_with_a_wrong_signature_never_stays_on_disk() {
        let release = Release::serving("tampered");
        let refused = release.fetch("2.1.0").unwrap_err();
        assert!(matches!(refused, UpdateError::Refused(_)));
        assert_eq!(files::names_in(release.dir.path()), Vec::<String>::new());
    }

    #[cfg(unix)]
    #[test]
    fn the_program_is_replaced_whole_or_not_at_all() {
        let dir = TempDir::new().unwrap();
        let program = dir.path().join("Karamon.AppImage");
        assert!(replace_program(&program, b"new").is_err());
        assert_eq!(files::names_in(dir.path()), Vec::<String>::new());

        fs::write(&program, "old").unwrap();
        let mut permissions = fs::metadata(&program).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&program, permissions).unwrap();
        replace_program(&program, b"new").unwrap();
        assert_eq!(files::read(&program).unwrap(), b"new");
        assert!(fs::metadata(&program).unwrap().permissions().readonly());
        assert_eq!(files::names_in(dir.path()), ["Karamon.AppImage"]);
    }
}
