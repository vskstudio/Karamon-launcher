use std::path::Path;

use regex::{NoExpand, Regex, escape};
use serde_json::{Map, Value, json};

use super::options_writer::replace_line;
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::identity::{DISCORD_URL, WEBSITE_URL};

const LUMYMON_WELCOME_VERSION: u32 = 3;
const HIDDEN_ELEMENTS: &[&str] = &[
    "704201f8-ff60-4ad9-a501-abf8dbe179e9-1743328958871",
    "8602b07b-6762-4416-9b08-f84da7c1b285-1751567611005",
];
const SHOWN_ELEMENT: &str = "069855b2-1b02-4412-aba8-7123339d8afb-1746103697603";
const HIDDEN_BUTTON: &str = "pause_report_bugs_button";
const TITLE_FITS: &[(&str, &str, &str)] = &[
    (
        "8b2f987c-d9c8-4a38-a0db-0d79261ce265-1734823207699",
        "64",
        "-86",
    ),
    (
        "16118991-7a2c-430a-bb97-26dd39f90f78-1746104621713",
        "77",
        "8",
    ),
    (
        "bde11e74-ca8c-4e37-b183-faf2de2bc48a-1783541933564",
        "26",
        "-245",
    ),
];
const FANCY_OPTIONS: &[(&str, &str)] = &[
    ("B:show_custom_window_icon", "true"),
    ("S:custom_window_title", "KARAMON"),
    (
        "S:custom_window_icon_32",
        "[source:local]/config/fancymenu/assets/karamon_icon_32.png",
    ),
    (
        "S:custom_window_icon_16",
        "[source:local]/config/fancymenu/assets/karamon_icon_16.png",
    ),
    (
        "S:custom_window_icon_macos",
        "[source:local]/config/fancymenu/assets/karamon_icon_32.icns",
    ),
    ("B:show_customization_overlay", "false"),
    ("B:modpack_mode", "true"),
];
const PACK_TITLES: &[(&str, &str, &str)] = &[
    (
        "file/COBBLEVERSE RP [CF].zip",
        "\"§e§lKaramon\"",
        "\"§a✔ Pack principal\"",
    ),
    (
        "file/COBBLEVERSE Soundtrack.zip",
        "\"§e§lSoundtrack\"",
        "\"§a✔ Custom Background Music\n§f© Pokestir & Zame\"",
    ),
    (
        "file/COBBLEVERSE RCTmod RP.zip",
        "\"§e§lTrainer Skins\"",
        "\"§a✔ Animated Skins for Trainers\"",
    ),
];
const UI_ASSETS: &[&str] = &[
    "title.png",
    "background.png",
    "icon_16.png",
    "icon_32.png",
    "icon_32.icns",
];
const MINIMAP: &str = "module;id=xaerominimap:minimap;";
const MINIMAP_PLACE: &str =
    "x=0;y=0;centered=false;fromRight=true;fromBottom=false;flippedVer=false;flippedHor=false;";

pub(crate) fn write_branding(
    instance: &GameInstance,
    minecraft_version: &str,
    resource_packs: Option<&[String]>,
) -> Result<(), FileError> {
    let config = instance.config_dir();
    let fancy = config.join("fancymenu");
    copy_ui_assets(&instance.resource_packs_dir(), &fancy.join("assets"))?;

    let customization = fancy.join("customization");
    for name in files::names_in(&customization).iter().filter(|name| {
        Path::new(name)
            .extension()
            .is_some_and(|kind| kind == "txt")
    }) {
        patch(&customization.join(name), |text| {
            Some(patch_fancy_menu(text, minecraft_version))
        })?;
    }
    patch(&fancy.join("options.txt"), |text| {
        Some(patch_fancy_options(text))
    })?;
    patch(&fancy.join("listener_instances.txt"), |text| {
        Some(text.replace("https://www.lumyverse.com/wiki/changelog/", DISCORD_URL))
    })?;

    write_if_changed(&config.join("lumymon.json"), skip_lumymon_welcome)?;
    patch(&config.join("resourcepackoverrides.json"), |text| {
        patch_pack_overrides(text, resource_packs.unwrap_or_default())
    })?;
    pin_minimap(&config)
}

