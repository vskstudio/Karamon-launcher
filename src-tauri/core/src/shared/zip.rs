use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::num::TryFromIntError;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use crc32fast::Hasher;
use flate2::read::DeflateDecoder;
use thiserror::Error;

use super::files::{self, AtPath, FileError};
use super::http::{HttpError, Transient};
use super::locked::locked;

pub(crate) const EOCD_SIGNATURE: u32 = 0x0605_4b50;
pub(crate) const EOCD_SIZE: usize = 22;
pub(crate) const ZIP64_LOCATOR_SIGNATURE: u32 = 0x0706_4b50;
pub(crate) const ZIP64_LOCATOR_SIZE: usize = 20;
pub(crate) const ZIP64_EOCD_SIGNATURE: u32 = 0x0606_4b50;
pub(crate) const ZIP64_EOCD_SIZE: usize = 56;
pub(crate) const CENTRAL_SIGNATURE: u32 = 0x0201_4b50;
const CENTRAL_HEADER_SIZE: usize = 46;
pub(crate) const LOCAL_SIGNATURE: u32 = 0x0403_4b50;
const LOCAL_HEADER_SIZE: usize = 30;
pub(crate) const MAX_COMMENT: usize = 0xffff;
pub(crate) const ZIP_TAIL_SIZE: u64 = 65_633;
pub(crate) const ZIP64_EXTRA_ID: u16 = 1;
const BUFFER_SIZE: usize = 1 << 16;

const _: () = assert!(EOCD_SIZE + MAX_COMMENT + ZIP64_LOCATOR_SIZE + ZIP64_EOCD_SIZE == 65_633);

