use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

use crate::shared::zip::{
    CENTRAL_SIGNATURE, EOCD_SIGNATURE, EOCD_SIZE, MAX_COMMENT, ZIP64_LOCATOR_SIGNATURE,
    ZIP64_LOCATOR_SIZE, u16_at, u32_at,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ZipEnd {
    Zip64,
    Empty,
    CentralDirectoryAt(u64),
}

pub(crate) fn has_valid_zip_end(path: &Path) -> bool {
    check(path).unwrap_or(false)
}

pub(crate) fn is_archive_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    [".jar", ".zip"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}

fn check(path: &Path) -> io::Result<bool> {
    let mut file = File::open(path)?;
    let size = file.metadata()?.len();
    let window = u64::try_from(EOCD_SIZE.saturating_add(MAX_COMMENT)).unwrap_or(u64::MAX);
    let tail_start = size.saturating_sub(window);
    let mut tail = Vec::new();
    file.seek(SeekFrom::Start(tail_start))?;
    (&mut file).take(window).read_to_end(&mut tail)?;
    match find_zip_end(&tail, tail_start) {
        None => Ok(false),
        Some(ZipEnd::Zip64 | ZipEnd::Empty) => Ok(true),
        Some(ZipEnd::CentralDirectoryAt(offset)) => {
            let mut head = [0; 4];
            file.seek(SeekFrom::Start(offset))?;
            file.read_exact(&mut head)?;
            Ok(u32::from_le_bytes(head) == CENTRAL_SIGNATURE)
        }
    }
}

fn find_zip_end(tail: &[u8], tail_start: u64) -> Option<ZipEnd> {
    let last = tail.len().checked_sub(EOCD_SIZE)?;
    (0..=last)
        .rev()
        .find_map(|at| zip_end_at(tail, tail_start, at))
}

fn zip_end_at(tail: &[u8], tail_start: u64, at: usize) -> Option<ZipEnd> {
    let record = tail.get(at..)?;
    if u32_at(record, 0)? != EOCD_SIGNATURE {
        return None;
    }
    if EOCD_SIZE.saturating_add(u16_at(record, 20)?.into()) > record.len() {
        return None;
    }
    let (size, offset) = (u32_at(record, 12)?, u32_at(record, 16)?);
    if size == u32::MAX || offset == u32::MAX {
        let locator = at.checked_sub(ZIP64_LOCATOR_SIZE)?;
        return (u32_at(tail, locator)? == ZIP64_LOCATOR_SIGNATURE).then_some(ZipEnd::Zip64);
    }
    let end_of_directory = u64::from(offset).saturating_add(size.into());
    if end_of_directory > tail_start.saturating_add(u64::try_from(at).ok()?) {
        return None;
    }
    Some(if size == 0 {
        ZipEnd::Empty
    } else {
        ZipEnd::CentralDirectoryAt(offset.into())
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::shared::zip::fixture::zip_of;

    #[test]
    fn a_truncated_or_zeroed_archive_has_no_valid_end() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("mod.jar");
        let whole = zip_of(&[("a.txt", b"bonjour"), ("b.txt", b"salut")]);
        fs::write(&file, &whole).unwrap();
        assert!(has_valid_zip_end(&file));

        fs::write(&file, &whole[..whole.len() - 10]).unwrap();
        assert!(!has_valid_zip_end(&file));

        fs::write(&file, vec![0; whole.len()]).unwrap();
        assert!(!has_valid_zip_end(&file));

        let mut hollow = whole.clone();
        let directory = whole.len() - EOCD_SIZE - 2 * (46 + 5);
        hollow[directory] = 0;
        fs::write(&file, hollow).unwrap();
        assert!(!has_valid_zip_end(&file));

        assert!(!has_valid_zip_end(&dir.path().join("absent.jar")));
    }

    #[test]
    fn an_empty_archive_is_valid() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("vide.zip");
        fs::write(&file, zip_of(&[])).unwrap();
        assert!(has_valid_zip_end(&file));
    }

    #[test]
    fn only_jars_and_zips_are_archives() {
        assert!(is_archive_name("Mod.JAR") && is_archive_name("pack.zip"));
        assert!(!is_archive_name("shader.txt") && !is_archive_name("mod.jar.disabled"));
    }
}
