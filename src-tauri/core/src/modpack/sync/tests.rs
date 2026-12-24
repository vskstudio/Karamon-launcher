use std::fs;
use std::mem;
use std::sync::{Arc, Mutex};

use super::*;
use crate::integrity::zip_tail::is_archive_name;
use crate::modpack::installed_fabric;
use crate::shared::digest::sha1_hex;
use crate::shared::http::test_server::{Reply, Seen, serve};
use crate::shared::zip::fixture::zip_of;

mod cleanup;

const PACK: &[u8] = b"un pack de textures";
const SHADER_SETTINGS: &[u8] = b"SHADOWS=true";

struct KeepExisting;

impl PlayerSettingsKeeper for KeepExisting {
    fn set_revision(&self, _: u64) {}
    fn keep_settings(&self, target: &Path, _: Option<u32>) -> bool {
        target.exists()
    }
    fn settings_installed(&self, _: &Path, _: Option<u32>) {}
    fn is_pack_version(&self, target: &Path) -> bool {
        fs::read(target).unwrap() == SHADER_SETTINGS
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hosting {
    Ranged,
    WholeFiles,
}

struct Pack {
    mods: Vec<u8>,
    assets: Vec<u8>,
    manifest: Option<Vec<u8>>,
}

fn jar(content: &str) -> Vec<u8> {
    zip_of(&[("fabric.mod.json", content.as_bytes())])
}

fn pack(names: &[&str]) -> Pack {
    let contents: Vec<Vec<u8>> = names.iter().map(|name| jar(name)).collect();
    let jars: Vec<(&str, &[u8])> = names
        .iter()
        .copied()
        .zip(contents.iter().map(Vec::as_slice))
        .collect();
    pack_of(&jars, true)
}

fn pack_of(jars: &[(&str, &[u8])], with_folder_and_shader: bool) -> Pack {
    let entry = |name: &str, data: &[u8]| serde_json::json!({ "name": name, "size": data.len(), "sha1": sha1_hex(data) });
    let listed = |entries: Vec<Value>| serde_json::to_vec(&entries).unwrap();
    let configs = zip_of(&[("config/pack.toml", b"a = 1")]);
    let folder = zip_of(&[("Dossier/pack.mcmeta", b"{}")]);
    let mut extracted = entry("Dossier.zip", &folder);
    extracted["extract"] = true.into();
    let mut resource_packs = vec![entry("Textures.zip", PACK), extracted];
    let mut shader_packs = vec![entry("Shader.txt", SHADER_SETTINGS)];
    if !with_folder_and_shader {
        resource_packs.truncate(1);
        shader_packs.clear();
    }
    Pack {
        manifest: None,
        mods: zip_of(jars),
        assets: zip_of(&[
            (
                "mods-manifest.json",
                &listed(jars.iter().map(|(name, data)| entry(name, data)).collect()),
            ),
            ("resourcepacks-manifest.json", &listed(resource_packs)),
            ("shaderpacks-manifest.json", &listed(shader_packs)),
            (
                "overrides-manifest.json",
                &serde_json::to_vec(&entry("overrides.zip", &configs)).unwrap(),
            ),
            ("resourcepacks/Textures.zip", PACK),
            ("resourcepacks/Dossier.zip", &folder),
            ("shaderpacks/Shader.txt", SHADER_SETTINGS),
            ("overrides.zip", &configs),
        ]),
    }
}

struct Player {
    dir: tempfile::TempDir,
    instance: GameInstance,
    served: Arc<Mutex<Pack>>,
    downloads: Arc<Mutex<Vec<String>>>,
    base_url: String,
}

impl Player {
    fn new(hosting: Hosting, first: Pack) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let served = Arc::new(Mutex::new(first));
        let downloads = Arc::new(Mutex::new(Vec::new()));
        let (shown, logged) = (Arc::clone(&served), Arc::clone(&downloads));
        let base_url = serve(move |seen: &Seen| {
            let pack = shown.lock().unwrap();
            if seen.path == "/pack.json" {
                return pack
                    .manifest
                    .as_deref()
                    .map_or_else(|| Reply::status(404), Reply::ok);
            }
            let body = match seen.path.as_str() {
                "/mods.zip" => &pack.mods,
                "/assets.zip" => &pack.assets,
                _ => return Reply::status(404),
            };
            if seen.method == "GET" {
                logged.lock().unwrap().push(seen.path.clone());
            }
            let etag = format!("\"{}\"", sha1_hex(body));
            match hosting {
                Hosting::Ranged => Reply::ranged(seen, body, &etag),
                Hosting::WholeFiles => Reply::ok(body.as_slice()).header("ETag", etag),
            }
        });
        Self {
            instance: GameInstance::new(dir.path().join("jeu")),
            dir,
            served,
            downloads,
            base_url,
        }
    }

    fn sync(&self, verification: Verification) -> (SyncResult, Vec<String>) {
        self.try_sync(verification, &|_| {}).unwrap()
    }

    fn try_sync(
        &self,
        verification: Verification,
        on_status: &(dyn Fn(&str) + Sync),
    ) -> Result<(SyncResult, Vec<String>), PackError> {
        let http = HttpClient::for_local_tests();
        let said = Mutex::new(Vec::new());
        let reached = Mutex::new(0.0);
        let status = |text: &str| {
            said.lock().unwrap().push(text.to_owned());
            on_status(text);
        };
        let progress = |done: f64| *reached.lock().unwrap() = done;
        let result = ModpackSync::new(&http, &["Interdit".to_owned()], "Java 21", None).sync(
            SyncRequest {
                base_url: &self.base_url,
                instance: &self.instance,
                parked_jars: &HashSet::new(),
                player_settings: &KeepExisting,
                verification,
                feedback: Feedback::new(&status, &progress),
            },
        )?;
        assert!((*reached.lock().unwrap() - 1.0_f64).abs() < f64::EPSILON);
        Ok((result, said.into_inner().unwrap()))
    }

    fn publishes(&self, loader_version: &str) {
        let manifest = serde_json::json!({ "version": "1", "loaderVersion": loader_version });
        self.served.lock().unwrap().manifest = Some(manifest.to_string().into_bytes());
    }

    fn synced_fabric(&self) -> Option<String> {
        self.sync(Verification::Changes);
        installed_fabric(&self.instance).map(|fabric| fabric.to_string())
    }

    fn take_downloads(&self) -> usize {
        mem::take(&mut *self.downloads.lock().unwrap()).len()
    }

    fn mods(&self) -> Vec<String> {
        let mut names = files::names_in(&self.instance.mods_dir());
        names.retain(|name| is_archive_name(name));
        names.sort();
        names
    }
}

fn installs_then_has_nothing_left_to_do(hosting: Hosting) {
    let player = Player::new(hosting, pack(&["a.jar", "interdit-1.jar"]));
    let (result, _) = player.sync(Verification::Changes);
    assert_eq!(result.pack_jars, HashSet::from(["a.jar".to_owned()]));
    assert_eq!(player.mods(), ["a.jar"]);
    assert_eq!(
        fs::read(player.instance.mods_dir().join("a.jar")).unwrap(),
        jar("a.jar")
    );
    let packs = player.instance.resource_packs_dir();
    assert_eq!(fs::read(packs.join("Textures.zip")).unwrap(), PACK);
    assert!(packs.join("Dossier/pack.mcmeta").is_file());
    assert!(!packs.join("Dossier.zip").exists());
    assert_eq!(
        fs::read(player.instance.config_dir().join("pack.toml")).unwrap(),
        b"a = 1"
    );
    assert!(player.take_downloads() > 0);

    let (_, said) = player.sync(Verification::Changes);
    assert_eq!(
        said.last().unwrap(),
        "Pack déjà à jour, aucun téléchargement nécessaire."
    );
    assert_eq!(player.take_downloads(), 0);
    assert!(player.dir.path().join("jeu").is_dir());
}

#[test]
fn a_first_install_by_ranges_is_complete_and_the_next_one_downloads_nothing() {
    installs_then_has_nothing_left_to_do(Hosting::Ranged);
}

#[test]
fn a_host_without_ranges_still_gives_a_complete_install() {
    installs_then_has_nothing_left_to_do(Hosting::WholeFiles);
}

#[test]
fn a_damaged_mod_is_reported_and_put_back() {
    let player = Player::new(Hosting::Ranged, pack(&["a.jar", "b.jar"]));
    player.sync(Verification::Changes);
    let file = player.instance.mods_dir().join("a.jar");
    fs::write(&file, b"PK casse").unwrap();
    let (result, said) = player.sync(Verification::Everything);
    assert_eq!(result.damaged, ["mods/a.jar"]);
    assert_eq!(fs::read(file).unwrap(), jar("a.jar"));
    assert!(said.contains(&"Mod réparé: a.jar".to_owned()));
    assert!(!said.contains(&"Mod réparé: b.jar".to_owned()));
}

#[test]
fn an_update_removes_dropped_mods_and_keeps_what_the_player_changed() {
    let player = Player::new(Hosting::Ranged, pack(&["a.jar", "vieux.jar"]));
    player.sync(Verification::Changes);
    let settings = player.instance.shader_packs_dir().join("Shader.txt");
    fs::write(&settings, b"SHADOWS=false").unwrap();
    let own_pack = player.instance.resource_packs_dir().join("Perso.zip");
    fs::write(&own_pack, b"perso").unwrap();

    *player.served.lock().unwrap() = pack(&["a.jar", "neuf.jar"]);
    let (_, said) = player.sync(Verification::Changes);
    assert_eq!(player.mods(), ["a.jar", "neuf.jar"]);
    assert!(said.contains(&"Mod supprimé: vieux.jar".to_owned()));
    assert!(!said.contains(&"+ a.jar".to_owned()));
    assert_eq!(fs::read(settings).unwrap(), b"SHADOWS=false");
    assert!(own_pack.is_file());
}

#[test]
fn the_loader_follows_the_published_pack_up_and_down_without_touching_the_player_files() {
    let player = Player::new(Hosting::Ranged, pack(&["a.jar"]));
    player.publishes("0.18.4");
    assert_eq!(player.synced_fabric().as_deref(), Some("0.18.4"));
    let own_files = [
        player.instance.mods_dir().join("perso.jar"),
        player.instance.options_file(),
        player.instance.dir().join("saves/Monde/level.dat"),
        player.instance.config_dir().join("perso.toml"),
    ];
    for file in &own_files {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, b"perso").unwrap();
    }
    for (jar, loader) in [("b.jar", "0.19.5"), ("a.jar", "0.18.4")] {
        *player.served.lock().unwrap() = pack(&[jar]);
        player.publishes(loader);
        assert_eq!(player.synced_fabric().as_deref(), Some(loader));
        assert_eq!(player.mods(), [jar, "perso.jar"]);
        for file in &own_files {
            assert_eq!(fs::read(file).unwrap(), b"perso");
        }
    }
}