/// Why a zip archive cannot be read or written.
#[derive(Debug, Error)]
pub enum ZipError {
    /// This archive has no directory: it is cut or not a zip.
    #[error("Archive zip invalide (fin d'archive introuvable): {0}")]
    NoEnd(String),
    /// This archive ends before the content it announces.
    #[error("Archive zip tronquée: {0}")]
    Truncated(String),
    /// The directory of this archive is damaged.
    #[error("Répertoire zip corrompu: {0}")]
    Directory(String),
    /// The entry of this name has no valid header.
    #[error("Entrée zip illisible: {0}")]
    LocalHeader(String),
    /// An entry uses a compression this launcher does not know.
    #[error("Compression zip non supportée ({method}): {name}")]
    Method {
        /// The number of the compression method.
        method: u16,
        /// The name of the entry.
        name: String,
    },
    /// An entry cannot be decompressed.
    #[error("Entrée zip corrompue: {name} ({source})")]
    Corrupt {
        /// The name of the entry.
        name: String,
        /// What the decompression answered.
        source: io::Error,
    },
    /// The entry of this name does not have the announced size.
    #[error("Entrée zip corrompue: {0} (taille inattendue)")]
    WrongSize(String),
    /// A file name does not fit in a zip archive.
    #[error("Nom trop long pour une archive zip: {name}")]
    NameTooLong {
        /// The name of the file.
        name: String,
        /// By how much the length overflows the format.
        source: TryFromIntError,
    },
    /// The file of this name grew while it was archived.
    #[error("{0} a grossi pendant la sauvegarde")]
    Grew(String),
    /// The entry of this name does not match its checksum.
    #[error("Checksum zip invalide: {0}")]
    Checksum(String),
    /// A file could not be read or written.
    #[error(transparent)]
    File(#[from] FileError),
    /// A part of the published archive could not be downloaded.
    #[error(transparent)]
    Http(#[from] HttpError),
}

impl Transient for ZipError {
    fn is_worth_retrying(&self) -> bool {
        match self {
            Self::Http(cause) => cause.is_worth_retrying(),
            Self::File(cause) => !cause.is_lasting(),
            Self::NoEnd(_)
            | Self::Truncated(_)
            | Self::Directory(_)
            | Self::LocalHeader(_)
            | Self::Method { .. }
            | Self::Corrupt { .. }
            | Self::WrongSize(_)
            | Self::NameTooLong { .. }
            | Self::Checksum(_)
            | Self::Grew(_) => false,
        }
    }

    fn retry_after(&self) -> Option<Duration> {
        if let Self::Http(cause) = self {
            cause.retry_after()
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Method {
    Stored,
    Deflated,
    Other(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ZipEntry {
    pub(crate) name: String,
    method: Method,
    pub(crate) crc: u32,
    pub(crate) compressed_size: u64,
    pub(crate) size: u64,
    pub(crate) local_header_offset: u64,
}

impl ZipEntry {
    pub(crate) fn is_directory(&self) -> bool {
        self.name.ends_with('/')
    }

    fn unreadable(&self, cause: io::Error) -> ZipError {
        match cause.downcast::<HttpError>() {
            Ok(network) => ZipError::Http(network),
            Err(source) => ZipError::Corrupt {
                name: self.name.clone(),
                source,
            },
        }
    }

    pub(crate) fn copy_from(
        &self,
        mut source: impl Read,
        out: &mut impl Write,
        target: &Path,
    ) -> Result<(), ZipError> {
        self.skip_local_header(&mut source)?;
        let compressed = source.take(self.compressed_size);
        match self.method {
            Method::Stored => self.copy_checked(compressed, out, target),
            Method::Deflated => self.copy_checked(DeflateDecoder::new(compressed), out, target),
            Method::Other(method) => Err(ZipError::Method {
                method,
                name: self.name.clone(),
            }),
        }
    }

    pub(crate) fn write_to(
        &self,
        source: impl Read,
        target: &Path,
        durability: Durability,
    ) -> Result<(), ZipError> {
        files::create_parent(target)?;
        let tmp = files::temp_path_for(target);
        let mut out = File::create(&tmp).at(&tmp)?;
        let written = self.copy_from(source, &mut out, &tmp).and_then(|()| {
            if durability == Durability::Synced {
                out.sync_all().at(&tmp)?;
            }
            Ok(files::rename(&tmp, target)?)
        });
        if written.is_err() {
            files::remove_file(&tmp)?;
        }
        written
    }

    fn skip_local_header(&self, source: &mut impl Read) -> Result<(), ZipError> {
        let unreadable = || ZipError::LocalHeader(self.name.clone());
        let mut header = [0; LOCAL_HEADER_SIZE];
        source
            .read_exact(&mut header)
            .map_err(|cause| self.unreadable(cause))?;
        if u32_at(&header, 0) != Some(LOCAL_SIGNATURE) {
            return Err(unreadable());
        }
        let name = u16_at(&header, 26).ok_or_else(unreadable)?;
        let extra = u16_at(&header, 28).ok_or_else(unreadable)?;
        let skipped = u64::from(name).saturating_add(u64::from(extra));
        io::copy(&mut source.take(skipped), &mut io::sink())
            .map(|_| ())
            .map_err(|cause| self.unreadable(cause))
    }

    fn copy_checked(
        &self,
        source: impl Read,
        out: &mut impl Write,
        target: &Path,
    ) -> Result<(), ZipError> {
        let mut source = source.take(self.size.saturating_add(1));
        let mut hasher = Hasher::new();
        let mut size: u64 = 0;
        let mut buffer = vec![0; BUFFER_SIZE];
        loop {
            let count = source
                .read(&mut buffer)
                .map_err(|cause| self.unreadable(cause))?;
            if count == 0 {
                break;
            }
            let chunk = buffer.get(..count).unwrap_or_default();
            hasher.update(chunk);
            size = size.saturating_add(u64::try_from(count).unwrap_or(0));
            out.write_all(chunk).at(target)?;
        }
        if size != self.size {
            return Err(ZipError::WrongSize(self.name.clone()));
        }
        if hasher.finalize() != self.crc {
            return Err(ZipError::Checksum(self.name.clone()));
        }
        Ok(())
    }
}

#[derive(Debug)]
pub(crate) struct ZipReader {
    path: PathBuf,
    file: Mutex<File>,
    entries: Vec<ZipEntry>,
}

impl ZipReader {
    pub(crate) fn open(path: &Path) -> Result<Self, ZipError> {
        let label = path.display().to_string();
        let mut file = File::open(path).at(path)?;
        let size = file.metadata().at(path)?.len();
        let tail_start = size.saturating_sub(ZIP_TAIL_SIZE);
        let mut read_at = |offset: u64, length: u64| -> Result<Vec<u8>, ZipError> {
            let mut bytes = Vec::new();
            file.seek(SeekFrom::Start(offset)).at(path)?;
            (&mut file).take(length).read_to_end(&mut bytes).at(path)?;
            Ok(bytes)
        };
        let tail = read_at(tail_start, ZIP_TAIL_SIZE)?;
        let location = locate_central_directory(&tail, tail_start, &label, &mut read_at)?;
        let directory = read_at(location.offset, location.size)?;
        if u64::try_from(directory.len()).ok() != Some(location.size) {
            return Err(ZipError::Truncated(label));
        }
        let entries = parse_central_directory(&directory, location.count, &label)?;
        Ok(Self {
            path: path.to_path_buf(),
            file: Mutex::new(file),
            entries,
        })
    }

    pub(crate) fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub(crate) fn entry(&self, name: &str) -> Option<&ZipEntry> {
        self.entries.iter().find(|entry| entry.name == name)
    }

    pub(crate) fn read(&self, entry: &ZipEntry) -> Result<Vec<u8>, ZipError> {
        let file = self.positioned(entry)?;
        let mut data = Vec::new();
        entry.copy_from(&*file, &mut data, &self.path)?;
        Ok(data)
    }

    pub(crate) fn extract_to(
        &self,
        entry: &ZipEntry,
        target: &Path,
        durability: Durability,
    ) -> Result<(), ZipError> {
        let file = self.positioned(entry)?;
        entry.write_to(&*file, target, durability)
    }

    fn positioned(&self, entry: &ZipEntry) -> Result<MutexGuard<'_, File>, ZipError> {
        let mut file = locked(&self.file);
        file.seek(SeekFrom::Start(entry.local_header_offset))
            .at(&self.path)?;
        Ok(file)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DirectoryLocation {
    pub(crate) count: u64,
    pub(crate) size: u64,
    pub(crate) offset: u64,
}

pub(crate) fn locate_central_directory(
    tail: &[u8],
    tail_start: u64,
    label: &str,
    mut read_at: impl FnMut(u64, u64) -> Result<Vec<u8>, ZipError>,
) -> Result<DirectoryLocation, ZipError> {
    let missing = || ZipError::NoEnd(label.to_owned());
    let last = tail.len().checked_sub(EOCD_SIZE).ok_or_else(missing)?;
    let end = (0..=last)
        .rev()
        .find(|at| u32_at(tail, *at) == Some(EOCD_SIGNATURE))
        .ok_or_else(missing)?;
    let record = tail.get(end..).unwrap_or_default();
    let count = u16_at(record, 10).ok_or_else(missing)?;
    let size = u32_at(record, 12).ok_or_else(missing)?;
    let offset = u32_at(record, 16).ok_or_else(missing)?;
    let location = DirectoryLocation {
        count: count.into(),
        size: size.into(),
        offset: offset.into(),
    };
    if count != u16::MAX && size != u32::MAX && offset != u32::MAX {
        return Ok(location);
    }
    let Some(record_offset) = end
        .checked_sub(ZIP64_LOCATOR_SIZE)
        .and_then(|at| tail.get(at..))
        .filter(|locator| u32_at(locator, 0) == Some(ZIP64_LOCATOR_SIGNATURE))
        .and_then(|locator| u64_at(locator, 8))
    else {
        return Ok(location);
    };
    let in_tail = record_offset
        .checked_sub(tail_start)
        .and_then(|at| usize::try_from(at).ok())
        .and_then(|at| tail.get(at..at.checked_add(ZIP64_EOCD_SIZE)?));
    let wide = match in_tail {
        Some(bytes) => bytes.to_vec(),
        None => read_at(record_offset, u64::try_from(ZIP64_EOCD_SIZE).unwrap_or(0))?,
    };
    if u32_at(&wide, 0) != Some(ZIP64_EOCD_SIGNATURE) {
        return Ok(location);
    }
    Ok(
        match (u64_at(&wide, 32), u64_at(&wide, 40), u64_at(&wide, 48)) {
            (Some(wide_count), Some(wide_size), Some(wide_offset)) => DirectoryLocation {
                count: wide_count,
                size: wide_size,
                offset: wide_offset,
            },
            _ => location,
        },
    )
}

pub(crate) fn parse_central_directory(
    directory: &[u8],
    count: u64,
    label: &str,
) -> Result<Vec<ZipEntry>, ZipError> {
    let mut entries = Vec::new();
    let mut rest = directory;
    for _ in 0..count {
        let (entry, next) =
            parse_entry(rest).ok_or_else(|| ZipError::Directory(label.to_owned()))?;
        entries.push(entry);
        rest = next;
    }
    Ok(entries)
}

fn parse_entry(bytes: &[u8]) -> Option<(ZipEntry, &[u8])> {
    let (header, rest) = bytes.split_at_checked(CENTRAL_HEADER_SIZE)?;
    if u32_at(header, 0)? != CENTRAL_SIGNATURE {
        return None;
    }
    let (name, rest) = rest.split_at_checked(u16_at(header, 28)?.into())?;
    let (extra, rest) = rest.split_at_checked(u16_at(header, 30)?.into())?;
    let (_, rest) = rest.split_at_checked(u16_at(header, 32)?.into())?;
    let mut wide = zip64_values(extra);
    let mut widened = |narrow: u32| {
        if narrow == u32::MAX {
            wide.next().unwrap_or_else(|| narrow.into())
        } else {
            narrow.into()
        }
    };
    let size = widened(u32_at(header, 24)?);
    let compressed_size = widened(u32_at(header, 20)?);
    let local_header_offset = widened(u32_at(header, 42)?);
    let entry = ZipEntry {
        name: String::from_utf8_lossy(name).into_owned(),
        method: match u16_at(header, 10)? {
            0 => Method::Stored,
            8 => Method::Deflated,
            other => Method::Other(other),
        },
        crc: u32_at(header, 16)?,
        compressed_size,
        size,
        local_header_offset,
    };
    Some((entry, rest))
}

fn zip64_values(extra: &[u8]) -> impl Iterator<Item = u64> {
    let mut rest = extra;
    let mut field: &[u8] = &[];
    while let (Some(id), Some(length)) = (u16_at(rest, 0), u16_at(rest, 2)) {
        let body = rest.get(4..).unwrap_or_default();
        let length = usize::from(length).min(body.len());
        let (data, next) = body.split_at(length);
        if id == ZIP64_EXTRA_ID {
            field = data;
            break;
        }
        rest = next;
    }
    field
        .as_chunks::<8>()
        .0
        .iter()
        .map(|chunk| u64::from_le_bytes(*chunk))
}

fn bytes_at<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..)?.first_chunk().copied()
}

pub(crate) fn u16_at(bytes: &[u8], offset: usize) -> Option<u16> {
    bytes_at(bytes, offset).map(u16::from_le_bytes)
}

pub(crate) fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    bytes_at(bytes, offset).map(u32::from_le_bytes)
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64> {
    bytes_at(bytes, offset).map(u64::from_le_bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Durability {
    Synced,
    #[default]
    Unsynced,
}

#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct ExtractOptions<'run> {
    pub(crate) strip_common_top_level_folder: bool,
    pub(crate) exclude: &'run [&'run str],
    pub(crate) durability: Durability,
}

pub(crate) fn extract_zip_to_dir(
    zip_path: &Path,
    dest: &Path,
    options: ExtractOptions<'_>,
) -> Result<(), ZipError> {
    let zip = ZipReader::open(zip_path)?;
    let prefix = if options.strip_common_top_level_folder {
        common_top_level_prefix(zip.entries().iter().map(|entry| entry.name.as_str()))
    } else {
        String::new()
    };
    files::create_dirs(dest)?;
    for entry in zip.entries() {
        if options
            .exclude
            .iter()
            .any(|excluded| entry.name.starts_with(excluded))
        {
            continue;
        }
        let relative = entry.name.strip_prefix(&prefix).unwrap_or(&entry.name);
        if relative.is_empty() {
            continue;
        }
        let target = files::resolve_inside(dest, relative)?;
        if entry.is_directory() {
            fs::create_dir_all(&target).at(&target)?;
        } else {
            zip.extract_to(entry, &target, options.durability)?;
        }
    }
    Ok(())
}

pub(crate) fn common_top_level_prefix<'name>(names: impl Iterator<Item = &'name str>) -> String {
    let mut prefix: Option<&str> = None;
    for name in names {
        let Some((top, _)) = name.split_once('/') else {
            return String::new();
        };
        if prefix.is_some_and(|known| known != top) {
            return String::new();
        }
        prefix = Some(top);
    }
    prefix.map_or_default(|top| format!("{top}/"))
}

pub(crate) fn normalize_entry_path(name: &str) -> String {
    let slashed = name.replace('\\', "/");
    let undotted = slashed
        .strip_prefix('.')
        .filter(|rest| rest.starts_with('/'));
    undotted
        .unwrap_or(&slashed)
        .trim_start_matches('/')
        .to_owned()
}

#[cfg(test)]
pub(crate) mod fixture {
    use std::io::{Read, Write};

    use flate2::Compression;
    use flate2::read::DeflateEncoder;

    pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = Vec::new();
        let mut directory = Vec::new();
        for (name, data) in files {
            let offset = u32::try_from(archive.len()).unwrap();
            let mut deflated = Vec::new();
            DeflateEncoder::new(*data, Compression::fast())
                .read_to_end(&mut deflated)
                .unwrap();
            let stored = deflated.len() >= data.len();
            let packed = if stored { *data } else { deflated.as_slice() };
            let method: u16 = if stored { 0 } else { 8 };
            let mut common = Vec::new();
            common.extend(method.to_le_bytes());
            common.extend([0; 4]);
            common.extend(crc32fast::hash(data).to_le_bytes());
            common.extend(u32::try_from(packed.len()).unwrap().to_le_bytes());
            common.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
            common.extend(u16::try_from(name.len()).unwrap().to_le_bytes());
            archive.extend(super::LOCAL_SIGNATURE.to_le_bytes());
            archive.extend([20, 0, 0, 8]);
            archive.extend(&common);
            archive.extend([0; 2]);
            archive.write_all(name.as_bytes()).unwrap();
            archive.write_all(packed).unwrap();
            directory.extend(super::CENTRAL_SIGNATURE.to_le_bytes());
            directory.extend([20, 0, 20, 0, 0, 8]);
            directory.extend(&common);
            directory.extend([0; 12]);
            directory.extend(offset.to_le_bytes());
            directory.write_all(name.as_bytes()).unwrap();
        }
        let offset = u32::try_from(archive.len()).unwrap();
        let count = u16::try_from(files.len()).unwrap().to_le_bytes();
        archive.extend(&directory);
        archive.extend(super::EOCD_SIGNATURE.to_le_bytes());
        archive.extend([0; 4]);
        archive.extend(count);
        archive.extend(count);
        archive.extend(u32::try_from(directory.len()).unwrap().to_le_bytes());
        archive.extend(offset.to_le_bytes());
        archive.extend([0; 2]);
        archive
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::zip_of;
    use super::*;

    fn on_disk(bytes: &[u8]) -> (tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.zip");
        fs::write(&path, bytes).unwrap();
        (dir, path)
    }

    #[test]
    fn stored_and_deflated_entries_are_read_back() {
        let long = b"karamon ".repeat(5000);
        let (_dir, path) = on_disk(&zip_of(&[
            ("court.txt", b"ab"),
            ("long.txt", &long),
            ("vide", b""),
        ]));
        let zip = ZipReader::open(&path).unwrap();
        for (name, expected) in [
            ("court.txt", &b"ab"[..]),
            ("long.txt", &long),
            ("vide", b""),
        ] {
            assert_eq!(zip.read(zip.entry(name).unwrap()).unwrap(), expected);
        }
    }

    #[test]
    fn a_damaged_entry_is_refused_and_leaves_no_file() {
        let mut bytes = zip_of(&[("a.txt", b"ab")]);
        bytes[LOCAL_HEADER_SIZE + 5] ^= 1;
        let (dir, path) = on_disk(&bytes);
        let zip = ZipReader::open(&path).unwrap();
        let done = zip.extract_to(
            &zip.entries()[0],
            &dir.path().join("sortie/a.txt"),
            Durability::Synced,
        );
        assert!(matches!(done, Err(ZipError::Checksum(_))));
        assert_eq!(files::names_in(&dir.path().join("sortie")), [""; 0]);
    }

    #[test]
    fn anything_but_a_zip_is_refused() {
        let (_dir, path) = on_disk(b"<html>");
        assert!(matches!(ZipReader::open(&path), Err(ZipError::NoEnd(_))));
        let mut cut = zip_of(&[("a.txt", b"ab")]);
        cut.drain(..10);
        let (_cut_dir, cut_path) = on_disk(&cut);
        assert!(matches!(
            ZipReader::open(&cut_path),
            Err(ZipError::Directory(_))
        ));
    }

    #[test]
    fn extraction_strips_the_shared_folder_and_skips_exclusions() {
        let (dir, path) = on_disk(&zip_of(&[("jre/bin/java", b"x"), ("jre/man/x", b"x")]));
        let dest = dir.path().join("sortie");
        let options = ExtractOptions {
            strip_common_top_level_folder: true,
            exclude: &["jre/man"],
            durability: Durability::Unsynced,
        };
        extract_zip_to_dir(&path, &dest, options).unwrap();
        assert!(dest.join("bin/java").is_file());
        assert_eq!(files::names_in(&dest), ["bin"]);
    }

    #[test]
    fn an_entry_cannot_escape_the_destination() {
        let (dir, path) = on_disk(&zip_of(&[("../hors.txt", b"x")]));
        let done = extract_zip_to_dir(&path, &dir.path().join("sortie"), ExtractOptions::default());
        assert!(matches!(done, Err(ZipError::File(FileError::Outside(_)))));
        assert!(!dir.path().join("hors.txt").exists());
    }

    #[test]
    fn entry_paths_are_normalised() {
        assert_eq!(normalize_entry_path("./mods\\a.jar"), "mods/a.jar");
        assert_eq!(normalize_entry_path("//mods/a.jar"), "mods/a.jar");
        assert_eq!(normalize_entry_path(".karamon"), ".karamon");
    }

    #[test]
    fn wide_sizes_come_from_the_zip64_field() {
        let mut extra = vec![9, 0, 2, 0, 0, 0, 1, 0, 16, 0];
        extra.extend(5_000_000_000_u64.to_le_bytes());
        extra.extend(7_u64.to_le_bytes());
        assert_eq!(zip64_values(&extra).collect::<Vec<_>>(), [5_000_000_000, 7]);
    }
}
