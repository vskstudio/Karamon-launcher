use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use super::GameError;
use super::asset_downloader::part;
use super::rule_evaluator::RuleContext;
use super::version_resolver::{Artifact, Library};
use crate::shared::digest::Checksum;
use crate::shared::files;
use crate::shared::http::{Download, HttpClient, HttpError, RequestOptions};
use crate::shared::parallel;
use crate::shared::zip::{ExtractOptions, extract_zip_to_dir};

const CONCURRENCY: usize = 8;
const SHA1_HEX_LENGTH: usize = 40;
const EXCLUDED_BY_DEFAULT: &str = "META-INF/";

#[derive(Debug, PartialEq, Eq)]
struct Task {
    url: String,
    sha1: Option<String>,
    size: Option<u64>,
    target: PathBuf,
    label: String,
}

pub(super) fn classpath(
    libraries: &[Library],
    libraries_dir: &Path,
) -> Result<Vec<PathBuf>, GameError> {
    let context = RuleContext::current();
    let mut paths = Vec::new();
    let mut seen = HashSet::new();
    for library in libraries {
        if library.natives.is_some() || !context.allows(&library.rules) {
            continue;
        }
        let Some(relative) = artifact_path(library) else {
            continue;
        };
        let path = files::resolve_inside(libraries_dir, &relative)?;
        if seen.insert(path.clone()) {
            paths.push(path);
        }
    }
    Ok(paths)
}

pub(super) fn library_files(
    libraries: &[Library],
    libraries_dir: &Path,
) -> Result<Vec<PathBuf>, GameError> {
    let mut files = classpath(libraries, libraries_dir)?;
    let tasks = tasks(&RuleContext::current(), libraries, libraries_dir)?;
    files.extend(tasks.into_iter().map(|task| task.target));
    Ok(files)
}

pub(super) fn download_libraries(
    http: &HttpClient,
    libraries: &[Library],
    libraries_dir: &Path,
    on_progress: &(dyn Fn(f64, &str) + Sync),
) -> Result<(), GameError> {
    let tasks = tasks(&RuleContext::current(), libraries, libraries_dir)?;
    let done = AtomicUsize::new(0);
    parallel::for_each(&tasks, CONCURRENCY, |task| {
        download_library(http, task)?;
        let ready = done.fetch_add(1, Ordering::Relaxed).saturating_add(1);
        on_progress(part(ready, tasks.len()), &task.label);
        Ok::<(), HttpError>(())
    })?;
    on_progress(1.0, "Librairies prêtes");
    Ok(())
}

fn download_library(http: &HttpClient, task: &Task) -> Result<(), HttpError> {
    if task.sha1.is_none() && task.target.exists() {
        return Ok(());
    }
    let published;
    let sha1 = if task.sha1.is_some() {
        &task.sha1
    } else {
        published = published_sha1(http, &task.url)?;
        &published
    };
    http.download(
        &task.url,
        &task.target,
        Download {
            checksum: sha1.as_deref().and_then(Checksum::sha1),
            label: &task.label,
            expected_size: task.size,
            ..Download::default()
        },
    )
}

pub(super) fn extract_natives(
    libraries: &[Library],
    libraries_dir: &Path,
    natives_dir: &Path,
) -> Result<(), GameError> {
    files::create_dirs(natives_dir)?;
    let context = RuleContext::current();
    for library in libraries
        .iter()
        .filter(|library| context.allows(&library.rules))
    {
        let Some(native) = native_artifact(&context, library) else {
            continue;
        };
        let jar = files::resolve_inside(libraries_dir, &native.path)?;
        if !jar.exists() {
            continue;
        }
        let listed = library
            .extract
            .as_ref()
            .and_then(|extract| extract.exclude.as_deref());
        let exclude: Vec<&str> = listed.map_or_else(
            || vec![EXCLUDED_BY_DEFAULT],
            |names| names.iter().map(String::as_str).collect(),
        );
        extract_zip_to_dir(
            &jar,
            natives_dir,
            ExtractOptions {
                exclude: &exclude,
                ..ExtractOptions::default()
            },
        )?;
    }
    Ok(())
}

fn tasks(
    context: &RuleContext,
    libraries: &[Library],
    libraries_dir: &Path,
) -> Result<Vec<Task>, GameError> {
    let mut tasks = Vec::new();
    for library in libraries
        .iter()
        .filter(|library| context.allows(&library.rules))
    {
        let main = library
            .downloads
            .artifact
            .as_ref()
            .filter(|artifact| !artifact.path.is_empty() && !artifact.url.is_empty());
        if let Some(artifact) = main {
            tasks.push(task(artifact, libraries_dir, library.name.clone())?);
        } else if !library.url.is_empty()
            && library.natives.is_none()
            && let Some(relative) = maven_path(&library.name)
        {
            tasks.push(Task {
                url: format!("{}/{relative}", library.url.trim_end_matches('/')),
                sha1: None,
                size: None,
                target: files::resolve_inside(libraries_dir, &relative)?,
                label: library.name.clone(),
            });
        }
        if let Some(native) = native_artifact(context, library) {
            tasks.push(task(
                native,
                libraries_dir,
                format!("{} (natives)", library.name),
            )?);
        }
    }
    let mut seen = HashSet::new();
    tasks.retain(|task| seen.insert(task.target.clone()));
    Ok(tasks)
}

