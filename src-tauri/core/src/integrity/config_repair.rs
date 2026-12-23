use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use chrono::{DateTime, Local};

use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::zip::{ZipError, ZipReader, normalize_entry_path};

const MAX_SCANNED_BYTES: u64 = 5 * 1024 * 1024;
const ROOT_FILES: [&str; 1] = ["defaultoptions.journal.json"];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ConfigRepair {
    pub(crate) repaired: Vec<String>,
    pub(crate) restored: Vec<String>,
    pub(crate) backup_dir: Option<PathBuf>,
}

pub(crate) fn repair_corrupt_configs(
    instance: &GameInstance,
    now: DateTime<Local>,
) -> ConfigRepair {
    let mut broken: Vec<String> = candidates(instance)
        .into_iter()
        .filter(|relative| is_all_nul(&instance.dir().join(relative)).unwrap_or(false))
        .collect();
    broken.sort();
    if broken.is_empty() {
        return ConfigRepair::default();
    }
    let backup_dir = instance
        .dir()
        .join(format!("config-corrompues-{}", now.format("%Y-%m-%d")));
    let pack = instance
        .kept_overrides_archive()
        .and_then(|archive| pack_files(&archive, &broken).ok())
        .unwrap_or_default();
    let mut repair = ConfigRepair {
        backup_dir: Some(backup_dir.clone()),
        ..ConfigRepair::default()
    };
    for relative in broken {
        let source = instance.dir().join(&relative);
        if move_aside(&source, &backup_dir, &relative).is_err() {
            continue;
        }
        if pack
            .get(&relative)
            .is_some_and(|data| files::write_atomic(&source, data).is_ok())
        {
            repair.restored.push(relative.clone());
        }
        repair.repaired.push(relative);
    }
    repair
}

fn candidates(instance: &GameInstance) -> Vec<String> {
    let mut found = Vec::new();
    walk(&instance.config_dir(), "config", &mut found);
    let root_files = ROOT_FILES.iter().map(|name| (*name).to_owned());
    let packs = files::names_in(&instance.resource_packs_dir())
        .into_iter()
        .filter(|name| name.to_lowercase().ends_with(".rpo"))
        .map(|name| format!("resourcepacks/{name}"));
    found.extend(root_files.chain(packs).filter(|relative| {
        fs::symlink_metadata(instance.dir().join(relative)).is_ok_and(|meta| meta.is_file())
    }));
    found
}

fn walk(dir: &Path, relative: &str, found: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let child = format!("{relative}/{}", entry.file_name().to_string_lossy());
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => walk(&entry.path(), &child, found),
            Ok(kind) if kind.is_file() => found.push(child),
            _ => {}
        }
    }
}

fn is_all_nul(path: &Path) -> io::Result<bool> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    if size == 0 || size > MAX_SCANNED_BYTES {
        return Ok(false);
    }
    let mut buffer = [0; 8 * 1024];
    let mut source = file.take(size);
    loop {
        match source.read(&mut buffer)? {
            0 => return Ok(true),
            count if buffer.iter().take(count).any(|byte| *byte != 0) => return Ok(false),
            _ => {}
        }
    }
}

fn pack_files(archive: &Path, wanted: &[String]) -> Result<HashMap<String, Vec<u8>>, ZipError> {
    let zip = ZipReader::open(archive)?;
    let mut found = HashMap::new();
    for entry in zip.entries().iter().filter(|entry| !entry.is_directory()) {
        let relative = normalize_entry_path(&entry.name);
        if !wanted.contains(&relative) {
            continue;
        }
        let data = zip.read(entry)?;
        if data.is_empty() || data.iter().any(|byte| *byte != 0) {
            found.insert(relative, data);
        }
    }
    Ok(found)
}

fn move_aside(source: &Path, backup_dir: &Path, relative: &str) -> Result<(), FileError> {
    let target = files::resolve_inside(backup_dir, relative)?;
    files::create_parent(&target)?;
    let free = if target.exists() {
        files::with_suffix(&target, &format!(".{}", files::now_ms()))
    } else {
        target
    };
    files::rename(source, &free)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::zip::fixture::zip_of;

    #[test]
    fn nul_configs_are_set_aside_and_taken_back_from_the_pack() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(dir.path().join("config/mod")).unwrap();
        fs::create_dir_all(instance.resource_packs_dir()).unwrap();
        fs::write(dir.path().join("config/mod/a.json"), [0; 100]).unwrap();
        fs::write(dir.path().join("config/sain.json"), "{}").unwrap();
        fs::write(dir.path().join("config/vide.json"), "").unwrap();
        fs::write(instance.resource_packs_dir().join("Pack.rpo"), [0; 3]).unwrap();
        fs::write(
            instance.overrides_archive(),
            zip_of(&[("config/mod/a.json", b"{\"a\":1}")]),
        )
        .unwrap();

        let repair = repair_corrupt_configs(&instance, Local::now());

        assert_eq!(
            repair.repaired,
            ["config/mod/a.json", "resourcepacks/Pack.rpo"]
        );
        assert_eq!(repair.restored, ["config/mod/a.json"]);
        assert_eq!(
            fs::read(dir.path().join("config/mod/a.json")).unwrap(),
            b"{\"a\":1}"
        );
        assert!(!instance.resource_packs_dir().join("Pack.rpo").exists());
        let backup = repair.backup_dir.unwrap();
        assert_eq!(
            fs::read(backup.join("config/mod/a.json")).unwrap(),
            [0; 100]
        );
        assert_eq!(
            repair_corrupt_configs(&instance, Local::now()),
            ConfigRepair::default()
        );
    }
}
