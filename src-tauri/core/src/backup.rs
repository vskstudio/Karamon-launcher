use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jiff::Timestamp;
use serde::Serialize;
use thiserror::Error;

use crate::minecraft::{GameError, InstanceSession};
use crate::shared::file_log::FileLog;
use crate::shared::files::{self, AtPath, FileError, ListedFile};
use crate::shared::player_file_name::{InvalidFileName, player_file_in};
use crate::shared::zip::ZipError;
use crate::shared::zip_writer::ZipWriter;

const TARGETS: &[&str] = &["saves", "config"];
const MAX_KEPT: usize = 10;
const GAME_IS_WRITING: &str =
    "Ferme le jeu avant de sauvegarder tes mondes : il est encore en train de les écrire.";

/// Why a backup could not be made or deleted.
#[derive(Debug, Error)]
pub enum BackupError {
    /// The game folder has neither worlds nor settings yet.
    #[error("Aucun dossier à sauvegarder (saves/, config/)")]
    NothingToSave,
    /// The game is running and still writes its files.
    #[error(transparent)]
    Game(#[from] GameError),
    /// The backup name is not a plain file name.
    #[error(transparent)]
    Name(#[from] InvalidFileName),
    /// The archive could not be written.
    #[error(transparent)]
    Zip(#[from] ZipError),
    /// A file or a folder could not be read, written or deleted.
    #[error(transparent)]
    File(#[from] FileError),
}

/// The backups of the player, newest first, and the folder that holds them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BackupsList {
    pub(crate) dir: PathBuf,
    pub(crate) backups: Vec<ListedFile>,
}

/// Zip backups of the worlds and settings, kept outside the game folder.
#[derive(Debug)]
pub struct Backups {
    dir: PathBuf,
    log: Arc<FileLog>,
}

impl Backups {
    /// Keeps the backups in `dir`. A failed clean-up goes to `log`.
    pub fn new(dir: impl Into<PathBuf>, log: Arc<FileLog>) -> Self {
        Self {
            dir: dir.into(),
            log,
        }
    }

    /// Saves the worlds and settings of a closed game into a new archive.
    ///
    /// # Errors
    ///
    /// Returns [`BackupError::Game`] while the game runs,
    /// [`BackupError::NothingToSave`] for an empty game folder, and
    /// [`BackupError::Zip`] or [`BackupError::File`] when the archive cannot be written.
    pub fn create(&self, session: &InstanceSession) -> Result<ListedFile, BackupError> {
        session.while_game_closed(GAME_IS_WRITING, || self.write(session.instance.dir()))
    }

    /// Lists the backups found on the disk.
    pub fn list(&self) -> BackupsList {
        BackupsList {
            dir: self.dir.clone(),
            backups: files::newest_first(&self.dir, |name| name.strip_suffix(".zip").is_some()),
        }
    }

    /// Deletes one backup and returns the ones left.
    ///
    /// # Errors
    ///
    /// Returns [`BackupError::Name`] when `name` could leave the folder, and
    /// [`BackupError::File`] when the file resists.
    pub fn delete(&self, name: &str) -> Result<BackupsList, BackupError> {
        files::remove_file(&player_file_in(&self.dir, name)?)?;
        Ok(self.list())
    }

    fn write(&self, game_dir: &Path) -> Result<ListedFile, BackupError> {
        let targets: Vec<&str> = TARGETS
            .iter()
            .copied()
            .filter(|target| game_dir.join(target).exists())
            .collect();
        if targets.is_empty() {
            return Err(BackupError::NothingToSave);
        }
        files::create_dirs(&self.dir)?;
        let name = format!(
            "karamon-{}.zip",
            Timestamp::now().strftime("%Y-%m-%dT%H-%M-%S")
        );
        let target = self.dir.join(name);
        let partial = files::temp_path_for(&target);
        let written = archive(&partial, game_dir, &targets)
            .and_then(|()| Ok(files::rename(&partial, &target)?));
        if let Err(cause) = written {
            files::remove_file(&partial)?;
            return Err(cause.into());
        }
        self.prune();
        Ok(files::listed(&target)?)
    }

    fn prune(&self) {
        for backup in self.list().backups.iter().skip(MAX_KEPT) {
            if let Err(cause) = files::remove_file(&backup.path) {
                self.log
                    .warn(&format!("Ancienne sauvegarde conservée : {cause}"));
            }
        }
    }
}

fn archive(partial: &Path, game_dir: &Path, targets: &[&str]) -> Result<(), ZipError> {
    let mut zip = ZipWriter::create(partial)?;
    for target in targets {
        add_folder(&mut zip, &game_dir.join(target), target, &[])?;
    }
    zip.finish()
}

fn add_folder(
    zip: &mut ZipWriter,
    folder: &Path,
    entry_name: &str,
    parents: &[PathBuf],
) -> Result<(), ZipError> {
    let real = fs::canonicalize(folder).at(folder)?;
    if parents.contains(&real) {
        return Ok(());
    }
    let parents = [parents, &[real]].concat();
    zip.add_directory(folder, entry_name)?;
    for child in fs::read_dir(folder).at(folder)? {
        let child = child.at(folder)?;
        let path = child.path();
        let kind = match fs::metadata(&path) {
            Err(cause) if cause.kind() == ErrorKind::NotFound => continue,
            known => known.at(&path)?,
        };
        let name = format!("{entry_name}/{}", child.file_name().to_string_lossy());
        if kind.is_dir() {
            add_folder(zip, &path, &name, &parents)?;
        } else if kind.is_file() {
            zip.add_file(&path, &name)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::slice;

    use super::*;
    use crate::shared::game_instance::GameInstance;
    use crate::shared::zip::ZipReader;

    fn with_a_world() -> (tempfile::TempDir, Backups, Arc<InstanceSession>) {
        let root = tempfile::tempdir().unwrap();
        let game = root.path().join("jeu");
        fs::create_dir_all(game.join("saves/Monde été/datapacks")).unwrap();
        fs::create_dir(game.join("config")).unwrap();
        fs::write(game.join("saves/Monde été/level.dat"), "niveau".repeat(999)).unwrap();
        fs::write(game.join("config/vide.json"), "").unwrap();
        let backups = Backups::new(
            root.path().join("backups"),
            Arc::new(FileLog::new(root.path().join("launcher.log"))),
        );
        let session = Arc::new(InstanceSession::new(GameInstance::new(game)));
        (root, backups, session)
    }

    #[test]
    fn worlds_and_settings_are_read_back_from_the_archive() {
        let (_root, backups, session) = with_a_world();
        let made = backups.create(&session).unwrap();
        assert_eq!(backups.list().backups, slice::from_ref(&made));
        let zip = ZipReader::open(&made.path).unwrap();
        let mut names: Vec<&str> = zip.entries().iter().map(|entry| &*entry.name).collect();
        names.sort_unstable();
        assert_eq!(
            names,
            [
                "config/",
                "config/vide.json",
                "saves/",
                "saves/Monde été/",
                "saves/Monde été/datapacks/",
                "saves/Monde été/level.dat",
            ]
        );
        let level = zip.entry("saves/Monde été/level.dat").unwrap();
        assert_eq!(zip.read(level).unwrap(), "niveau".repeat(999).as_bytes());
        assert!(matches!(
            backups.delete("../jeu"),
            Err(BackupError::Name(_))
        ));
        assert_eq!(backups.delete(&made.name).unwrap().backups, []);
    }

    #[cfg(unix)]
    #[test]
    fn linked_worlds_are_saved_once_and_loops_are_cut() {
        use std::os::unix::fs::symlink;

        let (root, backups, session) = with_a_world();
        let elsewhere = root.path().join("ailleurs");
        fs::create_dir(&elsewhere).unwrap();
        fs::write(elsewhere.join("level.dat"), "loin").unwrap();
        let saves = session.instance.dir().join("saves");
        symlink(&elsewhere, saves.join("Lié")).unwrap();
        symlink(&saves, elsewhere.join("boucle")).unwrap();
        symlink(root.path().join("absent"), saves.join("mort")).unwrap();

        let made = backups.create(&session).unwrap();
        let zip = ZipReader::open(&made.path).unwrap();
        let level = zip.entry("saves/Lié/level.dat").unwrap();
        assert_eq!(zip.read(level).unwrap(), b"loin");
        assert!(zip.entry("saves/Lié/boucle/").is_none());
        assert!(zip.entry("saves/mort").is_none());
    }

    #[test]
    fn a_running_game_or_an_empty_folder_leaves_no_archive() {
        let (_root, backups, session) = with_a_world();
        let game = Arc::clone(&session).game_started();
        assert!(matches!(
            backups.create(&session),
            Err(BackupError::Game(GameError::GameRunning(_)))
        ));
        drop(game);
        fs::remove_dir_all(session.instance.dir()).unwrap();
        assert!(matches!(
            backups.create(&session),
            Err(BackupError::NothingToSave)
        ));
        assert_eq!(backups.list().backups, []);
    }

    #[test]
    fn only_the_ten_newest_are_kept() {
        let (_root, backups, session) = with_a_world();
        fs::create_dir_all(&backups.dir).unwrap();
        for rank in 0..12 {
            fs::write(backups.dir.join(format!("ancienne-{rank}.zip")), "").unwrap();
        }
        let made = backups.create(&session).unwrap();
        let kept = backups.list().backups;
        assert_eq!(kept.len(), MAX_KEPT);
        assert!(kept.contains(&made));
    }
}
