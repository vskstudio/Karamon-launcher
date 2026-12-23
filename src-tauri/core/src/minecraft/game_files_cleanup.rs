use std::collections::HashSet;
use std::fs::{self, FileType};
use std::path::{Path, PathBuf};

use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::paths::Paths;
use crate::shared::pattern::Pattern;
use crate::shared::safe_remove::{Expected, Removal, remove_inside};

const MEBI: u64 = 1024 * 1024;

static INSTALLED_VERSION: Pattern = Pattern::new(r"^(fabric-loader-.+|\d+\.\d+(\.\d+)?)$");
static LIBRARY_FILE: Pattern = Pattern::new(r"(?i)\.jar(\.tmp)?$");
static ASSET_FOLDER: Pattern = Pattern::new(r"^[0-9a-f]{2}$");
static ASSET_FILE: Pattern = Pattern::new(r"^[0-9a-f]{40}(\.tmp)?$");
static ASSET_INDEX: Pattern = Pattern::new(r"\.json$");
static JAVA_ARCHIVE: Pattern = Pattern::new(r"(?i)^OpenJDK.*\.(zip|tar\.gz)(\.tmp)?$");

#[derive(Debug)]
pub(super) struct NeededAssets<'run> {
    pub(super) index: &'run str,
    pub(super) hashes: HashSet<String>,
}

#[derive(Debug)]
pub(super) struct NeededGameFiles<'run> {
    pub(super) versions: &'run [&'run str],
    pub(super) libraries: &'run [PathBuf],
    pub(super) assets: Option<NeededAssets<'run>>,
}

pub(super) fn remove_unused_game_files(
    paths: &Paths,
    needed: &NeededGameFiles<'_>,
    feedback: Feedback<'_>,
) {
    let mut unused = unused_versions(paths, needed.versions);
    unused.extend(unused_files(paths, needed));
    let mut bytes: u64 = 0;
    let mut failures = Vec::new();
    for (target, expected) in unused {
        let size = size_of(&target);
        match remove_inside(paths.data_dir(), &target, expected) {
            Removal::Removed => bytes = bytes.saturating_add(size),
            Removal::Failed(reason) => {
                let shown = target.strip_prefix(paths.data_dir()).unwrap_or(&target);
                failures.push(format!("{} ({reason})", shown.display()));
            }
            Removal::Absent | Removal::Foreign(_) => {}
        }
    }
    if bytes > 0 {
        let freed = (bytes.saturating_add(MEBI / 2) / MEBI).max(1);
        feedback.status(format!(
            "Anciens fichiers du jeu supprimés: {freed} Mo libérés."
        ));
    }
    if let Some(first) = failures.first() {
        feedback.status(format!(
            "Nettoyage reporté au prochain lancement: {} élément(s), dont {first}.",
            failures.len()
        ));
    }
}

fn unused_versions(paths: &Paths, needed: &[&str]) -> Vec<(PathBuf, Expected)> {
    entries_of(&paths.versions_dir())
        .into_iter()
        .filter(|entry| entry.kind.is_dir() && INSTALLED_VERSION.is_match(&entry.name))
        .filter(|entry| !needed.contains(&entry.name.as_str()))
        .map(|entry| (entry.path, Expected::Folder))
        .collect()
}

fn unused_files(paths: &Paths, needed: &NeededGameFiles<'_>) -> Vec<(PathBuf, Expected)> {
    let lower = |file: &Path| file.to_string_lossy().to_lowercase();
    let libraries: HashSet<String> = needed.libraries.iter().map(|file| lower(file)).collect();
    let mut unused: Vec<PathBuf> = files_under(&paths.libraries_dir())
        .into_iter()
        .filter(|file| LIBRARY_FILE.is_match(&files::file_name(file)))
        .filter(|file| !libraries.contains(&lower(file)))
        .collect();
    if let Some(assets) = &needed.assets {
        let folders = entries_of(&paths.assets_dir().join("objects"))
            .into_iter()
            .filter(|folder| folder.kind.is_dir() && ASSET_FOLDER.is_match(&folder.name));
        for folder in folders {
            unused.extend(matching(&folder.path, |name| {
                ASSET_FILE.is_match(name) && !assets.hashes.contains(name)
            }));
        }
        let index = format!("{}.json", assets.index);
        unused.extend(matching(&paths.assets_dir().join("indexes"), |name| {
            ASSET_INDEX.is_match(name) && name != index
        }));
    }
    unused.extend(matching(&paths.cache_dir(), |name| {
        JAVA_ARCHIVE.is_match(name)
    }));
    unused.extend(matching(
        &paths.backups_dir(),
        files::is_leftover_atomic_temp,
    ));
    unused
        .into_iter()
        .map(|file| (file, Expected::File))
        .collect()
}

struct Entry {
    name: String,
    path: PathBuf,
    kind: FileType,
}

