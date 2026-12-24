use std::fs::{self, File};
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crc32fast::Hasher;
use flate2::Compression;
use flate2::write::DeflateEncoder;
use jiff::ZonedDateTime;

use super::files::{AtPath, FileError};
use super::zip::{
    CENTRAL_SIGNATURE, EOCD_SIGNATURE, LOCAL_SIGNATURE, ZIP64_EOCD_SIGNATURE, ZIP64_EXTRA_ID,
    ZIP64_LOCATOR_SIGNATURE, ZipError,
};

const UTF8_NAMES: u16 = 0x0800;
const FIRST_DOS_DAY: u16 = 0x21;
const STORED: u16 = 0;
const DEFLATED: u16 = 8;
const VERSION_DEFAULT: u16 = 20;
const VERSION_ZIP64: u16 = 45;
const DIRECTORY_ATTRIBUTE: u32 = 0x10;
const CRC_OFFSET: u64 = 14;
const LOCAL_HEADER_SIZE: u64 = 30;
const EXTRA_HEADER_SIZE: u64 = 4;
const SIZE_NEEDING_ZIP64: u64 = 0xf000_0000;
const BUFFER_SIZE: usize = 1 << 16;

#[derive(Debug)]
struct Written {
    name: String,
    method: u16,
    time: u16,
    date: u16,
    crc: u32,
    compressed_size: u64,
    size: u64,
    offset: u64,
    wide: bool,
}

#[derive(Debug)]
pub(crate) struct ZipWriter {
    path: PathBuf,
    out: BufWriter<File>,
    entries: Vec<Written>,
}

impl ZipWriter {
    pub(crate) fn create(path: &Path) -> Result<Self, ZipError> {
        Ok(Self {
            path: path.to_path_buf(),
            out: BufWriter::new(File::create(path).at(path)?),
            entries: Vec::new(),
        })
    }

    pub(crate) fn add_directory(&mut self, source: &Path, name: &str) -> Result<(), ZipError> {
        let modified = fs::metadata(source).and_then(|meta| meta.modified());
        let entry = self.new_entry(format!("{name}/"), STORED, modified.at(source)?)?;
        self.append(&local_header(&entry)?)?;
        self.entries.push(entry);
        Ok(())
    }

    pub(crate) fn add_file(&mut self, source: &Path, name: &str) -> Result<(), ZipError> {
        let mut file = File::open(source).at(source)?;
        let meta = file.metadata().at(source)?;
        let modified = meta.modified().at(source)?;
        let mut entry = self.new_entry(name.to_owned(), DEFLATED, modified)?;
        entry.wide = meta.len() >= SIZE_NEEDING_ZIP64;
        self.append(&local_header(&entry)?)?;

        let mut crc = Hasher::new();
        let mut deflate = DeflateEncoder::new(&mut self.out, Compression::default());
        let mut buffer = vec![0; BUFFER_SIZE];
        loop {
            let read = file.read(&mut buffer).at(source)?;
            let chunk = buffer.get(..read).unwrap_or_default();
            if chunk.is_empty() {
                break;
            }
            crc.update(chunk);
            deflate.write_all(chunk).at(&self.path)?;
        }
        deflate.try_finish().at(&self.path)?;
        entry.crc = crc.finalize();
        entry.size = deflate.total_in();
        entry.compressed_size = deflate.total_out();
        drop(deflate);
        self.fill_sizes(&entry)?;
        self.entries.push(entry);
        Ok(())
    }

    pub(crate) fn finish(mut self) -> Result<(), ZipError> {
        let start = self.position()?;
        let mut directory = Vec::new();
        for entry in &self.entries {
            directory.extend(central_header(entry)?);
        }
        self.append(&directory)?;
        let end = self.position()?;
        self.append(&end_records(
            u64::try_from(self.entries.len()).unwrap_or(u64::MAX),
            start,
            end,
        ))?;
        let written = self
            .out
            .flush()
            .and_then(|()| self.out.get_ref().sync_all());
        Ok(written.at(&self.path)?)
    }

