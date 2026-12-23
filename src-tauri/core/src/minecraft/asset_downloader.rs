use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use serde::Deserialize;
use serde_json::{Map, Value};

use super::GameError;
use super::cached_json::{cached_json, sha1_matches};
use super::version_resolver::AssetIndex;
use crate::shared::digest::Checksum;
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

pub(super) fn asset_sizes(
    http: &HttpClient,
    index: &AssetIndex,
    assets_dir: &Path,
) -> Result<HashMap<String, Option<u64>>, GameError> {
    let index_file = assets_dir
        .join("indexes")
        .join(format!("{}.json", index.id));
    let Objects { objects } = cached_json(
        &index_file,
        |json, text| {
            json.get("objects").is_some_and(Value::is_object) && sha1_matches(text, &index.sha1)
        },
        || {
            let text =
                http.retry_refusals(|| http.get_text(&index.url, &RequestOptions::default()))?;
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
        .filter_map(|object| {
            let hash = object.get("hash")?.as_str()?.to_owned();
            Some((hash, object.get("size").and_then(Value::as_u64)))
        })
        .collect())
}

pub(super) fn download_assets(
    http: &HttpClient,
    index: &AssetIndex,
    assets_dir: &Path,
    on_progress: &(dyn Fn(f64, &str) + Sync),
) -> Result<(), GameError> {
    let assets: Vec<(String, Option<u64>)> =
        asset_sizes(http, index, assets_dir)?.into_iter().collect();
    let objects_dir = assets_dir.join("objects");
    let done = AtomicUsize::new(0);
    parallel::for_each(&assets, CONCURRENCY, |(hash, size)| {
        let folder: String = hash.chars().take(2).collect();
        let target = files::resolve_inside(&objects_dir, &format!("{folder}/{hash}"))?;
        let installed = files::size(&target);
        if installed.is_none() || size.is_some_and(|size| installed != Some(size)) {
            http.download(
                &format!("{RESOURCES_BASE}/{folder}/{hash}"),
                &target,
                Download {
                    checksum: Checksum::sha1(hash),
                    label: hash,
                    expected_size: *size,
                    ..Download::default()
                },
            )?;
        }
        let ready = done.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        if ready.is_multiple_of(REPORT_EVERY) || ready == assets.len() {
            on_progress(
                part(ready, assets.len()),
                &format!("Assets {ready}/{}", assets.len()),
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
