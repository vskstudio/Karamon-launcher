#[cfg(unix)]
use std::fs;
#[cfg(unix)]
use std::process::Command;

#[cfg(unix)]
use tempfile::TempDir;

use super::*;
use crate::java::JavaDetector;
#[cfg(unix)]
use crate::shared::digest::sha256_hex;
use crate::shared::http::HttpError;
use crate::shared::http::test_server::{Reply, Seen, serve};
use crate::shared::identity::JAVA_MAJOR;
use crate::shared::locked::locked;
use crate::shared::test_launcher::TestLauncher;

#[cfg(unix)]
const PREPARE: &str = r#"#!/bin/sh
case "$1" in
--check) test -f "$3/ok" ;;
*)
  while [ "$1" != "--output" ]; do shift; done
  echo '{"message":"Textures","fraction":0.5}'
  if [ -f "$2.refuse" ]; then
    echo '{"error":"mémoire insuffisante"}'
    exit 1
  fi
  mkdir -p "$2" && touch "$2/ok"
  ;;
esac
"#;

fn horizon() -> (TestLauncher, HorizonLauncher) {
    let launcher = TestLauncher::new();
    let horizon = HorizonLauncher::new(
        &launcher.paths,
        Arc::clone(&launcher.http),
        Arc::clone(&launcher.auth),
        Arc::default(),
    );
    (launcher, horizon)
}

fn java(launcher: &TestLauncher) -> JavaProvisioner {
    JavaProvisioner::new(
        &launcher.paths,
        Arc::clone(&launcher.http),
        Arc::new(JavaDetector::new(Vec::new())),
        JAVA_MAJOR,
    )
}

#[cfg(unix)]
fn build() -> (TempDir, Vec<u8>) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("horizon");
    fs::create_dir(&root).unwrap();
    fs::write(root.join("horizon-client"), "#!/bin/sh\n").unwrap();
    fs::write(root.join("horizon-prepare"), PREPARE).unwrap();
    fs::write(
        root.join("research-lock.json"),
        r#"{"minecraft":{"version":"26.4.1","java_major":25}}"#,
    )
    .unwrap();
    let archive = dir.path().join("horizon.tar.gz");
    let packed = Command::new("tar")
        .arg("-czf")
        .arg(&archive)
        .arg("-C")
        .arg(dir.path())
        .arg("horizon")
        .status()
        .unwrap();
    assert!(packed.success());
    let bytes = fs::read(&archive).unwrap();
    (dir, bytes)
}

#[test]
fn an_offline_account_is_refused_before_anything_is_downloaded() {
    let (launcher, horizon) = horizon();
    launcher.use_offline_account();
    let offer = HorizonOffer::Release {
        url: "http://127.0.0.1:9/horizon.tar.gz".to_owned(),
        sha256: "ab".repeat(32),
    };
    let said = Mutex::new(Vec::new());
    let status = |message: &str| locked(&said).push(message.to_owned());
    let refusal = horizon
        .prepare(
            &ServerInfo::default(),
            &offer,
            &java(&launcher),
            Feedback::new(&status, &|_| {}),
            &|_| {},
        )
        .unwrap_err();
    assert!(refusal.is_horizon_account_refusal());
    assert_eq!(*locked(&said), ["Vérification du compte Minecraft Java..."]);
    assert!(!launcher.paths.horizon_dir().exists());
}

#[cfg(unix)]
#[test]
fn a_verified_build_is_installed_prepared_and_uninstalled_apart_from_java() {
    let (launcher, horizon) = horizon();
    let java_mods = launcher.paths.data_dir().join("minecraft/mods");
    fs::create_dir_all(&java_mods).unwrap();
    let (_built, bytes) = build();
    let sha256 = sha256_hex(&bytes);
    let url = serve(move |_: &Seen| Reply::ok(bytes.clone()));
    let quiet = Feedback::new(&|_| {}, &|_| {});

    let engine = horizon
        .engine(&format!("{url}/horizon.tar.gz"), &sha256, quiet)
        .unwrap();
    assert!(horizon.is_installed());
    assert_eq!(engine.minecraft().unwrap().java_major, 25);

    let prepared = horizon.prepared_dir().join("essai");
    fs::create_dir_all(horizon.prepared_dir()).unwrap();
    assert!(!engine.is_ready(&prepared).unwrap());
    let input = PrepareInput {
        minecraft_dir: horizon.paths.data_dir(),
        server_jar: Path::new("server.jar"),
        java: Path::new("/java/bin/java"),
        output: &prepared,
    };
    let refuse = prepared.with_file_name("essai.refuse");
    fs::write(&refuse, "").unwrap();
    assert_eq!(
        engine
            .prepare(&input, quiet, &|_| {})
            .unwrap_err()
            .to_string(),
        "Préparation d'Horizon impossible : mémoire insuffisante"
    );
    fs::remove_file(&refuse).unwrap();
    engine.prepare(&input, quiet, &|_| {}).unwrap();
    assert!(engine.is_ready(&prepared).unwrap());

    horizon.uninstall().unwrap();
    assert!(!horizon.is_installed());
    assert!(!launcher.paths.horizon_dir().exists());
    assert!(java_mods.is_dir());
}

#[test]
fn a_corrupted_build_is_never_installed() {
    let (_launcher, horizon) = horizon();
    let url = serve(|_: &Seen| Reply::ok("abîmé"));
    let refusal = horizon.engine(
        &format!("{url}/horizon.tar.gz"),
        &"ab".repeat(32),
        Feedback::new(&|_| {}, &|_| {}),
    );
    assert!(matches!(
        refusal,
        Err(GameError::Http(HttpError::Digest { .. }))
    ));
    assert!(!horizon.is_installed());
    assert_eq!(files::names_in(&horizon.engines_dir()), [""; 0]);
    assert_eq!(files::names_in(&horizon.paths.cache_dir()), [""; 0]);
}

#[test]
fn a_running_horizon_is_neither_repaired_nor_removed() {
    let (launcher, horizon) = horizon();
    let _playing = Arc::clone(&horizon.session).game_started();
    assert!(horizon.uninstall().is_err());
    let repair = horizon.repair(
        &HorizonOffer::NoBuild,
        &java(&launcher),
        Feedback::new(&|_| {}, &|_| {}),
        &|_| {},
    );
    assert_eq!(
        repair.unwrap_err().to_string(),
        "Ferme Horizon avant de le réparer."
    );
}

#[test]
fn the_start_line_names_the_server_and_no_session() {
    let args = start_arguments(
        Path::new("/prepared"),
        Path::new("/instance"),
        &ServerInfo {
            host: "play.example".to_owned(),
            port: 25565,
        },
    );
    assert!(args.contains(&"--session-stdin".to_owned()));
    assert!(args.contains(&"play.example:25565".to_owned()));
    assert!(!args.iter().any(|arg| arg.contains("token")));
}
