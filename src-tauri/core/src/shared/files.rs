use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use thiserror::Error;

use super::pattern::Pattern;

#[derive(Debug, Error)]
pub enum FileError {
    #[error("{} : {source}", path.display())]
    Io { path: PathBuf, source: io::Error },
    #[error("Chemin refusé (path traversal): {0}")]
    Outside(String),
}

impl FileError {
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Io { source, .. } if source.kind() == ErrorKind::NotFound)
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

static ATOMIC_TEMP: Pattern = Pattern::new(r"^\..+\.(\d+)-\d+\.karamon-tmp$");
static COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn next_counter() -> u64 {
    COUNTER.fetch_add(1, Ordering::Relaxed)
}

pub fn read(path: &Path) -> Result<Vec<u8>, FileError> {
    fs::read(path).at(path)
}

pub fn read_text(path: &Path) -> Result<String, FileError> {
    Ok(String::from_utf8_lossy(&read(path)?).into_owned())
}

pub fn create_dirs(dir: &Path) -> Result<(), FileError> {
    fs::create_dir_all(dir).at(dir)
}

pub fn create_parent(path: &Path) -> Result<(), FileError> {
    path.parent().map_or(Ok(()), create_dirs)
}

pub fn remove_file(path: &Path) -> Result<(), FileError> {
    match fs::remove_file(path) {
        Err(cause) if cause.kind() != ErrorKind::NotFound => Err(cause).at(path),
        _ => Ok(()),
    }
}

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

pub fn rename(from: &Path, to: &Path) -> Result<(), FileError> {
    fs::rename(from, to).at(from)
}

pub fn copy(from: &Path, to: &Path) -> Result<(), FileError> {
    fs::copy(from, to).at(from).map(|_| ())
}

pub fn size(path: &Path) -> Option<u64> {
    fs::metadata(path).ok().map(|meta| meta.len())
}

pub fn is_file(path: &Path) -> bool {
    fs::metadata(path).is_ok_and(|meta| meta.is_file())
}

pub fn modified_ms(meta: &fs::Metadata) -> f64 {
    meta.modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0.0, |elapsed| {
            let seconds = u32::try_from(elapsed.as_secs()).unwrap_or(u32::MAX);
            f64::from(seconds) * 1000.0 + f64::from(elapsed.subsec_nanos()) / 1_000_000.0
        })
}

pub fn clock_ms(stamp: u64) -> f64 {
    let whole = |part: u64| f64::from(u32::try_from(part).unwrap_or(u32::MAX));
    whole(stamp / 1000) * 1000.0 + whole(stamp % 1000)
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

pub fn names_in(dir: &Path) -> Vec<String> {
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

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListedFile {
    pub name: String,
    pub path: PathBuf,
    pub size: u64,
    pub mtime: f64,
}

pub fn listed(path: &Path) -> Result<ListedFile, FileError> {
    let meta = fs::metadata(path).at(path)?;
    Ok(ListedFile {
        name: file_name(path),
        path: path.to_path_buf(),
        size: meta.len(),
        mtime: modified_ms(&meta),
    })
}

pub fn newest_first(dir: &Path, accepts: impl Fn(&str) -> bool) -> Vec<ListedFile> {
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

pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_default(|name| name.to_string_lossy().into_owned())
}

pub fn is_jar(file_name: &str) -> bool {
    file_name.to_lowercase().ends_with(".jar")
}

pub fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut full: OsString = path.as_os_str().to_owned();
    full.push(suffix);
    PathBuf::from(full)
}

pub fn temp_path_for(target: &Path) -> PathBuf {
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

pub fn write_atomic(target: &Path, data: &[u8]) -> Result<(), FileError> {
    create_parent(target)?;
    let tmp = temp_path_for(target);
    let written = File::create(&tmp)
        .and_then(|mut file| file.write_all(data).and_then(|()| file.sync_all()))
        .and_then(|()| fs::rename(&tmp, target))
        .at(target);
    if written.is_err() {
        remove_file(&tmp)?;
    }
    written
}

pub fn sync_file(path: &Path) -> Result<(), FileError> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .and_then(|file| file.sync_all())
        .at(path)
}

pub fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, FileError> {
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
