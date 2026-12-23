use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;
use serde_json::{Map, Value};

use super::GameError;
use super::cached_json::{cached_json, sha1_matches};
use super::version_resolver::AssetIndex;
use crate::shared::files;
use crate::shared::http::{Download, HttpClient, RequestOptions, fraction};
use crate::shared::parallel;

const RESOURCES_BASE: &str = "https://resources.download.minecraft.net";
const CONCURRENCY: usize = 16;
const REPORT_EVERY: usize = 25;

#[derive(Debug, Deserialize)]
struct Objects {
    objects: Map<String, Value>,
}

pub(super) fn asset_hashes(
    http: &HttpClient,
    index: &AssetIndex,
    assets_dir: &Path,
) -> Result<HashSet<String>, GameError> {
    let index_file = assets_dir
        .join("indexes")
        .join(format!("{}.json", index.id));
    let Objects { objects } = cached_json(
        &index_file,
        |json, text| {
            json.get("objects").is_some_and(Value::is_object) && sha1_matches(text, &index.sha1)
        },
        || {
            let text = http.get_text(&index.url, &RequestOptions::default())?;
            if sha1_matches(&text, &index.sha1) {
                Ok(text)
            } else {
                Err(GameError::WrongDigest(format!(
                    "Index des assets {}",
                    index.id
                )))
            }
        },
    )?;
    Ok(objects
        .values()
        .filter_map(|object| Some(object.get("hash")?.as_str()?.to_owned()))
        .collect())
}

pub(super) fn download_assets(
    http: &HttpClient,
    index: &AssetIndex,
    assets_dir: &Path,
    on_progress: &(dyn Fn(f64, &str) + Sync),
) -> Result<(), GameError> {
    let hashes: Vec<String> = asset_hashes(http, index, assets_dir)?.into_iter().collect();
    let objects_dir = assets_dir.join("objects");
    let done = AtomicUsize::new(0);
    parallel::for_each(&hashes, CONCURRENCY, |hash| {
        let folder: String = hash.chars().take(2).collect();
        let target = files::resolve_inside(&objects_dir, &format!("{folder}/{hash}"))?;
        if !target.exists() {
            http.download(
                &format!("{RESOURCES_BASE}/{folder}/{hash}"),
                &target,
                Download {
                    sha1: hash,
                    label: hash,
                    ..Download::default()
                },
            )?;
        }
        let ready = done.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        if ready.is_multiple_of(REPORT_EVERY) || ready == hashes.len() {
            on_progress(
                part(ready, hashes.len()),
                &format!("Assets {ready}/{}", hashes.len()),
            );
        }
        Ok::<(), GameError>(())
    })?;
    on_progress(1.0, "Assets prêts");
    Ok(())
}

pub(super) fn part(done: usize, total: usize) -> f64 {
    fraction(
        u64::try_from(done).unwrap_or(u64::MAX),
        u64::try_from(total).unwrap_or(u64::MAX),
    )
}
