use std::cmp::Reverse;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use super::PackError;
use super::pack_description::{ASSETS_ZIP, AssetGroup, MODS_ZIP, PackDescription};
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::github_pack::pack_asset_url;
use crate::shared::http::{Download, HttpClient, HttpError, Progress, RequestOptions, fraction};
use crate::shared::parallel;
use crate::shared::remote_zip::RemoteZip;
use crate::shared::zip::{ZipEntry, ZipError, ZipReader, common_top_level_prefix};

const ARCHIVE_RESPONSE_TIMEOUT: Duration = Duration::from_mins(20);
const PARALLEL_LOOSE_DOWNLOADS: usize = 8;
const PARALLEL_RANGED_READS: usize = 4;
const NOT_FOUND: u16 = 404;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ArchiveName {
    Mods,
    Assets,
}

#[derive(Debug, Clone)]
pub(super) enum FileSource {
    Entry {
        archive: ArchiveName,
        entry: ZipEntry,
    },
    Url {
        name: String,
        folder: &'static str,
        sha1: String,
    },
}

impl FileSource {
    pub(super) fn crc(&self) -> Option<u32> {
        match self {
            Self::Entry { entry, .. } => Some(entry.crc),
            Self::Url { .. } => None,
        }
    }
}

#[derive(Debug)]
pub(super) struct FetchItem {
    pub(super) source: FileSource,
    pub(super) target: PathBuf,
    pub(super) label: Option<String>,
    pub(super) player_settings: bool,
}

pub(super) type OnFetched<'run> = &'run (dyn Fn(&FetchItem) + Sync);

#[derive(Debug, Clone, Copy)]
pub(super) struct SourceNeeds {
    pub(super) mods: bool,
    pub(super) assets: bool,
    pub(super) damaged_jars: usize,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Asset<'pack> {
    pub(super) group: Option<AssetGroup>,
    pub(super) name: &'pack str,
    pub(super) sha1: Option<&'pack str>,
}

impl Asset<'_> {
    fn folder(&self) -> &'static str {
        self.group.map_or("", AssetGroup::path_prefix)
    }
}

#[derive(Debug)]
pub(super) enum PackSource<'run> {
    Ranged(RangedSource<'run>),
    Downloaded(DownloadedSource<'run>),
    Loose(LooseSource<'run>),
}

impl PackSource<'_> {
    pub(super) fn prepare(
        &mut self,
        needs: SourceNeeds,
        on_progress: Progress<'_>,
    ) -> Result<(), PackError> {
        match self {
            Self::Ranged(_) => Ok(()),
            Self::Downloaded(source) => source.prepare(needs, on_progress),
            Self::Loose(source) => source.mods.prepare(
                SourceNeeds {
                    assets: false,
                    ..needs
                },
                on_progress,
            ),
        }
    }

    pub(super) fn describe(&mut self) -> Result<PackDescription, PackError> {
        match self {
            Self::Ranged(source) => source.describe(),
            Self::Downloaded(source) => source.describe(),
            Self::Loose(source) => source.describe(),
        }
    }

    pub(super) fn mod_entries(&mut self) -> Result<Vec<ZipEntry>, PackError> {
        match self {
            Self::Ranged(source) => Ok(source.mods.entries().to_vec()),
            Self::Downloaded(source) | Self::Loose(LooseSource { mods: source, .. }) => {
                source.mod_entries()
            }
        }
    }

    pub(super) fn asset_file(&mut self, asset: Asset<'_>) -> Result<FileSource, PackError> {
        match self {
            Self::Ranged(source) => source.index.source(asset),
            Self::Downloaded(source) => source.asset_file(asset),
            Self::Loose(_) => Ok(FileSource::Url {
                name: asset.name.to_owned(),
                folder: asset.folder(),
                sha1: asset.sha1.unwrap_or_default().to_owned(),
            }),
        }
    }

    pub(super) fn bytes_for(&self, items: &[FetchItem]) -> Option<u64> {
        match self {
            Self::Ranged(source) => Some(source.bytes_for(items)),
            Self::Downloaded(_) | Self::Loose(_) => None,
        }
    }

    pub(super) fn fetch(
        &self,
        items: &[FetchItem],
        on_progress: Progress<'_>,
        on_fetched: OnFetched<'_>,
    ) -> Result<(), PackError> {
        match self {
            Self::Ranged(source) => source.fetch(items, on_progress, on_fetched),
            Self::Downloaded(source) => source.fetch(items, on_progress, on_fetched),
            Self::Loose(source) => source.fetch(items, on_progress, on_fetched),
        }
    }
}

#[derive(Debug)]
struct ArchiveIndex(HashMap<String, ZipEntry>);

impl ArchiveIndex {
    fn of(entries: &[ZipEntry]) -> Self {
        let prefix = common_top_level_prefix(entries.iter().map(|entry| entry.name.as_str()));
        Self(
            entries
                .iter()
                .filter(|entry| !entry.is_directory())
                .map(|entry| {
                    let name = entry.name.strip_prefix(&prefix).unwrap_or(&entry.name);
                    (name.to_owned(), entry.clone())
                })
                .collect(),
        )
    }

    fn source(&self, asset: Asset<'_>) -> Result<FileSource, PackError> {
        self.0
            .get(&format!("{}{}", asset.folder(), asset.name))
            .map(|entry| FileSource::Entry {
                archive: ArchiveName::Assets,
                entry: entry.clone(),
            })
            .ok_or_else(|| PackError::MissingAsset(asset.name.to_owned()))
    }
}

fn entry_from(item: &FetchItem, wanted: ArchiveName) -> Option<&ZipEntry> {
    match &item.source {
        FileSource::Entry { archive, entry } if *archive == wanted => Some(entry),
        FileSource::Entry { .. } | FileSource::Url { .. } => None,
    }
}

#[derive(Debug)]
pub(super) enum RangedOpening<'run> {
    Opened(Box<RangedSource<'run>>),
    Refused(Option<String>),
}

#[derive(Debug)]
pub(super) struct RangedSource<'run> {
    instance: &'run GameInstance,
    mods: RemoteZip<'run>,
    assets: RemoteZip<'run>,
    index: ArchiveIndex,
}