fn entries_of(dir: &Path) -> Vec<Entry> {
    let found = fs::read_dir(dir).into_iter().flatten().flatten();
    found
        .filter_map(|entry| {
            Some(Entry {
                name: entry.file_name().into_string().ok()?,
                path: entry.path(),
                kind: entry.file_type().ok()?,
            })
        })
        .collect()
}

fn matching(dir: &Path, unused: impl Fn(&str) -> bool) -> Vec<PathBuf> {
    entries_of(dir)
        .into_iter()
        .filter(|entry| unused(&entry.name))
        .map(|entry| entry.path)
        .collect()
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    entries_of(dir)
        .into_iter()
        .flat_map(|entry| {
            if entry.kind.is_dir() {
                files_under(&entry.path)
            } else if entry.kind.is_file() {
                vec![entry.path]
            } else {
                Vec::new()
            }
        })
        .collect()
}

fn size_of(target: &Path) -> u64 {
    let size = |file: &Path| fs::symlink_metadata(file).map_or(0, |meta| meta.len());
    if target.is_dir() {
        let sizes = files_under(target).into_iter().map(|file| size(&file));
        sizes.fold(0, u64::saturating_add)
    } else {
        size(target)
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    use std::sync::Mutex;

    use super::*;

    const NEEDED_ASSET: &str = "aa00000000000000000000000000000000000000";
    const OLD_ASSET: &str = "aa11111111111111111111111111111111111111";

    fn write(root: &Path, names: &[&str]) {
        for name in names {
            files::write_atomic(&root.join(name), b"x").unwrap();
        }
    }

    fn clean(paths: &Paths, assets: Option<NeededAssets<'_>>) -> Vec<String> {
        let said = Mutex::new(Vec::new());
        let status = |text: &str| said.lock().unwrap().push(text.to_owned());
        let needed = NeededGameFiles {
            versions: &["1.21.1", "fabric-loader-0.19.5-1.21.1"],
            libraries: &[files::resolve_inside(
                &paths.libraries_dir(),
                "net/loader/2/loader-2.jar",
            )
            .unwrap()],
            assets,
        };
        remove_unused_game_files(paths, &needed, Feedback::new(&status, &|_| {}));
        said.into_inner().unwrap()
    }

    #[test]
    fn only_what_the_current_version_no_longer_needs_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::new(dir.path());
        let (kept_asset, old_asset) = (
            format!("assets/objects/aa/{NEEDED_ASSET}"),
            format!("assets/objects/aa/{OLD_ASSET}"),
        );
        let kept = [
            "versions/1.21.1/1.21.1.jar",
            "versions/fabric-loader-0.19.5-1.21.1/natives/a.so",
            "versions/ma-version/notes.txt",
            "libraries/net/loader/2/loader-2.jar",
            "libraries/lisez-moi.txt",
            "assets/indexes/17.json",
            &kept_asset,
            "cache/wiki/page.json",
            "cache/perso.zip",
            "backups/monde.zip",
            "instances/Karamon/saves/monde/level.dat",
            "horizon/versions/1.20/1.20.jar",
        ];
        let unused = [
            "versions/1.20.1/1.20.1.jar",
            "versions/fabric-loader-0.18.4-1.21.1/natives/a.so",
            "libraries/net/loader/1/loader-1.jar",
            "libraries/net/loader/1/loader-1.jar.tmp",
            "assets/indexes/12.json",
            &old_asset,
            "cache/OpenJDK21U-jre_x64.tar.gz.tmp",
            "backups/.monde.zip.1-1.karamon-tmp",
        ];
        write(dir.path(), &kept);
        write(dir.path(), &unused);
        let said = clean(
            &paths,
            Some(NeededAssets {
                index: "17",
                hashes: HashSet::from([NEEDED_ASSET.to_owned()]),
            }),
        );
        for name in kept {
            assert!(dir.path().join(name).exists(), "{name}");
        }
        for name in unused {
            assert!(!dir.path().join(name).exists(), "{name}");
        }
        assert_eq!(said, ["Anciens fichiers du jeu supprimés: 1 Mo libérés."]);
    }

    #[test]
    fn assets_stay_when_the_needed_ones_are_unknown() {
        let dir = tempfile::tempdir().unwrap();
        let old = format!("assets/objects/aa/{OLD_ASSET}");
        write(dir.path(), &["assets/indexes/12.json", &old]);
        assert_eq!(clean(&Paths::new(dir.path()), None), [""; 0]);
        assert!(dir.path().join(old).exists());
        assert!(dir.path().join("assets/indexes/12.json").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_redirected_folder_is_left_alone_and_said() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        write(outside.path(), &["1.20.1/1.20.1.jar"]);
        symlink(outside.path(), dir.path().join("versions")).unwrap();
        let said = clean(&Paths::new(dir.path()), None);
        assert!(outside.path().join("1.20.1/1.20.1.jar").exists());
        assert_eq!(
            said,
            [
                "Nettoyage reporté au prochain lancement: 1 élément(s), dont versions/1.20.1 (dossier redirigé hors de Karamon)."
            ]
        );
    }
}
