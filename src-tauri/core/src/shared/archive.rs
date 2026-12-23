use std::io;
use std::path::Path;
use std::process::Command;

use thiserror::Error;

use super::child_process::without_console;
use super::files::{self, FileError};
use super::zip::{ExtractOptions, ZipError, extract_zip_to_dir};

/// Why an archive could not be unpacked.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// The `tar` program of the system does not start.
    #[error("tar indisponible : {0}")]
    Tar(#[from] io::Error),
    /// `tar` refused the archive with this message.
    #[error("{0}")]
    Refused(String),
    /// A file could not be read or written.
    #[error(transparent)]
    File(#[from] FileError),
    /// The zip archive is damaged.
    #[error(transparent)]
    Zip(#[from] ZipError),
}

pub(crate) fn unpack(archive: &Path, dir: &Path) -> Result<(), ArchiveError> {
    files::replace_tree(dir, |partial| unpack_into(archive, partial))
}

fn unpack_into(archive: &Path, dir: &Path) -> Result<(), ArchiveError> {
    files::create_dirs(dir)?;
    if archive
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
    {
        extract_zip_to_dir(archive, dir, ExtractOptions::default())?;
        return Ok(());
    }
    let mut tar = Command::new("tar");
    tar.arg("-xzf").arg(archive).arg("-C").arg(dir);
    let output = without_console(&mut tar).output()?;
    if output.status.success() {
        Ok(())
    } else {
        Err(ArchiveError::Refused(
            String::from_utf8_lossy(&output.stderr).trim().to_owned(),
        ))
    }
}