    fn new_entry(
        &mut self,
        name: String,
        method: u16,
        modified: SystemTime,
    ) -> Result<Written, ZipError> {
        let (time, date) = dos_time(modified);
        Ok(Written {
            offset: self.position()?,
            name,
            method,
            time,
            date,
            crc: 0,
            compressed_size: 0,
            size: 0,
            wide: false,
        })
    }

    fn fill_sizes(&mut self, entry: &Written) -> Result<(), ZipError> {
        let header = entry.offset.saturating_add(CRC_OFFSET);
        if entry.wide {
            self.write_at(header, &entry.crc.to_le_bytes())?;
            let extra = entry
                .offset
                .saturating_add(LOCAL_HEADER_SIZE)
                .saturating_add(u64::from(name_length(entry)?))
                .saturating_add(EXTRA_HEADER_SIZE);
            return self.write_at(
                extra,
                &[
                    entry.size.to_le_bytes(),
                    entry.compressed_size.to_le_bytes(),
                ]
                .concat(),
            );
        }
        let (Some(compressed), Some(size)) = (narrow(entry.compressed_size), narrow(entry.size))
        else {
            return Err(ZipError::Grew(entry.name.clone()));
        };
        let fields = [
            entry.crc.to_le_bytes(),
            compressed.to_le_bytes(),
            size.to_le_bytes(),
        ];
        self.write_at(header, &fields.concat())
    }

    fn position(&mut self) -> Result<u64, FileError> {
        self.out.stream_position().at(&self.path)
    }

    fn append(&mut self, bytes: &[u8]) -> Result<(), ZipError> {
        Ok(self.out.write_all(bytes).at(&self.path)?)
    }

    fn write_at(&mut self, offset: u64, bytes: &[u8]) -> Result<(), ZipError> {
        let written: io::Result<u64> = self
            .out
            .seek(SeekFrom::Start(offset))
            .and_then(|_| self.out.write_all(bytes))
            .and_then(|()| self.out.seek(SeekFrom::End(0)));
        written.at(&self.path)?;
        Ok(())
    }
}

fn narrow(value: u64) -> Option<u32> {
    u32::try_from(value).ok().filter(|value| *value < u32::MAX)
}

fn name_length(entry: &Written) -> Result<u16, ZipError> {
    u16::try_from(entry.name.len()).map_err(|source| ZipError::NameTooLong {
        name: entry.name.clone(),
        source,
    })
}

fn local_header(entry: &Written) -> Result<Vec<u8>, ZipError> {
    let (version, sizes, extra_length) = if entry.wide {
        (VERSION_ZIP64, u32::MAX, 20_u16)
    } else {
        (VERSION_DEFAULT, 0, 0)
    };
    let mut header = Vec::new();
    header.extend(LOCAL_SIGNATURE.to_le_bytes());
    for field in [version, UTF8_NAMES, entry.method, entry.time, entry.date] {
        header.extend(field.to_le_bytes());
    }
    for field in [0, sizes, sizes] {
        header.extend(field.to_le_bytes());
    }
    header.extend(name_length(entry)?.to_le_bytes());
    header.extend(extra_length.to_le_bytes());
    header.extend(entry.name.as_bytes());
    if entry.wide {
        header.extend(ZIP64_EXTRA_ID.to_le_bytes());
        header.extend(16_u16.to_le_bytes());
        header.extend([0; 16]);
    }
    Ok(header)
}