fn patch(file: &Path, change: impl FnOnce(&str) -> Option<String>) -> Result<(), FileError> {
    if !file.exists() {
        return Ok(());
    }
    let previous = files::read_text(file)?;
    match change(&previous) {
        Some(next) if next != previous => files::write_atomic(file, next.as_bytes()),
        _ => Ok(()),
    }
}

fn write_if_changed(file: &Path, change: impl FnOnce(&str) -> String) -> Result<(), FileError> {
    if file.exists() {
        return patch(file, |text| Some(change(text)));
    }
    files::write_atomic(file, change("").as_bytes())
}

fn copy_ui_assets(resource_packs: &Path, dest: &Path) -> Result<(), FileError> {
    let source = ["Karamon UI", "assets", "karamon", "textures", "gui"]
        .iter()
        .fold(resource_packs.to_owned(), |dir, name| dir.join(name));
    for &name in UI_ASSETS {
        let asset = source.join(name);
        if asset.exists() {
            files::create_dirs(dest)?;
            files::copy(&asset, &dest.join(format!("karamon_{name}")))?;
        }
    }
    Ok(())
}

fn patch_fancy_menu(text: &str, minecraft_version: &str) -> String {
    let tag = format!("%#D3D3D3%[%#%%#00E64D%{minecraft_version}%#%%#D3D3D3%]%#%");
    let version_line = format!("%#E0556C%**KARA%#%%#ECE8F3%MON**%#% {tag}");
    let cobbleverse = format!(
        r"%#FF5500%\*\*COBBLE%#%VERSE\*\* \[[^\]\n]+\]\(click:open_changelogs\) {}",
        escape(&tag)
    );
    let mut next = Regex::new(&cobbleverse).map_or_else(
        |_| text.to_owned(),
        |line| line.replace_all(text, NoExpand(&version_line)).into_owned(),
    );
    for (from, to) in [
        ("assets/cobbleverse_title.png", "assets/karamon_title.png"),
        (
            "assets/latias_latios_background.png",
            "assets/karamon_background.png",
        ),
    ] {
        let local = "[source:local]/config/fancymenu/";
        next = next.replace(&format!("{local}{from}"), &format!("{local}{to}"));
    }
    next = next
        .replace("https://discord.lumy.fun", DISCORD_URL)
        .replace("https://www.lumyverse.com/cobbleverse", WEBSITE_URL)
        .replace(
            &format!("%#FF5500%**KARAMON 1.0.0**%#% {tag}"),
            &version_line,
        )
        .replace("source = &eby &c&lLUMY&b&lVERSE", "source = ")
        .replace(
            "official %#FFAA00%**COBBLEVERSE**%#% modpack",
            "official %#FFAA00%**KARAMON**%#% modpack",
        )
        .replace(
            "official %#FFAA00%**KARAMON 1.0.0**%#% modpack",
            "official %#FFAA00%**KARAMON**%#% modpack",
        );
    for &id in HIDDEN_ELEMENTS {
        next = edit_block(&next, id, |block| show(block, Visibility::Hidden));
    }
    next = edit_block(&next, SHOWN_ELEMENT, |block| show(block, Visibility::Shown));
    for &(id, height, top) in TITLE_FITS {
        next = edit_block(&next, id, |block| {
            set(block, "height", height);
            set(block, "y", top);
        });
    }
    edit_block(&next, HIDDEN_BUTTON, |block| {
        set_hidden(block, Visibility::Hidden);
    })
}

#[derive(Debug, Clone, Copy)]
enum Visibility {
    Shown,
    Hidden,
}