#[test]
fn a_missing_or_hostile_loader_version_keeps_the_last_good_one() {
    let player = Player::new(Hosting::Ranged, pack(&["a.jar"]));
    assert_eq!(player.synced_fabric(), None);
    player.publishes("../../../x");
    assert_eq!(player.synced_fabric(), None);
    player.publishes("0.19.5");
    assert_eq!(player.synced_fabric().as_deref(), Some("0.19.5"));
    for manifest in [
        None,
        Some(&br#"{"version":"1"}"#[..]),
        Some(b"<html>"),
        Some(br#"{"loaderVersion":"0.20.0/../x"}"#),
    ] {
        player.served.lock().unwrap().manifest = manifest.map(<[u8]>::to_vec);
        assert_eq!(player.synced_fabric().as_deref(), Some("0.19.5"));
    }
}

#[test]
fn an_unreachable_host_is_said_and_touches_no_installed_mod() {
    let player = Player::new(Hosting::Ranged, pack(&["a.jar"]));
    player.sync(Verification::Changes);
    let http = HttpClient::for_local_tests();
    let outcome = ModpackSync::new(&http, &[], "Java 21", None).sync(SyncRequest {
        base_url: &format!("{}/absent", player.base_url),
        instance: &player.instance,
        parked_jars: &HashSet::new(),
        player_settings: &KeepExisting,
        verification: Verification::Changes,
        feedback: Feedback::new(&|_| {}, &|_| {}),
    });
    assert!(matches!(outcome, Err(PackError::Unreachable { .. })));
    assert_eq!(player.mods(), ["a.jar"]);
}

#[test]
fn sizes_read_like_the_electron_launcher_wrote_them() {
    let shown = [0, 1536, 5 * MEBI + MEBI / 2, 42 * MEBI, 3 * GIBI / 2].map(format_bytes);
    assert_eq!(shown, ["1 Ko", "2 Ko", "5.5 Mo", "42 Mo", "1.5 Go"]);
}
