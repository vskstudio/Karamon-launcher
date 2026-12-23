#[cfg(unix)]
use std::os::unix::fs::{PermissionsExt, symlink};
#[cfg(windows)]
use std::os::windows::fs::OpenOptionsExt;
#[cfg(unix)]
use std::path::PathBuf;

use super::*;
use crate::shared::zip::ZipError;

#[cfg(unix)]
const TEMPORARY: &str = ".karamon-extract-12-34-Dossier.zip";

fn mod_jar(id: &str, version: u32) -> Vec<u8> {
    jar(&format!(r#"{{"id":"{id}","version":"{version}"}}"#))
}

fn version_of(jars: &[(&str, u32)], with_folder_and_shader: bool) -> Pack {
    let built: Vec<(String, Vec<u8>)> = jars
        .iter()
        .map(|(id, version)| (format!("{id}-{version}.jar"), mod_jar(id, *version)))
        .collect();
    let listed: Vec<(&str, &[u8])> = built
        .iter()
        .map(|(name, content)| (name.as_str(), content.as_slice()))
        .collect();
    pack_of(&listed, with_folder_and_shader)
}

impl Player {
    fn with(jars: &[(&str, u32)]) -> Self {
        let player = Self::new(Hosting::Ranged, version_of(jars, true));
        player.sync(Verification::Changes);
        player
    }

    fn publish(&self, next: Pack) {
        *self.served.lock().unwrap() = next;
    }

    fn update(&self, next: Pack) -> Vec<String> {
        self.publish(next);
        self.sync(Verification::Changes).1
    }

    fn write(&self, relative: &str, content: &[u8]) {
        let file = self.instance.dir().join(relative);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, content).unwrap();
    }

    fn names(&self, relative: &str) -> Vec<String> {
        sorted_names(&self.instance.dir().join(relative))
    }
}

fn sorted_names(dir: &Path) -> Vec<String> {
    let mut names = files::names_in(dir);
    names.sort();
    names
}

#[test]
fn a_player_several_versions_behind_keeps_only_the_last_one_and_their_own_files() {
    let player = Player::with(&[("a", 1), ("b", 1), ("interdit", 1)]);
    let own = [
        "mods/minimap.jar",
        "resourcepacks/Mien.zip",
        "saves/Monde/level.dat",
        "screenshots/a.png",
        "config/minimap.json",
        "options-perso.txt",
    ];
    for file in own {
        player.write(file, b"au joueur");
    }
    for version in [2, 4] {
        let next = version_of(&[("a", version), ("b", 1), ("interdit", version)], true);
        let said = player.update(next);
        assert!(said.contains(&"Mod ajouté conservé: minimap.jar".to_owned()));
    }
    assert_eq!(
        player.names("mods"),
        ["a-4.jar", "b-1.jar", "minimap.jar", "mods-disabled"]
    );
    assert_eq!(player.names("mods/mods-disabled"), ["interdit-4.jar"]);
    for file in own {
        assert_eq!(
            fs::read(player.instance.dir().join(file)).unwrap(),
            b"au joueur"
        );
    }
}

#[test]
fn an_interrupted_update_keeps_the_old_version_and_its_leftovers_go_with_the_next_one() {
    let player = Player::with(&[("a", 1)]);
    let mut broken = version_of(&[("a", 2), ("z", 2)], true);
    let name = b"z-2.jar";
    let start = broken
        .mods
        .windows(name.len())
        .position(|window| window == name)
        .unwrap();
    broken.mods[start + name.len() + 60] ^= 0xff;
    player.publish(broken);
    assert!(matches!(
        player.try_sync(Verification::Changes, &|_| {}),
        Err(PackError::Zip(ZipError::Corrupt { .. }))
    ));
    assert_eq!(player.mods(), ["a-1.jar", "a-2.jar"]);

    fs::remove_file(player.instance.integrity_cache()).unwrap();
    player.update(version_of(&[("a", 3)], true));
    assert_eq!(player.names("mods"), ["a-3.jar"]);
}

#[cfg(windows)]
fn hold(folder: &Path) -> fs::File {
    const SHARE_READ_ONLY: u32 = 1;
    fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_ONLY)
        .open(folder.join("pack.mcmeta"))
        .unwrap()
}

#[cfg(unix)]
struct ReadOnlyFolder(PathBuf);

#[cfg(unix)]
impl ReadOnlyFolder {
    fn set_mode(&self, mode: u32) {
        fs::set_permissions(&self.0, fs::Permissions::from_mode(mode)).unwrap();
    }
}

#[cfg(unix)]
impl Drop for ReadOnlyFolder {
    fn drop(&mut self) {
        self.set_mode(0o755);
    }
}

#[cfg(unix)]
fn hold(folder: &Path) -> ReadOnlyFolder {
    let held = ReadOnlyFolder(folder.to_owned());
    held.set_mode(0o555);
    held
}

#[test]
fn a_locked_file_never_blocks_the_update_and_goes_at_the_next_sync() {
    let player = Player::with(&[("a", 1)]);
    let folder = player.instance.resource_packs_dir().join("Dossier");
    let held = hold(&folder);
    player.publish(version_of(&[("a", 2)], false));
    for _ in 0..2 {
        let (_, said) = player.sync(Verification::Changes);
        assert!(said.iter().any(|line| {
            line.starts_with("Nettoyage reporté") && line.contains("resourcepacks/Dossier/")
        }));
    }
    assert_eq!(player.mods(), ["a-2.jar"]);
    assert!(folder.join("pack.mcmeta").is_file());

    drop(held);
    player.take_downloads();
    player.sync(Verification::Changes);
    assert!(!folder.exists());
    assert_eq!(player.take_downloads(), 0);
}