fn central_header(entry: &Written) -> Result<Vec<u8>, ZipError> {
    let mut wide = Vec::new();
    let mut field = |value: u64| {
        narrow(value).unwrap_or_else(|| {
            wide.extend(value.to_le_bytes());
            u32::MAX
        })
    };
    let size = field(entry.size);
    let compressed_size = field(entry.compressed_size);
    let offset = field(entry.offset);
    let mut extra = Vec::new();
    if !wide.is_empty() {
        extra.extend(ZIP64_EXTRA_ID.to_le_bytes());
        extra.extend(u16::try_from(wide.len()).unwrap_or(0).to_le_bytes());
        extra.extend(&wide);
    }
    let version = if extra.is_empty() {
        VERSION_DEFAULT
    } else {
        VERSION_ZIP64
    };
    let attributes = if entry.name.ends_with('/') {
        DIRECTORY_ATTRIBUTE
    } else {
        0
    };

    let mut header = Vec::new();
    header.extend(CENTRAL_SIGNATURE.to_le_bytes());
    for part in [
        VERSION_ZIP64,
        version,
        UTF8_NAMES,
        entry.method,
        entry.time,
        entry.date,
    ] {
        header.extend(part.to_le_bytes());
    }
    for part in [entry.crc, compressed_size, size] {
        header.extend(part.to_le_bytes());
    }
    header.extend(name_length(entry)?.to_le_bytes());
    header.extend(u16::try_from(extra.len()).unwrap_or(0).to_le_bytes());
    header.extend([0; 6]);
    header.extend(attributes.to_le_bytes());
    header.extend(offset.to_le_bytes());
    header.extend(entry.name.as_bytes());
    header.extend(extra);
    Ok(header)
}

fn end_records(count: u64, start: u64, end: u64) -> Vec<u8> {
    let size = end.saturating_sub(start);
    let short_count = u16::try_from(count).ok().filter(|count| *count < u16::MAX);
    let mut records = Vec::new();
    let (count, size, start) =
        if let (Some(few), Some(small), Some(near)) = (short_count, narrow(size), narrow(start)) {
            (few, small, near)
        } else {
            records.extend(ZIP64_EOCD_SIGNATURE.to_le_bytes());
            records.extend(44_u64.to_le_bytes());
            records.extend(VERSION_ZIP64.to_le_bytes());
            records.extend(VERSION_ZIP64.to_le_bytes());
            records.extend([0; 8]);
            for field in [count, count, size, start] {
                records.extend(field.to_le_bytes());
            }
            records.extend(ZIP64_LOCATOR_SIGNATURE.to_le_bytes());
            records.extend([0; 4]);
            records.extend(end.to_le_bytes());
            records.extend(1_u32.to_le_bytes());
            (u16::MAX, u32::MAX, u32::MAX)
        };
    records.extend(EOCD_SIGNATURE.to_le_bytes());
    records.extend([0; 4]);
    records.extend(count.to_le_bytes());
    records.extend(count.to_le_bytes());
    records.extend(size.to_le_bytes());
    records.extend(start.to_le_bytes());
    records.extend([0; 2]);
    records
}

fn dos_time(modified: SystemTime) -> (u16, u16) {
    let Ok(modified) = ZonedDateTime::try_from(modified) else {
        return (0, FIRST_DOS_DAY);
    };
    let years = u32::try_from(modified.year().saturating_sub(1980)).unwrap_or(0);
    let part = |value: i8| u32::from(value.unsigned_abs());
    let time = (part(modified.hour()) << 11)
        | (part(modified.minute()) << 5)
        | (part(modified.second()) / 2);
    let date = (years << 9) | (part(modified.month()) << 5) | part(modified.day());
    let field = |value: u32| u16::try_from(value).unwrap_or(0);
    (field(time), field(date))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::zip::ZipReader;

    #[test]
    fn wide_headers_are_read_back() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.zip");
        let mut zip = ZipWriter::create(&path).unwrap();
        let mut entry = zip
            .new_entry("été.mca".to_owned(), STORED, SystemTime::now())
            .unwrap();
        entry.wide = true;
        zip.append(&local_header(&entry).unwrap()).unwrap();
        zip.append(b"monde").unwrap();
        entry.crc = crc32fast::hash(b"monde");
        entry.size = 5;
        entry.compressed_size = 5;
        zip.fill_sizes(&entry).unwrap();
        zip.entries.push(entry);
        zip.finish().unwrap();
        let read = ZipReader::open(&path).unwrap();
        assert_eq!(read.read(&read.entries()[0]).unwrap(), b"monde");
    }

    #[test]
    fn a_directory_past_the_short_limits_gets_its_wide_end() {
        assert_eq!(end_records(2, 10, 30).len(), 22);
        assert_eq!(end_records(70_000, 10, 30).len(), 98);
        assert_eq!(end_records(2, 5_000_000_000, 5_000_000_030).len(), 98);
    }
}