impl<'run> RangedSource<'run> {
    pub(super) fn open(
        http: &'run HttpClient,
        base_url: &str,
        instance: &'run GameInstance,
        mods_key: &str,
        assets_key: &str,
    ) -> Result<RangedOpening<'run>, PackError> {
        let opened = RemoteZip::open(http, &format!("{base_url}{MODS_ZIP}"))
            .and_then(|mods| {
                Ok((
                    mods,
                    RemoteZip::open(http, &format!("{base_url}{ASSETS_ZIP}"))?,
                ))
            })
            .map_err(PackError::from);
        match opened {
            Err(cause) if cause.pack_changed() => Err(cause),
            Err(cause) if cause.range_unsupported() => Ok(RangedOpening::Refused(None)),
            Err(cause) => Ok(RangedOpening::Refused(Some(cause.to_string()))),
            Ok((mods, assets)) if mods.etag() != mods_key || assets.etag() != assets_key => {
                Ok(RangedOpening::Refused(None))
            }
            Ok((mods, assets)) => Ok(RangedOpening::Opened(Box::new(Self {
                instance,
                index: ArchiveIndex::of(assets.entries()),
                mods,
                assets,
            }))),
        }
    }

    fn describe(&self) -> Result<PackDescription, PackError> {
        PackDescription::read(|name| {
            let Some(entry) = self.index.0.get(name) else {
                return Ok(None);
            };
            let temporary = self.instance.temp_file(name);
            let text = self
                .assets
                .extract_to(entry, &temporary, false, &|_| {})
                .map_err(PackError::from)
                .and_then(|()| Ok(files::read_text(&temporary)?));
            files::remove_file(&temporary)?;
            text.map(Some)
        })
    }

    fn bytes_for(&self, items: &[FetchItem]) -> u64 {
        let of = |zip: &RemoteZip<'_>, name| {
            zip.bytes_for(items.iter().filter_map(|item| entry_from(item, name)))
        };
        of(&self.mods, ArchiveName::Mods).saturating_add(of(&self.assets, ArchiveName::Assets))
    }

    fn fetch(
        &self,
        items: &[FetchItem],
        on_progress: Progress<'_>,
        on_fetched: OnFetched<'_>,
    ) -> Result<(), PackError> {
        let total = self.bytes_for(items);
        let received = AtomicI64::new(0);
        let on_bytes = |count: i64| {
            let done = received
                .fetch_add(count, Ordering::Relaxed)
                .saturating_add(count);
            on_progress(fraction(u64::try_from(done).unwrap_or(0), total));
        };
        let mut biggest_first: Vec<(&RemoteZip<'_>, &ZipEntry, &FetchItem)> = items
            .iter()
            .filter_map(|item| match &item.source {
                FileSource::Entry { archive, entry } => Some((
                    match archive {
                        ArchiveName::Mods => &self.mods,
                        ArchiveName::Assets => &self.assets,
                    },
                    entry,
                    item,
                )),
                FileSource::Url { .. } => None,
            })
            .collect();
        biggest_first.sort_by_key(|(_, entry, _)| Reverse(entry.compressed_size));
        parallel::for_each(
            &biggest_first,
            PARALLEL_RANGED_READS.saturating_mul(2),
            |(zip, entry, item)| {
                zip.extract_to(entry, &item.target, true, &on_bytes)?;
                on_fetched(item);
                Ok::<(), ZipError>(())
            },
        )?;
        on_progress(1.0);
        Ok(())
    }
}