fn task(artifact: &Artifact, libraries_dir: &Path, label: String) -> Result<Task, GameError> {
    Ok(Task {
        url: artifact.url.clone(),
        sha1: (!artifact.sha1.is_empty()).then(|| artifact.sha1.clone()),
        size: artifact.size,
        target: files::resolve_inside(libraries_dir, &artifact.path)?,
        label,
    })
}

fn native_artifact<'library>(
    context: &RuleContext,
    library: &'library Library,
) -> Option<&'library Artifact> {
    let classifier = library.natives.as_ref()?.get(context.os_name)?;
    library
        .downloads
        .classifiers
        .get(classifier)
        .filter(|artifact| !artifact.path.is_empty())
}

fn published_sha1(http: &HttpClient, url: &str) -> Result<Option<String>, HttpError> {
    let sidecar = format!("{url}.sha1");
    let text = match http.retry(
        || http.get_text(&sidecar, &RequestOptions::default()),
        || {},
    ) {
        Err(cause) if cause.is_not_found() => return Ok(None),
        published => published?,
    };
    Ok(text
        .trim()
        .get(..SHA1_HEX_LENGTH)
        .filter(|sha1| sha1.bytes().all(|digit| digit.is_ascii_hexdigit()))
        .map(ToOwned::to_owned))
}

fn artifact_path(library: &Library) -> Option<String> {
    library
        .downloads
        .artifact
        .as_ref()
        .map(|artifact| artifact.path.clone())
        .filter(|path| !path.is_empty())
        .or_else(|| maven_path(&library.name))
}

fn maven_path(name: &str) -> Option<String> {
    let mut parts = name.split(':');
    let group = parts.next()?.replace('.', "/");
    let artifact = parts.next()?;
    let version = parts.next()?;
    let classifier = parts
        .next()
        .filter(|classifier| !classifier.is_empty())
        .map_or_default(|classifier| format!("-{classifier}"));
    Some(format!(
        "{group}/{artifact}/{version}/{artifact}-{version}{classifier}.jar"
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::shared::zip::fixture::zip_of;

    fn libraries() -> Vec<Library> {
        serde_json::from_str(
            r#"[
                {"name":"net.fabricmc:fabric-loader:0.18.4","url":"https://maven.fabricmc.net/"},
                {"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"https://l/b.jar","sha1":"ab"}}},
                {"name":"a:b:1","downloads":{"artifact":{"path":"a/b/1/b-1.jar","url":"https://l/b.jar","sha1":"ab"}}},
                {"name":"n:n:1","natives":{"linux":"nl","windows":"nl","osx":"nl"},
                 "downloads":{"classifiers":{"nl":{"path":"n/n.jar","url":"https://l/n.jar","sha1":"cd"}}}},
                {"name":"x:y:1","rules":[{"action":"disallow"}],"url":"https://maven.fabricmc.net/"}
            ]"#,
        )
        .unwrap()
    }

    #[test]
    fn a_maven_name_gives_its_path() {
        assert_eq!(
            maven_path("org.ow2.asm:asm:9.9").unwrap(),
            "org/ow2/asm/asm/9.9/asm-9.9.jar"
        );
        assert_eq!(
            maven_path("a:b:1:natives").unwrap(),
            "a/b/1/b-1-natives.jar"
        );
        assert_eq!(maven_path("a:b"), None);
    }

    #[test]
    fn each_allowed_library_has_its_download() {
        let tasks = tasks(&RuleContext::current(), &libraries(), Path::new("/l")).unwrap();
        let urls: Vec<_> = tasks.iter().map(|task| task.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://maven.fabricmc.net/net/fabricmc/fabric-loader/0.18.4/fabric-loader-0.18.4.jar",
                "https://l/b.jar",
                "https://l/n.jar",
            ]
        );
        assert_eq!(tasks.last().unwrap().label, "n:n:1 (natives)");
    }

    #[test]
    fn the_classpath_lists_a_jar_once_and_no_native() {
        let paths = classpath(&libraries(), Path::new("/l")).unwrap();
        assert_eq!(
            paths,
            [
                Path::new("/l/net/fabricmc/fabric-loader/0.18.4/fabric-loader-0.18.4.jar"),
                Path::new("/l/a/b/1/b-1.jar")
            ]
        );
    }

    #[test]
    fn natives_are_unpacked_without_their_signatures() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("n")).unwrap();
        fs::write(
            dir.path().join("n/n.jar"),
            zip_of(&[("META-INF/S", b"s"), ("lib.so", b"so")]),
        )
        .unwrap();
        let natives = dir.path().join("natives");
        extract_natives(&libraries(), dir.path(), &natives).unwrap();
        assert_eq!(files::names_in(&natives), ["lib.so"]);
    }
}
