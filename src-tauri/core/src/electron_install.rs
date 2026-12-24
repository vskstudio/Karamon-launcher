use std::path::Path;
use std::process::Command;

use crate::shared::files::{self, AtPath, FileError};

const PROGRAM_DIR: &str = "Programs/karamon-launcher";
const UNINSTALLER: &str = "Uninstall Karamon Launcher.exe";
const KEEP_EVERYTHING_ELSE: &[&str] = &["/S", "/KEEP_APP_DATA", "/currentuser", "--keep-shortcuts"];

/// Uninstalls the former Electron launcher, and keeps the data and shortcuts.
///
/// Returns whether there was one to uninstall. `local_app_data` is the Windows
/// folder of the same name.
///
/// # Errors
///
/// Returns [`FileError::Io`] when its uninstaller does not start.
pub fn remove_electron_program(local_app_data: &Path) -> Result<bool, FileError> {
    let uninstaller = local_app_data.join(PROGRAM_DIR).join(UNINSTALLER);
    if !files::is_file(&uninstaller) {
        return Ok(false);
    }
    Command::new(&uninstaller)
        .args(KEEP_EVERYTHING_ELSE)
        .status()
        .at(&uninstaller)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;

    #[test]
    fn nothing_runs_without_an_electron_install() {
        let local_app_data = TempDir::new().unwrap();
        assert!(!remove_electron_program(local_app_data.path()).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn the_uninstaller_is_told_to_keep_the_player_data_and_the_shortcuts() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;

        let local_app_data = TempDir::new().unwrap();
        let program = local_app_data.path().join(PROGRAM_DIR);
        fs::create_dir_all(&program).unwrap();
        let uninstaller = program.join(UNINSTALLER);
        fs::write(&uninstaller, "#!/bin/sh\necho \"$@\" > \"$0.asked\"\n").unwrap();
        fs::set_permissions(&uninstaller, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(remove_electron_program(local_app_data.path()).unwrap());
        assert_eq!(
            files::read_text(&files::with_suffix(&uninstaller, ".asked")).unwrap(),
            "/S /KEEP_APP_DATA /currentuser --keep-shortcuts\n"
        );
    }
}