fn edit_block(text: &str, id: &str, edit: impl Fn(&mut Vec<String>)) -> String {
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let marker = format!("instance_identifier = {id}");
    let mut out: Vec<String> = Vec::new();
    let mut block: Vec<String> = Vec::new();
    for line in text
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
    {
        let opens = line.starts_with("element {") || line.starts_with("vanilla_button {");
        if block.is_empty() && !opens {
            out.push(line.to_owned());
            continue;
        }
        let first = block.is_empty();
        block.push(line.to_owned());
        let braces = |brace: char| {
            block
                .iter()
                .map(|held| held.matches(brace).count())
                .sum::<usize>()
        };
        if !first && braces('{') <= braces('}') {
            if block.iter().any(|held| held.contains(&marker)) {
                edit(&mut block);
            }
            out.append(&mut block);
        }
    }
    out.append(&mut block);
    out.join(newline)
}

fn set(block: &mut [String], key: &str, value: &str) -> bool {
    let mut found = false;
    for line in block {
        let is_key = line
            .trim_start()
            .strip_prefix(key)
            .is_some_and(|rest| rest.trim_start().starts_with('='));
        if is_key {
            *line = format!("  {key} = {value}");
            found = true;
        }
    }
    found
}

fn set_hidden(block: &mut Vec<String>, visibility: Visibility) {
    let value = match visibility {
        Visibility::Shown => "false",
        Visibility::Hidden => "true",
    };
    if !set(block, "is_hidden", value) {
        block.insert(
            block.len().saturating_sub(1),
            format!("  is_hidden = {value}"),
        );
    }
}

fn show(block: &mut Vec<String>, visibility: Visibility) {
    let (flag, opacity) = match visibility {
        Visibility::Shown => ("true", "1.0"),
        Visibility::Hidden => ("false", "0.0"),
    };
    set(block, "stay_on_screen", flag);
    set(block, "navigatable", flag);
    set(block, "base_opacity", opacity);
    set_hidden(block, visibility);
}

fn patch_fancy_options(text: &str) -> String {
    FANCY_OPTIONS
        .iter()
        .fold(text.to_owned(), |text, (key, value)| {
            let head = format!("{key} = '");
            let line = format!("{head}{value}';");
            text.split_once(&head)
                .and_then(|(before, rest)| Some((before, rest.split_once("';")?.1)))
                .map_or_else(
                    || format!("{}\n{line}\n", text.trim_end()),
                    |(before, after)| format!("{before}{line}{after}"),
                )
        })
}

fn skip_lumymon_welcome(raw: &str) -> String {
    let mut data: Map<String, Value> =
        serde_json::from_str(raw.replace('\0', "").trim()).unwrap_or_default();
    let seen = data.get("initialScreenVersion").and_then(Value::as_f64);
    if seen.is_none_or(|version| version < f64::from(LUMYMON_WELCOME_VERSION)) {
        data.insert(
            "initialScreenVersion".to_owned(),
            json!(LUMYMON_WELCOME_VERSION),
        );
    }
    format!("{:#}\n", Value::Object(data))
}

fn patch_pack_overrides(raw: &str, default_packs: &[String]) -> Option<String> {
    let mut data: Map<String, Value> = serde_json::from_str(raw).ok()?;
    let overrides = data.entry("pack_overrides").or_insert(Value::Null);
    if overrides.is_null() {
        *overrides = json!({});
    }
    let overrides = overrides.as_object_mut()?;
    for &(file, title, description) in PACK_TITLES {
        let mut entry = overrides
            .get(file)
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        entry.insert("title".to_owned(), json!(title));
        entry.insert("description".to_owned(), json!(description));
        overrides.insert(file.to_owned(), Value::Object(entry));
    }
    if !default_packs.is_empty() {
        data.insert("default_packs".to_owned(), json!(default_packs));
    }
    Some(format!("{:#}\n", Value::Object(data)))
}

