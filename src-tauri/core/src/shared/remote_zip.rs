use std::cell::Cell;
use std::collections::HashMap;
use std::io::{self, Read};
use std::path::Path;

use super::http::{Deadlines, HttpClient, HttpError, Span, is_strong_etag, with_network_retries};
use super::zip::{
    ZIP_TAIL_SIZE, ZipEntry, ZipError, locate_central_directory, parse_central_directory,
};

#[derive(Debug)]
pub struct RemoteZip<'http> {
    http: &'http HttpClient,
    url: String,
    entries: Vec<ZipEntry>,
    size: u64,
    etag: String,
    span_ends: HashMap<u64, u64>,
}

impl<'http> RemoteZip<'http> {
    pub fn open(http: &'http HttpClient, url: &str) -> Result<Self, ZipError> {
        let tail = http.get_range(url, Span::Suffix(ZIP_TAIL_SIZE), None)?;
        if !is_strong_etag(&tail.etag) {
            return Err(ZipError::Http(HttpError::RangeUnsupported(format!(
                "Pas d'ETag forte pour {url}: lecture partielle impossible"
            ))));
        }
        let tail_length = u64::try_from(tail.body.len()).unwrap_or(u64::MAX);
        let tail_start = tail.total.saturating_sub(tail_length);
        let read_at = |offset: u64, length: u64| -> Result<Vec<u8>, ZipError> {
            let cached = offset
                .checked_sub(tail_start)
                .and_then(|from| usize::try_from(from).ok())
                .zip(usize::try_from(length).ok())
                .and_then(|(from, length)| tail.body.get(from..from.checked_add(length)?));
            if let Some(bytes) = cached {
                return Ok(bytes.to_vec());
            }
            let span = Span::Slice {
                start: offset,
                end: offset.saturating_add(length).saturating_sub(1),
            };
            Ok(http.get_range(url, span, Some(&tail.etag))?.body)
        };
        let location = locate_central_directory(&tail.body, tail_start, url, read_at)?;
        let entries = parse_central_directory(
            &read_at(location.offset, location.size)?,
            location.count,
            url,
        )?;
        let mut offsets: Vec<u64> = entries
            .iter()
            .map(|entry| entry.local_header_offset)
            .collect();
        offsets.sort_unstable();
        let ends = offsets.iter().skip(1).copied().chain([location.offset]);
        let span_ends = offsets
            .iter()
            .copied()
            .zip(ends.map(|next| next.saturating_sub(1)))
            .collect();
        Ok(Self {
            http,
            url: url.to_owned(),
            entries,
            size: tail.total,
            etag: tail.etag,
            span_ends,
        })
    }

    pub fn entries(&self) -> &[ZipEntry] {
        &self.entries
    }

    pub fn size(&self) -> u64 {
        self.size
    }

    pub fn etag(&self) -> &str {
        &self.etag
    }

    pub fn bytes_for<'entry>(&self, entries: impl IntoIterator<Item = &'entry ZipEntry>) -> u64 {
        entries
            .into_iter()
            .map(|entry| {
                self.span_end(entry)
                    .saturating_sub(entry.local_header_offset)
                    .saturating_add(1)
            })
            .fold(0, u64::saturating_add)
    }

    pub fn extract_to(
        &self,
        entry: &ZipEntry,
        target: &Path,
        durable: bool,
        on_bytes: &(dyn Fn(i64) + Sync),
    ) -> Result<(), ZipError> {
        let span = Span::Slice {
            start: entry.local_header_offset,
            end: self.span_end(entry),
        };
        let counted = Cell::new(0_i64);
        with_network_retries(
            || {
                let opened = self.http.open_range(
                    &self.url,
                    span,
                    Some(&self.etag),
                    Deadlines::default(),
                )?;
                let source = Counted {
                    inner: opened.body,
                    on_bytes: |count| {
                        counted.set(i64::saturating_add(counted.get(), count));
                        on_bytes(count);
                    },
                };
                entry.write_to(source, target, durable)
            },
            || on_bytes(counted.take().saturating_neg()),
        )
    }

    fn span_end(&self, entry: &ZipEntry) -> u64 {
        self.span_ends
            .get(&entry.local_header_offset)
            .copied()
            .unwrap_or(entry.local_header_offset)
    }
}

struct Counted<R, F> {
    inner: R,
    on_bytes: F,
}

impl<R: Read, F: FnMut(i64)> Read for Counted<R, F> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buffer)?;
        (self.on_bytes)(i64::try_from(count).unwrap_or(0));
        Ok(count)
    }
}

#[cfg(test)]
mod tests {
    use super::super::http::test_server::{Reply, serve};
    use super::super::zip::fixture::zip_of;
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

    #[test]
    fn one_entry_is_fetched_without_the_rest() {
        let filler: Vec<u8> = (0..300_000_u32)
            .flat_map(|index| (index.wrapping_mul(2_654_435_761)).to_le_bytes())
            .collect();
        let archive = zip_of(&[("gros.bin", &filler), ("mods/a.jar", b"contenu du mod")]);
        let served = archive.clone();
        let cuts = AtomicUsize::new(0);
        let origin = serve(move |seen| {
            let mut reply = Reply::ranged(seen, &served, "\"v1\"");
            if reply.body.len() < 1000 && cuts.fetch_add(1, Ordering::Relaxed) == 0 {
                reply.announced = Some(reply.body.len());
                reply.body.truncate(35);
            }
            reply
        });
        let http = HttpClient::for_local_tests();
        let zip = RemoteZip::open(&http, &format!("{origin}/mods.zip")).unwrap();
        assert_eq!(zip.size(), u64::try_from(archive.len()).unwrap());
        let entry = zip
            .entries()
            .iter()
            .find(|entry| entry.name == "mods/a.jar")
            .unwrap();
        let received = AtomicI64::new(0);
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("a.jar");
        zip.extract_to(entry, &target, false, &|count| {
            received.fetch_add(count, Ordering::Relaxed);
        })
        .unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"contenu du mod");
        assert_eq!(
            u64::try_from(received.into_inner()).unwrap(),
            zip.bytes_for([entry])
        );
    }

    #[test]
    fn a_weak_etag_rules_partial_reads_out() {
        let archive = zip_of(&[("a", b"b")]);
        let origin = serve(move |seen| Reply::ranged(seen, &archive, "W/\"v1\""));
        let http = HttpClient::for_local_tests();
        assert!(matches!(
            RemoteZip::open(&http, &origin),
            Err(ZipError::Http(HttpError::RangeUnsupported(_)))
        ));
    }

    #[test]
    fn a_republished_archive_is_noticed() {
        let archive = zip_of(&[("a", b"b")]);
        let calls = AtomicUsize::new(0);
        let origin = serve(move |seen| {
            let etag = if calls.fetch_add(1, Ordering::Relaxed) == 0 {
                "\"v1\""
            } else {
                "\"v2\""
            };
            Reply::ranged(seen, &archive, etag)
        });
        let http = HttpClient::for_local_tests();
        let zip = RemoteZip::open(&http, &origin).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let done = zip.extract_to(&zip.entries()[0], &dir.path().join("a"), false, &|_| {});
        assert!(matches!(done, Err(ZipError::Http(HttpError::Changed(_)))));
    }
}
