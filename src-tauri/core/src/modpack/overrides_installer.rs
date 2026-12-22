use std::path::Path;

use crate::shared::files;
use crate::shared::zip::{ZipError, ZipReader, normalize_entry_path};

const FORCED: [&str; 7] = [
    "config/fancymenu/customization/",
    "config/fancymenu/assets/",
    "config/fancymenu/slideshows/",
    "config/fancymenu/ui_themes/",
    "config/fancymenu/customizablemenus.txt",
    "config/fancymenu/custom_gui_screens.txt",
    "config/fancymenu/options.txt",
];
const SKIPPED: [&str; 4] = [
    "mods/",
    "resourcepacks/",
    "shaderpacks/",
    "config/fancymenu/user_variables.db",
];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct OverridesResult {
    pub(super) written: usize,
    pub(super) kept: usize,
}

pub(super) fn install_overrides(
    archive: &Path,
    game_dir: &Path,
) -> Result<OverridesResult, ZipError> {
    let starts_with =
        |prefixes: &[&str], path: &str| prefixes.iter().any(|prefix| path.starts_with(prefix));
    let mut result = OverridesResult::default();
    let zip = ZipReader::open(archive)?;
    for entry in zip.entries().iter().filter(|entry| !entry.is_directory()) {
        let relative = normalize_entry_path(&entry.name);
        if relative.is_empty() || starts_with(&SKIPPED, &relative) {
            continue;
        }
        let target = files::resolve_inside(game_dir, &relative)?;
        let forced = starts_with(&FORCED, &relative);
        if !forced && target.exists() {
            result.kept = result.kept.saturating_add(1);
            continue;
        }
        let data = zip.read(entry)?;
        if forced && files::read(&target).is_ok_and(|current| current == data) {
            result.kept = result.kept.saturating_add(1);
            continue;
        }
        files::write_atomic(&target, &data)?;
        result.written = result.written.saturating_add(1);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::zip::fixture::zip_of;
    use std::fs;

    #[test]
    fn the_player_keeps_his_configs_but_not_the_menus() {
        let dir = tempfile::tempdir().unwrap();
        let game = dir.path().join("jeu");
        let write = |name: &str, text: &str| {
            files::write_atomic(&game.join(name), text.as_bytes()).unwrap();
        };
        write("config/sodium.json", "joueur");
        write("config/fancymenu/options.txt", "vieux");
        write("config/fancymenu/assets/a.png", "a");
        let archive = dir.path().join("o.zip");
        fs::write(
            &archive,
            zip_of(&[
                ("config/sodium.json", b"pack"),
                ("config/fancymenu/options.txt", b"pack"),
                ("config/fancymenu/assets/a.png", b"a"),
                ("config/neuf.json", b"pack"),
                ("mods/x.jar", b"x"),
            ]),
        )
        .unwrap();
        assert_eq!(
            install_overrides(&archive, &game).unwrap(),
            OverridesResult {
                written: 2,
                kept: 2
            }
        );
        assert_eq!(
            fs::read_to_string(game.join("config/sodium.json")).unwrap(),
            "joueur"
        );
        assert_eq!(
            fs::read_to_string(game.join("config/fancymenu/options.txt")).unwrap(),
            "pack"
        );
        assert!(!game.join("mods").exists());
    }
}