fn pin_minimap(config: &Path) -> Result<(), FileError> {
    let kept_defaults = config.join("yosbr").join("config");
    for dir in [config, &config.join("defaultoptions"), &kept_defaults] {
        write_if_changed(&dir.join("xaerohud.txt"), |_| {
            format!("{MINIMAP}{MINIMAP_PLACE}\n")
        })?;
    }
    for dir in [config, &kept_defaults] {
        patch(&dir.join("xaerominimap.txt"), |text| {
            replace_line(
                text,
                MINIMAP,
                &format!("{MINIMAP}active=true;{MINIMAP_PLACE}"),
            )
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_menu_shows_karamon() {
        let text = "a\r\nelement {\r\n  instance_identifier = 704201f8-ff60-4ad9-a501-abf8dbe179e9-1743328958871\r\n  base_opacity = 1.0\r\n  sub {\r\n  }\r\n}\r\nelement {\r\n  instance_identifier = 16118991-7a2c-430a-bb97-26dd39f90f78-1746104621713\r\n  height = 3\r\n  y = 4\r\n}\r\nv = %#FF5500%**COBBLE%#%VERSE** [1.7](click:open_changelogs) %#D3D3D3%[%#%%#00E64D%1.21.1%#%%#D3D3D3%]%#%\r\nhttps://discord.lumy.fun\r\n";
        assert_eq!(
            patch_fancy_menu(text, "1.21.1"),
            "a\r\nelement {\r\n  instance_identifier = 704201f8-ff60-4ad9-a501-abf8dbe179e9-1743328958871\r\n  base_opacity = 0.0\r\n  sub {\r\n  }\r\n  is_hidden = true\r\n}\r\nelement {\r\n  instance_identifier = 16118991-7a2c-430a-bb97-26dd39f90f78-1746104621713\r\n  height = 77\r\n  y = 8\r\n}\r\nv = %#E0556C%**KARA%#%%#ECE8F3%MON**%#% %#D3D3D3%[%#%%#00E64D%1.21.1%#%%#D3D3D3%]%#%\r\nhttps://discord.gg/karamon\r\n"
        );
    }

    #[test]
    fn a_fancy_option_is_replaced_or_added_once() {
        let once = patch_fancy_options("S:custom_window_title = 'Vieux';\nautre = 'x';\n");
        assert!(once.starts_with("S:custom_window_title = 'KARAMON';\nautre = 'x';\n"));
        assert!(once.contains("\nB:modpack_mode = 'true';\n"));
        assert_eq!(patch_fancy_options(&once), once);
    }

    #[test]
    fn the_lumymon_welcome_is_skipped_even_from_a_broken_file() {
        assert_eq!(
            skip_lumymon_welcome("\0\0"),
            "{\n  \"initialScreenVersion\": 3\n}\n"
        );
        assert_eq!(
            skip_lumymon_welcome(r#"{"a":1,"initialScreenVersion":5}"#),
            "{\n  \"a\": 1,\n  \"initialScreenVersion\": 5\n}\n"
        );
    }

    #[test]
    fn pack_titles_keep_the_other_fields() {
        let raw = r#"{"pack_overrides":{"file/COBBLEVERSE RP [CF].zip":{"hidden":true}}}"#;
        let next: Value =
            serde_json::from_str(&patch_pack_overrides(raw, &["a".to_owned()]).unwrap()).unwrap();
        let entry = &next["pack_overrides"]["file/COBBLEVERSE RP [CF].zip"];
        assert_eq!(
            (&entry["hidden"], &entry["title"]),
            (&json!(true), &json!("\"§e§lKaramon\""))
        );
        assert_eq!(next["default_packs"], json!(["a"]));
        assert_eq!(patch_pack_overrides("{cassé", &[]), None);
    }

    #[test]
    fn a_second_run_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let game = GameInstance::new(dir.path());
        fs::create_dir_all(game.config_dir()).unwrap();
        let minimap = game.config_dir().join("xaerominimap.txt");
        fs::write(
            &minimap,
            "x\r\nmodule;id=xaerominimap:minimap;active=false;\r\ny\r\n",
        )
        .unwrap();
        write_branding(&game, "1.21.1", None).unwrap();
        let pinned = fs::read_to_string(&minimap).unwrap();
        assert!(pinned.contains("minimap;active=true;x=0;") && pinned.ends_with(";\r\ny\r\n"));
        let hud = fs::metadata(game.config_dir().join("xaerohud.txt")).unwrap();
        write_branding(&game, "1.21.1", None).unwrap();
        let again = fs::metadata(game.config_dir().join("xaerohud.txt")).unwrap();
        assert_eq!(hud.modified().unwrap(), again.modified().unwrap());
    }
}