#[derive(Debug)]
struct DownloadedArchive {
    file: PathBuf,
    name: &'static str,
    opened: Option<(ZipReader, ArchiveIndex)>,
}

impl DownloadedArchive {
    fn new(instance: &GameInstance, name: &'static str) -> Self {
        Self {
            file: instance.temp_file(name),
            name,
            opened: None,
        }
    }

    fn download(
        &self,
        http: &HttpClient,
        base_url: &str,
        on_progress: Option<Progress<'_>>,
    ) -> Result<(), HttpError> {
        http.download(
            &format!("{base_url}{}", self.name),
            &self.file,
            Download {
                label: self.name,
                response_timeout: Some(ARCHIVE_RESPONSE_TIMEOUT),
                on_progress,
                ..Download::default()
            },
        )
    }

    fn open(
        &mut self,
        http: &HttpClient,
        base_url: &str,
    ) -> Result<&(ZipReader, ArchiveIndex), PackError> {
        let opened = if let Some(opened) = self.opened.take() {
            opened
        } else {
            if !files::is_file(&self.file) {
                self.download(http, base_url, None)?;
            }
            let zip = ZipReader::open(&self.file)?;
            let index = ArchiveIndex::of(zip.entries());
            (zip, index)
        };
        Ok(self.opened.insert(opened))
    }

    fn extract(&self, entry: &ZipEntry, target: &Path) -> Result<(), PackError> {
        let (zip, _) = self
            .opened
            .as_ref()
            .ok_or_else(|| PackError::MissingAsset(entry.name.clone()))?;
        Ok(zip.extract_to(entry, target, true)?)
    }
}

impl Drop for DownloadedArchive {
    fn drop(&mut self) {
        self.opened = None;
        drop(files::remove_file(&self.file));
    }
}

#[derive(Debug)]
pub(super) struct DownloadedSource<'run> {
    http: &'run HttpClient,
    base_url: &'run str,
    feedback: Feedback<'run>,
    mods: DownloadedArchive,
    assets: DownloadedArchive,
}

impl<'run> DownloadedSource<'run> {
    pub(super) fn new(
        http: &'run HttpClient,
        base_url: &'run str,
        instance: &GameInstance,
        feedback: Feedback<'run>,
    ) -> Self {
        Self {
            http,
            base_url,
            feedback,
            mods: DownloadedArchive::new(instance, MODS_ZIP),
            assets: DownloadedArchive::new(instance, ASSETS_ZIP),
        }
    }

    fn prepare(&self, needs: SourceNeeds, on_progress: Progress<'_>) -> Result<(), PackError> {
        let wanted: Vec<&DownloadedArchive> =
            [(needs.mods, &self.mods), (needs.assets, &self.assets)]
                .into_iter()
                .filter_map(|(needed, archive)| needed.then_some(archive))
                .collect();
        if wanted.is_empty() {
            return Ok(());
        }
        let names: Vec<&str> = wanted.iter().map(|archive| archive.name).collect();
        self.feedback.status(if needs.damaged_jars > 0 {
            damaged_jars_status(needs.damaged_jars)
        } else {
            format!("Téléchargement de {}...", names.join(" et "))
        });
        let fractions = Mutex::new(HashMap::new());
        let share = fraction(1, u64::try_from(wanted.len()).unwrap_or(1));
        parallel::for_each(&wanted, wanted.len(), |archive| {
            let report = |done: f64| {
                let mut fractions = fractions.lock().unwrap_or_else(PoisonError::into_inner);
                fractions.insert(archive.name, done);
                on_progress(fractions.values().sum::<f64>() * share);
            };
            archive.download(self.http, self.base_url, Some(&report))
        })?;
        Ok(())
    }

