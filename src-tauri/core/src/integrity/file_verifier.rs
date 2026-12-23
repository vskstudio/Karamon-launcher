use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use crc32fast::Hasher;
use serde::{Deserialize, Serialize};

use super::zip_tail::{has_valid_zip_end, is_archive_name};
use crate::shared::digest::{Algorithm, file_digest};
use crate::shared::durable_file::DurableFileError;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::locked::locked;

const SAME_MOMENT_MS: f64 = 0.001;
const BUFFER_SIZE: usize = 1 << 20;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExpectedFile {
    pub(crate) size: Option<u64>,
    pub(crate) sha1: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct HashRecord {
    size: u64,
    mtime_ms: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    sha1: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    crc: Option<u32>,
}

impl HashRecord {
    fn of(meta: &Metadata) -> Self {
        Self {
            size: meta.len(),
            mtime_ms: files::modified_ms(meta),
            ..Self::default()
        }
    }

    fn describes(&self, meta: &Metadata) -> bool {
        self.size == meta.len() && (self.mtime_ms - files::modified_ms(meta)).abs() < SAME_MOMENT_MS
    }
}

#[derive(Debug, Default)]
struct State {
    records: BTreeMap<String, HashRecord>,
    hashed_now: BTreeSet<String>,
    dirty: bool,
    damaged: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verification {
    Changes,
    Everything,
}

#[derive(Debug)]
pub(crate) struct FileVerifier {
    root: PathBuf,
    cache: PathBuf,
    scope: Verification,
    state: Mutex<State>,
}

impl FileVerifier {
    pub(crate) fn new(instance: &GameInstance, scope: Verification) -> Self {
        let cache = instance.integrity_cache();
        let records = files::read(&cache)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        Self {
            root: instance.dir().to_path_buf(),
            cache,
            scope,
            state: Mutex::new(State {
                records,
                ..State::default()
            }),
        }
    }

    pub(crate) fn damaged(&self) -> Vec<String> {
        self.state().damaged.iter().cloned().collect()
    }

    pub(crate) fn untouched_files(&self) -> Vec<String> {
        self.state()
            .records
            .iter()
            .filter(|(key, record)| {
                regular_file(&self.root.join(key)).is_some_and(|meta| record.describes(&meta))
            })
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub(crate) fn is_intact(&self, path: &Path, expected: &ExpectedFile) -> bool {
        let Some(meta) = regular_file(path) else {
            return false;
        };
        let intact = self.check(path, &meta, expected);
        if !intact {
            let key = self.key(path);
            self.state().damaged.insert(key);
        }
        intact
    }

    pub(crate) fn matches_zip_entry(&self, path: &Path, size: u64, crc: u32) -> bool {
        let Some(meta) = regular_file(path).filter(|meta| meta.len() == size) else {
            return false;
        };
        if is_archive_name(&files::file_name(path)) && !has_valid_zip_end(path) {
            return false;
        }
        let trusted = self.trusted(path, &meta);
        if let Some(known) = trusted.as_ref().and_then(|record| record.crc) {
            return known == crc;
        }
        let Ok(actual) = crc32_file(path) else {
            return false;
        };
        self.store(
            path,
            HashRecord {
                crc: Some(actual),
                ..trusted.unwrap_or_else(|| HashRecord::of(&meta))
            },
        );
        actual == crc
    }

    pub(crate) fn remember(&self, path: &Path, crc: u32) {
        if let Ok(meta) = fs::metadata(path) {
            self.store(
                path,
                HashRecord {
                    crc: Some(crc),
                    ..HashRecord::of(&meta)
                },
            );
        }
    }

    pub(crate) fn forget(&self, path: &Path) {
        let key = self.key(path);
        let mut state = self.state();
        state.hashed_now.remove(&key);
        if state.records.remove(&key).is_some() {
            state.dirty = true;
        }
    }

    pub(crate) fn save(&self) -> Result<(), DurableFileError> {
        let mut state = self.state();
        if state.dirty {
            files::write_atomic(&self.cache, &serde_json::to_vec(&state.records)?)?;
            state.dirty = false;
        }
        Ok(())
    }

    fn check(&self, path: &Path, meta: &Metadata, expected: &ExpectedFile) -> bool {
        if expected.size.is_some_and(|size| size != meta.len()) {
            return false;
        }
        let archive_ok = !is_archive_name(&files::file_name(path)) || has_valid_zip_end(path);
        expected.sha1.as_ref().map_or(archive_ok, |sha1| {
            self.sha1(path, meta, !archive_ok)
                .is_some_and(|actual| actual.eq_ignore_ascii_case(sha1))
        })
    }

    fn sha1(&self, path: &Path, meta: &Metadata, rehash: bool) -> Option<String> {
        let trusted = self.trusted(path, meta).filter(|_| !rehash);
        if let Some(known) = trusted.as_ref().and_then(|record| record.sha1.clone()) {
            return Some(known);
        }
        let sha1 = file_digest(path, Algorithm::Sha1).ok()?;
        self.store(
            path,
            HashRecord {
                sha1: Some(sha1.clone()),
                ..trusted.unwrap_or_else(|| HashRecord::of(meta))
            },
        );
        Some(sha1)
    }

    fn trusted(&self, path: &Path, meta: &Metadata) -> Option<HashRecord> {
        let key = self.key(path);
        let state = self.state();
        state
            .records
            .get(&key)
            .filter(|_| self.scope == Verification::Changes || state.hashed_now.contains(&key))
            .filter(|record| record.describes(meta))
            .cloned()
    }

    fn store(&self, path: &Path, record: HashRecord) {
        let key = self.key(path);
        let mut state = self.state();
        state.hashed_now.insert(key.clone());
        state.records.insert(key, record);
        state.dirty = true;
    }

    fn state(&self) -> MutexGuard<'_, State> {
        locked(&self.state)
    }

    fn key(&self, path: &Path) -> String {
        path.strip_prefix(&self.root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/")
    }
}

fn regular_file(path: &Path) -> Option<Metadata> {
    fs::metadata(path).ok().filter(Metadata::is_file)
}

pub(crate) fn crc32_file(path: &Path) -> io::Result<u32> {
    let mut file = File::open(path)?;
    let mut hasher = Hasher::new();
    let mut buffer = vec![0; BUFFER_SIZE];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(hasher.finalize()),
            count => hasher.update(buffer.get(..count).unwrap_or_default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::zip::fixture::zip_of;

    fn instance() -> (tempfile::TempDir, GameInstance) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("mods")).unwrap();
        let instance = GameInstance::new(dir.path());
        (dir, instance)
    }

    #[test]
    fn a_cached_hash_is_trusted_until_a_full_check_is_asked() {
        let (_dir, instance) = instance();
        let file = instance.dir().join("notes.txt");
        fs::write(&file, "bonjour").unwrap();
        let crc = crc32fast::hash(b"bonjour");
        let first = FileVerifier::new(&instance, Verification::Changes);
        assert!(first.matches_zip_entry(&file, 7, crc));
        first.save().unwrap();

        let modified = fs::metadata(&file).unwrap().modified().unwrap();
        fs::write(&file, "BONJOUR").unwrap();
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(modified)
            .unwrap();

        assert!(
            FileVerifier::new(&instance, Verification::Changes).matches_zip_entry(&file, 7, crc)
        );
        assert!(
            !FileVerifier::new(&instance, Verification::Everything)
                .matches_zip_entry(&file, 7, crc)
        );
    }

    #[test]
    fn a_full_check_reads_each_file_once() {
        let (_dir, instance) = instance();
        let file = instance.dir().join("notes.txt");
        fs::write(&file, "bonjour").unwrap();
        let crc = crc32fast::hash(b"bonjour");
        let verifier = FileVerifier::new(&instance, Verification::Everything);
        assert!(verifier.matches_zip_entry(&file, 7, crc));
        let modified = fs::metadata(&file).unwrap().modified().unwrap();
        fs::write(&file, "BONJOUR").unwrap();
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        assert!(verifier.matches_zip_entry(&file, 7, crc));
        verifier.forget(&file);
        assert!(!verifier.matches_zip_entry(&file, 7, crc));
    }

    #[test]
    fn the_records_of_the_electron_launcher_are_reused() {
        let (_dir, instance) = instance();
        let file = instance.mods_dir().join("a.txt");
        fs::write(&file, "bonjour").unwrap();
        let mtime = files::modified_ms(&fs::metadata(&file).unwrap());
        fs::write(
            instance.integrity_cache(),
            format!(r#"{{"mods/a.txt":{{"size":7,"mtimeMs":{mtime},"sha1":"abc"}}}}"#),
        )
        .unwrap();
        let expected = ExpectedFile {
            size: Some(7),
            sha1: Some("ABC".to_owned()),
        };
        assert!(FileVerifier::new(&instance, Verification::Changes).is_intact(&file, &expected));
        assert!(
            !FileVerifier::new(&instance, Verification::Everything).is_intact(&file, &expected)
        );
    }

    #[test]
    fn a_truncated_jar_is_damaged_even_without_a_hash() {
        let (_dir, instance) = instance();
        let jar = instance.mods_dir().join("mod.jar");
        let whole = zip_of(&[("a", b"a")]);
        fs::write(&jar, &whole).unwrap();
        let verifier = FileVerifier::new(&instance, Verification::Changes);
        assert!(verifier.is_intact(&jar, &ExpectedFile::default()));
        fs::write(&jar, &whole[..whole.len() - 4]).unwrap();
        assert!(!verifier.is_intact(&jar, &ExpectedFile::default()));
        assert_eq!(verifier.damaged(), ["mods/mod.jar"]);
    }
}
