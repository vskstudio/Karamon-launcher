use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

pub(crate) const REDIRECTED: &str = "dossier redirigé hors de Karamon";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Expected {
    File,
    Folder,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Removal {
    Removed,
    Absent,
    Foreign(&'static str),
    Failed(String),
}

pub(crate) fn remove_inside(root: &Path, target: &Path, expected: Expected) -> Removal {
    let target: &Path = &target.components().collect::<PathBuf>();
    let meta = match fs::symlink_metadata(target) {
        Ok(meta) => meta,
        Err(cause) if cause.kind() == ErrorKind::NotFound => return Removal::Absent,
        Err(cause) => return Removal::Failed(cause.to_string()),
    };
    if meta.is_symlink() {
        return Removal::Foreign("lien symbolique");
    }
    let as_expected = match expected {
        Expected::File => meta.is_file(),
        Expected::Folder => meta.is_dir(),
    };
    if !as_expected {
        return Removal::Foreign("remplacé par autre chose");
    }
    let removed = is_really_inside(root, target.parent().unwrap_or(root)).and_then(|inside| {
        if !inside {
            return Err(io::Error::other(REDIRECTED));
        }
        match expected {
            Expected::File => fs::remove_file(target),
            Expected::Folder => fs::remove_dir_all(target),
        }
    });
    removed.map_or_else(
        |cause| Removal::Failed(cause.to_string()),
        |()| Removal::Removed,
    )
}

pub(crate) fn is_really_inside(root: &Path, dir: &Path) -> io::Result<bool> {
    Ok(fs::canonicalize(dir)?.starts_with(fs::canonicalize(root)?))
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_link_to_an_outside_folder_is_seen_even_with_a_trailing_slash() {
        let dir = tempfile::tempdir().unwrap();
        let (outside, root) = (dir.path().join("dehors"), dir.path().join("jeu"));
        fs::create_dir_all(outside.join("monde")).unwrap();
        fs::create_dir(&root).unwrap();
        symlink(&outside, root.join("pack")).unwrap();
        assert_eq!(
            remove_inside(&root, &root.join("pack/"), Expected::Folder),
            Removal::Foreign("lien symbolique")
        );
        assert!(outside.join("monde").is_dir());
    }
}