    fn describe(&mut self) -> Result<PackDescription, PackError> {
        let (zip, index) = self.assets.open(self.http, self.base_url)?;
        PackDescription::read(|name| {
            let Some(entry) = index.0.get(name) else {
                return Ok(None);
            };
            Ok(Some(
                String::from_utf8_lossy(&zip.read(entry)?).into_owned(),
            ))
        })
    }

    fn mod_entries(&mut self) -> Result<Vec<ZipEntry>, PackError> {
        Ok(self
            .mods
            .open(self.http, self.base_url)?
            .0
            .entries()
            .to_vec())
    }

    fn asset_file(&mut self, asset: Asset<'_>) -> Result<FileSource, PackError> {
        self.assets.open(self.http, self.base_url)?.1.source(asset)
    }

    fn fetch(
        &self,
        items: &[FetchItem],
        on_progress: Progress<'_>,
        on_fetched: OnFetched<'_>,
    ) -> Result<(), PackError> {
        let total = u64::try_from(items.len()).unwrap_or(u64::MAX);
        for (item, done) in items.iter().zip(1_u64..) {
            if let FileSource::Entry { archive, entry } = &item.source {
                match archive {
                    ArchiveName::Mods => self.mods.extract(entry, &item.target)?,
                    ArchiveName::Assets => self.assets.extract(entry, &item.target)?,
                }
                on_fetched(item);
            }
            on_progress(fraction(done, total));
        }
        Ok(())
    }
}

pub(super) fn damaged_jars_status(count: usize) -> String {
    format!("{count} mod(s) abîmé(s) ou manquant(s), retéléchargement de mods.zip...")
}

#[derive(Debug)]
pub(super) struct LooseSource<'run> {
    mods: DownloadedSource<'run>,
}

impl<'run> LooseSource<'run> {
    pub(super) fn new(mods: DownloadedSource<'run>) -> Self {
        Self { mods }
    }

    fn describe(&self) -> Result<PackDescription, PackError> {
        PackDescription::read(|name| {
            let url = format!("{}{name}", self.mods.base_url);
            let response = self.mods.http.get(&url, &RequestOptions::default())?;
            if response.status == NOT_FOUND {
                return Ok(None);
            }
            if !response.is_success() {
                return Err(PackError::Http(HttpError::Status {
                    status: response.status,
                    url,
                }));
            }
            Ok(Some(String::from_utf8_lossy(&response.body).into_owned()))
        })
    }

    fn fetch(
        &self,
        items: &[FetchItem],
        on_progress: Progress<'_>,
        on_fetched: OnFetched<'_>,
    ) -> Result<(), PackError> {
        let done = AtomicUsize::new(0);
        let advance = || {
            let count = done.fetch_add(1, Ordering::Relaxed).saturating_add(1);
            on_progress(fraction(
                u64::try_from(count).unwrap_or(0),
                u64::try_from(items.len()).unwrap_or(0),
            ));
        };
        let failures = Mutex::new(Vec::new());
        parallel::for_each(items, PARALLEL_LOOSE_DOWNLOADS, |item| {
            match &item.source {
                FileSource::Entry { entry, .. } => {
                    self.mods.mods.extract(entry, &item.target)?;
                    on_fetched(item);
                }
                FileSource::Url { name, folder, sha1 } => {
                    let url = pack_asset_url(self.mods.base_url, name, folder);
                    let options = Download {
                        label: name,
                        sha1,
                        ..Download::default()
                    };
                    match self.mods.http.download(&url, &item.target, options) {
                        Ok(()) => on_fetched(item),
                        Err(cause) => {
                            self.mods.feedback.status(format!("Échec {name}: {cause}"));
                            failures
                                .lock()
                                .unwrap_or_else(PoisonError::into_inner)
                                .push(name.clone());
                        }
                    }
                }
            }
            advance();
            Ok::<(), PackError>(())
        })?;
        let failures = failures
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner);
        if failures.is_empty() {
            Ok(())
        } else {
            Err(PackError::Downloads(failures))
        }
    }
}
