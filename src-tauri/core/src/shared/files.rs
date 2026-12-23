use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use thiserror::Error;

use super::pattern::Pattern;

/// Why a file or a folder resisted.
#[derive(Debug, Error)]
pub enum FileError {
    /// The system refused the operation.
    #[error("{}", describe(path, source))]
    Io {
        /// What the operation was about.
        path: PathBuf,
        /// What the system answered.
        source: io::Error,
    },
    /// This relative path leaves the folder it belongs to.
    #[error("Chemin refusé (path traversal): {0}")]
    Outside(String),
}

impl FileError {
    pub(crate) fn is_missing(&self) -> bool {
        matches!(self, Self::Io { source, .. } if source.kind() == ErrorKind::NotFound)
    }

    pub(crate) fn is_lasting(&self) -> bool {
        match self {
            Self::Io { source, .. } => {
                is_disk_full(source) || source.kind() == ErrorKind::ReadOnlyFilesystem
            }
            Self::Outside(_) => true,
        }
    }
}

fn is_disk_full(cause: &io::Error) -> bool {
    matches!(
        cause.kind(),
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded
    )
}

fn describe(path: &Path, cause: &io::Error) -> String {
    if is_disk_full(cause) {
        DISK_FULL.to_owned()
    } else {
        format!("{} : {cause}", path.display())
    }
}

pub(crate) trait AtPath<T> {
    fn at(self, path: &Path) -> Result<T, FileError>;
}

impl<T> AtPath<T> for io::Result<T> {
    fn at(self, path: &Path) -> Result<T, FileError> {
        self.map_err(|source| FileError::Io {
            path: path.to_path_buf(),
            source,
        })
    }
}

const DISK_FULL: &str =
    "Il n'y a plus de place sur le disque. Libère au moins 5 Go, puis réessaie.";
const RENAME_RETRY_DELAYS: &[Duration] = &[
    Duration::from_millis(100),
    Duration::from_millis(300),
    Duration::from_secs(1),
    Duration::from_secs(2),
];
const WINDOWS_SHARING_VIOLATION: i32 = 32;
const WINDOWS_LOCK_VIOLATION: i32 = 33;

static ATOMIC_TEMP: Pattern = Pattern::new(r"^\..+\.(\d+)-\d+\.karamon-tmp$");
static COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn next_counter() -> u64 {
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

/// Reads a whole file.
///
/// # Errors
///
/// Returns [`FileError::Io`] when the file is missing or resists.
pub fn read(path: &Path) -> Result<Vec<u8>, FileError> {
    fs::read(path).at(path)
}

pub(crate) fn read_text(path: &Path) -> Result<String, FileError> {
    Ok(String::from_utf8_lossy(&read(path)?).into_owned())
}

/// Creates a folder and its parents. An existing folder is fine.
///
/// # Errors
///
/// Returns [`FileError::Io`] when a folder cannot be created.
pub fn create_dirs(dir: &Path) -> Result<(), FileError> {
    fs::create_dir_all(dir).at(dir)
}

pub(crate) fn create_parent(path: &Path) -> Result<(), FileError> {
    path.parent().map_or(Ok(()), create_dirs)
}

pub(crate) fn remove_file(path: &Path) -> Result<(), FileError> {
    match fs::remove_file(path) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(cause).at(path),
        _ => Ok(()),
    }
}

/// Deletes a file or a whole folder. A missing one is fine.
///
/// A link is deleted, never what it points to.
///
/// # Errors
///
/// Returns [`FileError::Io`] when something resists.
pub fn remove_tree(path: &Path) -> Result<(), FileError> {
    let removed = match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => fs::remove_dir_all(path),
        Ok(_) => fs::remove_file(path),
        Err(cause) => Err(cause),
    };
    match removed {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(cause).at(path),
        _ => Ok(()),
    }
}

pub(crate) fn replace_tree<T, E: From<FileError>>(
    dir: &Path,
    fill: impl FnOnce(&Path) -> Result<T, E>,
) -> Result<T, E> {
    remove_abandoned_partials(dir)?;
    let partial = temp_path_for(dir);
    let replaced = fill(&partial).and_then(|filled| {
        remove_tree(dir)?;
        rename(&partial, dir)?;
        Ok(filled)
    });
    if replaced.is_err() {
        remove_tree(&partial)?;
    }
    replaced
}

