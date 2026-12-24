use tempfile::TempDir;

use super::*;
use crate::auth::{AccountStore, TokenStore};
use crate::java::JavaDetector;

fn launcher() -> (TempDir, MinecraftLauncher) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::new(dir.path().join("launcher"));
    let http = Arc::new(HttpClient::for_local_tests());
    let auth = AuthSession::new(
        Arc::clone(&http),
        TokenStore::new(paths.auth_cache()),
        AccountStore::new(paths.accounts_file()),
    );
    let mut profile = KaramonProfile::embedded();
    "http://127.0.0.1:9/".clone_into(&mut profile.cdn_base_url);
    let launcher = MinecraftLauncher::new(MinecraftLauncherOptions {
        java: JavaProvisioner::new(
            &paths,
            Arc::clone(&http),
            Arc::new(JavaDetector::new(Vec::new())),
            JAVA_MAJOR,
        ),
        paths,
        http,
        auth: Arc::new(auth),
        profile,
        official_dir: dir.path().join("minecraft"),
        launcher_version: "2.0.11".to_owned(),
    });
    (dir, launcher)
}

fn statuses(run: impl FnOnce(Feedback<'_>)) -> Vec<String> {
    let seen = Mutex::new(Vec::new());
    run(Feedback::new(
        &|line| locked(&seen).push(line.to_owned()),
        &|_| (),
    ));
    seen.into_inner().unwrap()
}

#[test]
fn a_running_game_refuses_sync_and_repair_and_postpones_toggles() {
    let (_dir, launcher) = launcher();
    let config = AppConfig::default();
    let running = launcher.session(&config).game_started();
    assert!(launcher.is_running());
    let sodium_off = AppConfig {
        disable_sodium: true,
        ..config.clone()
    };
    let lines = statuses(|feedback| {
        let refusals = [
            launcher.sync_only(&config, feedback),
            launcher.repair(&config, feedback),
        ];
        for refusal in refusals {
            assert!(matches!(
                refusal,
                Err(GameError::Joined(cause)) if matches!(*cause, GameError::GameRunning(_))
            ));
        }
        launcher
            .apply_mod_toggles(&config, &sodium_off, || Ok(sodium_off.clone()), feedback)
            .unwrap();
    });
    assert!(
        matches!(lines.as_slice(), [only] if only.ends_with(": appliqué au prochain lancement du jeu."))
    );
    drop(running);
    assert!(!launcher.is_running());
}

#[test]
fn the_installed_pack_chooses_the_loader_and_the_embedded_one_is_the_fallback() {
    let (_dir, launcher) = launcher();
    let game_dir = launcher.instance_dir(&AppConfig::default());
    let embedded = format!("fabric-loader-{}-1.21.1", launcher.profile.fabric_version);
    assert_eq!(launcher.fabric(&game_dir).version_id(), embedded);
    let state = GameInstance::new(&game_dir).sync_state();
    for (stored, expected) in [
        ("0.19.5", "fabric-loader-0.19.5-1.21.1"),
        ("../../x", embedded.as_str()),
    ] {
        let stored = format!(r#"{{"loaderVersion":"{stored}"}}"#);
        files::write_atomic(&state, stored.as_bytes()).unwrap();
        assert_eq!(launcher.fabric(&game_dir).version_id(), expected);
    }
}

#[cfg(unix)]
#[test]
fn an_installed_pack_starts_offline_with_its_own_loader() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use crate::shared::test_launcher::TestLauncher;

    let test = TestLauncher::new();
    test.use_offline_account();
    let java = test.dir.path().join("java");
    fs::write(&java, "#!/bin/sh\necho 'openjdk version \"21.0.5\"' >&2\n").unwrap();
    fs::set_permissions(&java, fs::Permissions::from_mode(0o755)).unwrap();
    let config = AppConfig {
        java_path: java.to_string_lossy().into_owned(),
        ..AppConfig::default()
    };
    let id = "fabric-loader-0.19.5-1.21.1";
    let profile = test
        .paths
        .versions_dir()
        .join(id)
        .join(format!("{id}.json"));
    let installed = format!(
        r#"{{"id":"{id}","mainClass":"Knot","arguments":{{"game":["${{version_name}}"],"jvm":[]}}}}"#
    );
    files::write_atomic(&profile, installed.as_bytes()).unwrap();
    let state = test.minecraft.session(&config).instance.sync_state();
    let launch = |pack: &str| {
        files::write_atomic(&state, pack.as_bytes()).unwrap();
        test.minecraft
            .prepare(&config, Feedback::new(&|_| (), &|_| ()), &|_| ())
    };

    let unfinished = r#"{"modsEtag":"m","loaderVersion":"0.19.5","stale":["mods/a.jar"]}"#;
    assert!(launch(unfinished).unwrap_err().is_pack_sync());
    let game = launch(r#"{"modsEtag":"m","loaderVersion":"0.19.5"}"#).unwrap();
    assert_eq!(game.command().args.last().unwrap(), id);
}

#[test]
fn the_server_list_is_written_in_the_game_and_in_the_official_launcher() {
    let (dir, launcher) = launcher();
    let config = AppConfig::default();
    let game_dir = launcher.instance_dir(&config);
    let lists = launcher.ensure_server_lists(&game_dir, &config);
    assert!(lists.iter().all(|list| list.result.is_ok()));
    assert!(game_dir.join("servers.dat").exists());
    assert!(dir.path().join("minecraft/servers.dat").exists());
    assert_eq!(
        launcher
            .ensure_server_lists(&dir.path().join("minecraft"), &config)
            .len(),
        1
    );
}

#[test]
fn light_graphics_cap_the_memory_and_keep_the_player_arguments() {
    let config = AppConfig {
        graphics_preset: GraphicsPreset::Light,
        jvm_args: " -Dmoi=1 ".to_owned(),
        ..AppConfig::default()
    };
    let (memory, args) = jvm_settings(&config, 8192, 8000);
    assert_eq!(memory, 4096);
    assert!(args.starts_with("-XX:+UseG1GC ") && args.ends_with(" -Dmoi=1"));
    assert_eq!(
        jvm_settings(&AppConfig::default(), 8192, 8000),
        (8192, String::new())
    );
    assert_eq!(
        statuses(|feedback| warn_about_memory(2048, 6144, feedback)),
        [
            "Graphismes Léger : le jeu démarre avec 2 Go de mémoire (réglage : 6 Go).",
            "Attention : avec 2 Go de mémoire, le pack risque de planter au chargement (il lui faut 4 Go).",
        ]
    );
}
