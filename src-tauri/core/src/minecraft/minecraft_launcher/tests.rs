use tempfile::TempDir;

use super::*;
use crate::auth::{AccountStore, TokenStore};
use crate::java::JavaDetector;
use crate::shared::identity::JAVA_MAJOR;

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
        assert_eq!(
            refusals.map(|refusal| refusal.unwrap_err().to_string()),
            [
                "Ferme Minecraft avant de synchroniser le pack.",
                "Ferme Minecraft avant de réparer l'installation."
            ]
        );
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