fn remove_abandoned_partials(dir: &Path) -> Result<(), FileError> {
    let own = format!(".{}.", file_name(dir));
    let parent = dir.parent().unwrap_or(dir);
    for name in names_in(parent) {
        if name.starts_with(&own) && is_leftover_atomic_temp(&name) {
            remove_tree(&parent.join(name))?;
        }
    }
    Ok(())
}

pub(crate) fn rename(from: &Path, to: &Path) -> Result<(), FileError> {
    for &delay in RENAME_RETRY_DELAYS {
        match fs::rename(from, to) {
            Err(cause) if is_held_by_another_program(&cause) => thread::sleep(delay),
            done => return done.at(from),
        }
    }
    fs::rename(from, to).at(from)
}

fn is_held_by_another_program(cause: &io::Error) -> bool {
    cfg!(windows)
        && (cause.kind() == ErrorKind::PermissionDenied
            || matches!(
                cause.raw_os_error(),
                Some(WINDOWS_SHARING_VIOLATION | WINDOWS_LOCK_VIOLATION)
            ))
}

pub(crate) fn copy(from: &Path, to: &Path) -> Result<(), FileError> {
    fs::copy(from, to).at(from).map(|_| ())
}

pub(crate) fn size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|meta| meta.len())
}

pub(crate) fn is_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

pub(crate) fn modified_ms(meta: &fs::Metadata) -> f64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |elapsed| {
            let seconds = u32::try_from(elapsed.as_secs()).unwrap_or(u32::MAX);
            f64::from(seconds) * 1000.0 + f64::from(elapsed.subsec_nanos()) / 1_000_000.0
        })
}

pub(crate) fn clock_ms(stamp: u64) -> f64 {
    let whole = |part: u64| f64::from(u32::try_from(part).unwrap_or(u32::MAX));
    whole(stamp / 1000) * 1000.0 + whole(stamp % 1000)
}

/// The current time, in milliseconds since 1970.
pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

pub(crate) fn names_in(dir: &Path) -> Vec<String> {
    fs::read_dir(dir).map_or_else(
        |_| Vec::new(),
        |entries| {
            entries
                .filter_map(Result::ok)
                .map(|entry| entry.file_name().to_string_lossy().into_owned())
                .collect()
        },
    )
}

/// A file of a folder shown to the player, with its size and date.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedFile {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) size: u64,
    pub(crate) mtime: f64,
}

pub(crate) fn listed(path: &Path) -> Result<ListedFile, FileError> {
    let meta = fs::metadata(path).at(path)?;
    Ok(ListedFile {
        name: file_name(path),
        path: path.to_path_buf(),
        size: meta.len(),
        mtime: modified_ms(&meta),
    })
}

pub(crate) fn newest_first(dir: &Path, accepts: impl Fn(&str) -> bool) -> Vec<ListedFile> {
    let mut found: Vec<ListedFile> = names_in(dir)
        .into_iter()
        .filter(|name| accepts(name))
        .map(|name| dir.join(name))
        .filter(|path| is_file(path))
        .filter_map(|path| listed(&path).ok())
        .collect();
    found.sort_by(|left, right| right.mtime.total_cmp(&left.mtime));
    found
}

pub(crate) fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

pub(crate) fn is_jar(file_name: &str) -> bool {
    file_name.to_lowercase().ends_with(".jar")
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut full: OsString = path.as_os_str().to_owned();
    full.push(suffix);
    PathBuf::from(full)
}

pub(crate) fn temp_path_for(target: &Path) -> PathBuf {
    let name = format!(
        ".{}.{}-{}.karamon-tmp",
        file_name(target),
        process::id(),
        next_counter()
    );
    target.with_file_name(name)
}

pub(crate) fn is_leftover_atomic_temp(name: &str) -> bool {
    ATOMIC_TEMP
        .captures(name)
        .and_then(|captures| captures.get(1))
        .is_some_and(|pid| pid.as_str() != process::id().to_string())
}