#[cfg(unix)]
#[test]
fn nothing_goes_through_a_link_to_the_outside_but_a_moved_game_folder_is_followed() {
    let player = Player::new(Hosting::Ranged, version_of(&[("a", 1)], true));
    let moved = player.dir.path().join("autre-disque");
    fs::create_dir(&moved).unwrap();
    symlink(&moved, player.instance.dir()).unwrap();
    player.sync(Verification::Changes);
    let outside = player.dir.path().join("ailleurs");
    fs::rename(moved.join("resourcepacks"), &outside).unwrap();
    symlink(&outside, moved.join("resourcepacks")).unwrap();
    fs::write(outside.join(TEMPORARY), b"reste").unwrap();

    let said = player.update(version_of(&[("a", 2)], false));
    assert_eq!(player.mods(), ["a-2.jar"]);
    assert_eq!(
        sorted_names(&outside),
        [TEMPORARY, "Dossier", "Textures.zip"]
    );
    assert!(said.iter().any(|line| line.contains("hors de Karamon")));
}

#[cfg(unix)]
#[test]
fn a_pack_folder_replaced_by_a_link_stays_and_so_does_its_target() {
    let player = Player::with(&[("a", 1)]);
    let precious = player.dir.path().join("precieux");
    fs::create_dir(&precious).unwrap();
    fs::write(precious.join("monde.dat"), b"monde").unwrap();
    let folder = player.instance.resource_packs_dir().join("Dossier");
    fs::remove_dir_all(&folder).unwrap();
    symlink(&precious, &folder).unwrap();

    player.update(version_of(&[("a", 1)], false));
    assert!(folder.is_symlink());
    assert_eq!(sorted_names(&precious), ["monde.dat"]);
}

#[test]
fn an_added_mod_the_pack_already_has_is_set_aside_and_never_deleted() {
    let player = Player::with(&[("a", 1)]);
    let own = mod_jar("a", 99);
    player.write("mods/mon-a.jar", &own);
    player.update(version_of(&[("a", 2)], true));
    assert_eq!(player.names("mods"), ["a-2.jar", "mon-a.jar.disabled"]);
    let set_aside = player.instance.mods_dir().join("mon-a.jar.disabled");
    assert_eq!(fs::read(set_aside).unwrap(), own);
}

#[test]
fn an_incomplete_version_deletes_nothing_until_the_pack_is_repaired() {
    let player = Player::with(&[("a", 1), ("b", 1)]);
    player.publish(version_of(&[("a", 2), ("b", 1)], true));
    let fresh = player.instance.mods_dir().join("a-2.jar");
    let (_, said) = player
        .try_sync(Verification::Changes, &|line| {
            if line == "+ a-2.jar" {
                fs::remove_file(&fresh).unwrap();
            }
        })
        .unwrap();
    assert!(said.iter().any(|line| line.starts_with("Pack incomplet")));
    assert_eq!(player.names("mods"), ["a-1.jar.disabled", "b-1.jar"]);

    player.sync(Verification::Changes);
    assert_eq!(player.names("mods"), ["a-2.jar", "b-1.jar"]);
}

#[test]
fn without_its_state_only_the_jars_the_launcher_wrote_are_deleted() {
    let player = Player::with(&[("a", 1), ("vieux", 1)]);
    fs::remove_file(player.instance.sync_state()).unwrap();
    player.write("mods/inconnu.jar", &mod_jar("inconnu", 1));
    player.update(version_of(&[("a", 2)], true));
    assert_eq!(player.names("mods"), ["a-2.jar", "inconnu.jar"]);
}

#[test]
fn a_dropped_shader_leaves_only_the_settings_the_player_changed() {
    let changed = Player::with(&[("a", 1)]);
    changed.write("shaderpacks/Shader.txt", b"SHADOWS=false");
    changed.update(version_of(&[("a", 1)], false));
    assert_eq!(changed.names("shaderpacks"), ["Shader.txt"]);

    let untouched = Player::with(&[("a", 1)]);
    untouched.update(version_of(&[("a", 1)], false));
    assert_eq!(untouched.names("shaderpacks"), [""; 0]);
}

#[test]
fn a_state_naming_a_whole_folder_or_an_outside_path_deletes_nothing() {
    let player = Player::with(&[("a", 1)]);
    let outside = player.dir.path().join("dehors.txt");
    fs::write(&outside, b"dehors").unwrap();
    player.write("saves/Monde/level.dat", b"monde");
    player.write("options.txt", b"fov:1");
    let file = player.instance.sync_state();
    let mut state: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    state["stale"] = serde_json::json!([
        "resourcepacks/",
        "resourcepacks//",
        "resourcepacks/./",
        "mods/../../dehors.txt",
        "../dehors.txt",
        "saves/",
        "options.txt"
    ]);
    fs::write(&file, state.to_string()).unwrap();

    player.sync(Verification::Changes);
    assert!(outside.is_file());
    assert_eq!(player.names("saves/Monde"), ["level.dat"]);
    assert!(player.instance.dir().join("options.txt").is_file());
    assert_eq!(player.names("resourcepacks"), ["Dossier", "Textures.zip"]);
}
