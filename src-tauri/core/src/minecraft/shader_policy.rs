use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use serde_json::{Map, Value, json};

use super::options_writer::select_shader;
use crate::integrity::file_verifier::crc32_file;
use crate::modpack::PlayerSettingsKeeper;
use crate::shared::client_options::ClientOptions;
use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::locked::locked;

#[derive(Debug)]
struct Known {
    revision: u64,
    settings: BTreeMap<String, u32>,
}

#[derive(Debug, Default)]
struct Next {
    pack_revision: u64,
    saved_revision: Option<u64>,
    settings: BTreeMap<String, u32>,
}

#[derive(Debug)]
pub(super) struct ShaderPolicy<'game> {
    instance: &'game GameInstance,
    known: Option<Known>,
    next: Mutex<Next>,
}

impl<'game> ShaderPolicy<'game> {
    pub(super) fn new(instance: &'game GameInstance) -> Self {
        let known = read_state(instance);
        let settings = known
            .as_ref()
            .map_or_default(|state| state.settings.clone());
        Self {
            instance,
            known,
            next: Mutex::new(Next {
                settings,
                ..Next::default()
            }),
        }
    }

    pub(super) fn bumped(&self) -> bool {
        let revision = locked(&self.next).pack_revision;
        self.known
            .as_ref()
            .is_some_and(|state| revision > state.revision)
    }

    pub(super) fn apply_choice(&self, options: &ClientOptions) -> Result<bool, FileError> {
        let revision = options.shader_revision;
        self.set_revision(revision);
        let apply = self.bumped() || self.no_shader_selected();
        if apply {
            select_shader(self.instance, &options.shader_pack, options.enable_shaders)?;
        }
        let saved = self
            .known
            .as_ref()
            .filter(|_| !apply)
            .map_or(revision, |state| state.revision);
        locked(&self.next).saved_revision = Some(saved);
        Ok(apply)
    }

    pub(super) fn save(&self) -> Result<(), FileError> {
        let next = locked(&self.next);
        let revision = next
            .saved_revision
            .or_else(|| self.known.as_ref().map(|state| state.revision))
            .unwrap_or(next.pack_revision);
        let state = json!({ "revision": revision, "settingsCrc": next.settings });
        files::write_atomic(&self.instance.shader_state(), state.to_string().as_bytes())
    }

    fn remember(&self, target: &Path, pack_crc: Option<u32>) {
        if let Some(crc) = pack_crc {
            locked(&self.next)
                .settings
                .insert(self.instance.relative(target), crc);
        }
    }

    fn player_keeps(&self, target: &Path, pack_crc: Option<u32>) -> bool {
        if !target.exists() || self.bumped() {
            return false;
        }
        let (Some(_), Some(pack_crc)) = (&self.known, pack_crc) else {
            return true;
        };
        let Ok(disk) = crc32_file(target) else {
            return false;
        };
        disk == pack_crc || self.recorded(target) != Some(disk)
    }

    fn recorded(&self, target: &Path) -> Option<u32> {
        locked(&self.next)
            .settings
            .get(&self.instance.relative(target))
            .copied()
    }

    fn no_shader_selected(&self) -> bool {
        let text = files::read_text(&self.instance.iris_properties()).unwrap_or_default();
        text.lines()
            .find_map(|line| line.strip_prefix("shaderPack="))
            .is_none_or(|name| name.trim().is_empty())
    }
}

impl PlayerSettingsKeeper for ShaderPolicy<'_> {
    fn set_revision(&self, revision: u64) {
        locked(&self.next).pack_revision = revision;
    }

    fn keep_settings(&self, target: &Path, pack_crc: Option<u32>) -> bool {
        let keep = self.player_keeps(target, pack_crc);
        if keep {
            self.remember(target, pack_crc);
        }
        keep
    }

    fn settings_installed(&self, target: &Path, pack_crc: Option<u32>) {
        self.remember(target, pack_crc);
    }

    fn is_pack_version(&self, target: &Path) -> bool {
        self.recorded(target)
            .is_some_and(|recorded| crc32_file(target).is_ok_and(|disk| disk == recorded))
    }
}

fn read_state(instance: &GameInstance) -> Option<Known> {
    let text = files::read_text(&instance.shader_state()).ok()?;
    let raw: Map<String, Value> = serde_json::from_str(&text).ok()?;
    let settings = raw.get("settingsCrc").and_then(Value::as_object);
    Some(Known {
        revision: raw.get("revision").and_then(Value::as_u64).unwrap_or(0),
        settings: settings
            .into_iter()
            .flatten()
            .filter_map(|(file, crc)| Some((file.clone(), u32::try_from(crc.as_u64()?).ok()?)))
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    const PACK_CRC: u32 = 7;

    fn game(state: Option<&str>) -> (tempfile::TempDir, GameInstance, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let game = GameInstance::new(dir.path());
        let settings = game.shader_packs_dir().join("s.zip.txt");
        fs::create_dir_all(game.shader_packs_dir()).unwrap();
        fs::write(&settings, "a=1").unwrap();
        if let Some(state) = state {
            fs::write(game.shader_state(), state).unwrap();
        }
        (dir, game, settings)
    }

    fn options(revision: u64) -> ClientOptions {
        ClientOptions {
            resource_packs: Vec::new(),
            shader_pack: "pack.zip".to_owned(),
            enable_shaders: true,
            shader_revision: revision,
        }
    }

    fn choose(game: &GameInstance, revision: u64) -> (bool, String) {
        let policy = ShaderPolicy::new(game);
        let applied = policy.apply_choice(&options(revision)).unwrap();
        policy.save().unwrap();
        (applied, fs::read_to_string(game.shader_state()).unwrap())
    }

    #[test]
    fn a_first_install_keeps_the_settings_already_there() {
        let (_dir, game, settings) = game(None);
        let policy = ShaderPolicy::new(&game);
        assert!(policy.keep_settings(&settings, Some(PACK_CRC)));
        assert!(!policy.keep_settings(&game.shader_packs_dir().join("absent.txt"), Some(PACK_CRC)));
    }

    #[test]
    fn settings_untouched_since_the_last_pack_are_replaced() {
        let (_dir, game, settings) = game(None);
        let disk = crc32_file(&settings).unwrap();
        for (recorded, keep) in [(disk, false), (disk ^ 1, true)] {
            let state = json!({"revision":2,"settingsCrc":{game.relative(&settings): recorded}});
            fs::write(game.shader_state(), state.to_string()).unwrap();
            let policy = ShaderPolicy::new(&game);
            policy.set_revision(2);
            assert_eq!(policy.keep_settings(&settings, Some(PACK_CRC)), keep);
            policy.set_revision(3);
            assert!(!policy.keep_settings(&settings, Some(PACK_CRC)));
        }
    }

    #[test]
    fn the_choice_of_the_player_stays_until_the_pack_bumps_its_revision() {
        let (_dir, game, _) = game(None);
        assert_eq!(
            choose(&game, 1),
            (true, r#"{"revision":1,"settingsCrc":{}}"#.to_owned())
        );
        fs::write(game.iris_properties(), "shaderPack=perso.zip\n").unwrap();
        assert!(!choose(&game, 1).0);
        assert_eq!(
            fs::read_to_string(game.iris_properties()).unwrap(),
            "shaderPack=perso.zip\n"
        );
        let (applied, state) = choose(&game, 2);
        assert!(applied && state.contains("\"revision\":2"));
        assert!(
            fs::read_to_string(game.iris_properties())
                .unwrap()
                .contains("shaderPack=pack.zip")
        );
    }
}