/// Replaces a file at once: readers see the old content or the new one.
///
/// The folder is created if needed, and a link keeps pointing to the file.
///
/// # Errors
///
/// Returns [`FileError::Io`] when the new content cannot be written. The old
/// file is then intact.
pub fn write_atomic(target: &Path, data: &[u8]) -> Result<(), FileError> {
    create_parent(target)?;
    let real = fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let tmp = temp_path_for(&real);
    let written = File::create(&tmp)
        .and_then(|mut file| file.write_all(data).and_then(|()| file.sync_all()))
        .at(target)
        .and_then(|()| rename(&tmp, &real));
    if written.is_err() {
        remove_file(&tmp)?;
    }
    written
}

pub(crate) fn sync_file(path: &Path) -> Result<(), FileError> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .and_then(|file| file.sync_all())
        .at(path)
}

pub(crate) fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, FileError> {
    let refused = || FileError::Outside(relative.to_owned());
    let mut target = root.to_path_buf();
    let mut depth: usize = 0;
    let relative = if cfg!(windows) {
        relative.replace('\\', "/")
    } else {
        relative.to_owned()
    };
    for component in Path::new(&relative).components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => {
                target.push(part);
                depth = depth.saturating_add(1);
            }
            Component::ParentDir => {
                depth = depth.checked_sub(1).ok_or_else(refused)?;
                target.pop();
            }
            Component::RootDir | Component::Prefix(_) => return Err(refused()),
        }
    }
    Ok(target)
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn an_atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a/config.json");
        write_atomic(&target, b"un").unwrap();
        write_atomic(&target, b"deux").unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"deux");
        assert_eq!(names_in(target.parent().unwrap()), ["config.json"]);
    }

    #[cfg(unix)]
    #[test]
    fn an_atomic_write_keeps_the_link_of_the_player() {
        let dir = tempfile::tempdir().unwrap();
        let real = dir.path().join("ailleurs/options.txt");
        write_atomic(&real, b"un").unwrap();
        let link = dir.path().join("options.txt");
        symlink(&real, &link).unwrap();
        write_atomic(&link, b"deux").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"deux");
    }

    #[test]
    fn a_folder_is_only_replaced_by_a_complete_one() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("pack");
        write_atomic(&folder.join("ancien"), b"1").unwrap();
        fs::create_dir(dir.path().join(".pack.0-1.karamon-tmp")).unwrap();
        let cut: Result<(), FileError> = replace_tree(&folder, |partial| {
            write_atomic(&partial.join("nouveau"), b"2")?;
            Err(FileError::Outside("coupure".to_owned()))
        });
        assert!(cut.is_err());
        assert_eq!(names_in(&folder), ["ancien"]);
        replace_tree(&folder, |partial| {
            write_atomic(&partial.join("nouveau"), b"2")
        })
        .unwrap();
        assert_eq!(names_in(&folder), ["nouveau"]);
        assert_eq!(names_in(dir.path()), ["pack"]);
    }

    #[test]
    fn a_full_disk_is_said_plainly_and_lasts() {
        let full: Result<(), _> = Err(io::Error::from(ErrorKind::StorageFull));
        let cause = full.at(Path::new("/jeu/a")).unwrap_err();
        assert!(cause.is_lasting());
        assert_eq!(cause.to_string(), DISK_FULL);
        let refused: Result<(), _> = Err(io::Error::from(ErrorKind::PermissionDenied));
        assert!(!refused.at(Path::new("/jeu/a")).unwrap_err().is_lasting());
    }

    #[test]
    fn a_path_cannot_leave_its_folder() {
        let root = Path::new("/jeu");
        assert_eq!(
            resolve_inside(root, "a/./b/../c").unwrap(),
            Path::new("/jeu/a/c")
        );
        for path in ["../x", "a/../../x", "/etc/passwd"] {
            assert!(
                matches!(resolve_inside(root, path), Err(FileError::Outside(_))),
                "{path}"
            );
        }
    }
}
