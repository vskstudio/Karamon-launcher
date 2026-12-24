use std::path::Path;

use serde_json::json;

use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;

const INCOMPATIBLE_PACKS: &str = "incompatibleResourcePacks:";

pub(super) fn replace_line(text: &str, prefix: &str, line: &str) -> Option<String> {
    let mut found = false;
    let lines: Vec<String> = text
        .split_inclusive('\n')
        .map(|current| {
            if found || !current.starts_with(prefix) {
                return current.to_owned();
            }
            found = true;
            let content = current.trim_end_matches(['\r', '\n']);
            format!(
                "{line}{}",
                current.strip_prefix(content).unwrap_or_default()
            )
        })
        .collect();
    found.then(|| lines.concat())
}

pub(super) fn force_resource_packs(
    instance: &GameInstance,
    packs: &[String],
) -> Result<(), FileError> {
    let options = instance.options_file();
    let defaults = instance
        .config_dir()
        .join("defaultoptions")
        .join("options.txt");
    write_resource_packs(&options, packs)?;
    if defaults.exists() {
        write_resource_packs(&defaults, packs)?;
    }
    Ok(())
}

pub(super) fn select_shader(
    instance: &GameInstance,
    shader_pack: &str,
    enabled: bool,
) -> Result<(), FileError> {
    let selected = format!("shaderPack={shader_pack}");
    let iris = instance.iris_properties();
    let before = text_or_empty(&iris)?;
    let text = upsert(&before, "shaderPack=", &selected);
    let text = upsert(&text, "enableShaders=", &format!("enableShaders={enabled}"));
    write_if_changed(&iris, &before, &text)?;

    let optifine = instance.dir().join("optionsshaders.txt");
    if optifine.exists() {
        let optifine_before = files::read_text(&optifine)?;
        let optifine_text = upsert(&optifine_before, "shaderPack=", &selected);
        write_if_changed(&optifine, &optifine_before, &optifine_text)?;
    }
    Ok(())
}

fn write_resource_packs(file: &Path, packs: &[String]) -> Result<(), FileError> {
    let before = text_or_empty(file)?;
    let text = upsert(
        &before,
        "resourcePacks:",
        &format!("resourcePacks:{}", json!(packs)),
    );
    let text = upsert(
        &text,
        INCOMPATIBLE_PACKS,
        &format!("{INCOMPATIBLE_PACKS}[]"),
    );
    write_if_changed(file, &before, &text)
}

fn write_if_changed(file: &Path, before: &str, after: &str) -> Result<(), FileError> {
    if before == after {
        return Ok(());
    }
    files::write_atomic(file, after.as_bytes())
}

fn text_or_empty(file: &Path) -> Result<String, FileError> {
    match files::read_text(file) {
        Err(cause) if cause.is_missing() => Ok(String::new()),
        result => result,
    }
}

fn upsert(text: &str, prefix: &str, line: &str) -> String {
    replace_line(text, prefix, line).unwrap_or_else(|| {
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        let gap = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            newline
        };
        format!("{text}{gap}{line}{newline}")
    })
}

#[cfg(test)]
mod tests {
    use std::fs::{self, File};
    use std::time::SystemTime;

    use super::*;

    fn game() -> (tempfile::TempDir, GameInstance) {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        (dir, instance)
    }

    #[test]
    fn missing_options_are_created() {
        let (_dir, game) = game();
        force_resource_packs(&game, &["vanilla".to_owned(), "file/Karamon UI".to_owned()]).unwrap();
        assert_eq!(
            fs::read_to_string(game.options_file()).unwrap(),
            "resourcePacks:[\"vanilla\",\"file/Karamon UI\"]\nincompatibleResourcePacks:[]\n"
        );
    }

    #[test]
    fn the_other_options_and_the_line_endings_are_kept() {
        let (_dir, game) = game();
        fs::write(
            game.options_file(),
            "fov:0.5\r\nresourcePacks:[]\r\nincompatibleResourcePacks:[\"x\"]\r\nlang:fr_fr\r\n",
        )
        .unwrap();
        force_resource_packs(&game, &["a".to_owned()]).unwrap();
        assert_eq!(
            fs::read_to_string(game.options_file()).unwrap(),
            "fov:0.5\r\nresourcePacks:[\"a\"]\r\nincompatibleResourcePacks:[]\r\nlang:fr_fr\r\n"
        );
    }

    #[test]
    fn options_already_right_are_not_rewritten() {
        let (_dir, game) = game();
        let packs = ["a".to_owned()];
        force_resource_packs(&game, &packs).unwrap();
        let long_ago = SystemTime::UNIX_EPOCH;
        let options = File::options()
            .write(true)
            .open(game.options_file())
            .unwrap();
        options.set_modified(long_ago).unwrap();
        force_resource_packs(&game, &packs).unwrap();
        assert_eq!(options.metadata().unwrap().modified().unwrap(), long_ago);
        let named = fs::metadata(game.options_file()).unwrap();
        assert_eq!(named.modified().unwrap(), long_ago);
    }

    #[test]
    fn the_shader_goes_to_iris_and_to_optifine_when_present() {
        let (_dir, game) = game();
        let optifine = game.dir().join("optionsshaders.txt");
        fs::write(&optifine, "shaderPack=vieux.zip\nautre=1\n").unwrap();
        select_shader(&game, "neuf.zip", false).unwrap();
        assert_eq!(
            fs::read_to_string(game.iris_properties()).unwrap(),
            "shaderPack=neuf.zip\nenableShaders=false\n"
        );
        assert_eq!(
            fs::read_to_string(optifine).unwrap(),
            "shaderPack=neuf.zip\nautre=1\n"
        );
    }
}
