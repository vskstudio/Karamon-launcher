use std::env;
use std::error::Error;
use std::io::{self, Write};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use karamon_core::auth::{AccountStore, AuthSession, TokenStore};
use karamon_core::config::{Config, MachineProfile, apply_first_run_defaults};
use karamon_core::java::{JavaDetector, JavaProvisioner};
use karamon_core::minecraft::{
    FabricInstaller, MinecraftLauncher, MinecraftLauncherOptions, MinecraftSetup,
};
use karamon_core::shared::feedback::Feedback;
use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::http::HttpClient;
use karamon_core::shared::identity::JAVA_MAJOR;
use karamon_core::shared::locked::locked;
use karamon_core::shared::paths::Paths;
use karamon_core::shared::profile::KaramonProfile;
use karamon_core::system::SystemInfo;

const VERSION: &str = env!("CARGO_PKG_VERSION");
const USAGE: &str = "Usage : essai <dossier d'essai> [repair]";

fn say(message: &str) {
    drop(writeln!(io::stdout(), "{message}"));
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = env::args().skip(1);
    let root = PathBuf::from(args.next().ok_or(USAGE)?);
    let repair = args.next().is_some_and(|mode| mode == "repair");
    let paths = Paths::new(root.join(".karamon-launcher"));
    let official_dir = root.join(".minecraft");
    let log = Arc::new(FileLog::new(paths.launcher_log()));
    let profile = KaramonProfile::embedded();
    let http = Arc::new(HttpClient::new(VERSION)?);
    let auth = Arc::new(AuthSession::new(
        Arc::clone(&http),
        TokenStore::new(paths.auth_cache()),
        AccountStore::new(paths.accounts_file()),
    ));
    let account = auth.login_offline("EssaiV2")?;
    say(&format!("Compte : {} ({})", account.name, account.id));

    let setup = MinecraftSetup::new(
        FabricInstaller::new(
            Arc::clone(&http),
            &profile.minecraft,
            &profile.fabric_version,
        ),
        official_dir.clone(),
    );
    let config = Mutex::new(Config::load(paths.config_file(), Arc::clone(&log)));
    let minecraft = MinecraftLauncher::new(MinecraftLauncherOptions {
        java: JavaProvisioner::new(
            &paths,
            Arc::clone(&http),
            Arc::new(JavaDetector::for_launcher(&paths)),
            JAVA_MAJOR,
        ),
        paths,
        http,
        auth,
        profile,
        official_dir,
        launcher_version: VERSION.to_owned(),
    });
    let session = minecraft.session(&locked(&config).get());
    let system = SystemInfo::read(VERSION);
    let machine = MachineProfile {
        total_mem_mb: system.total_mem_mb,
        low_end_reasons: &system.low_end_reasons,
    };
    apply_first_run_defaults(&mut locked(&config), &session.instance, machine, &log)?;
    say(&format!(
        "Installation : {:?}",
        setup.run(&config, &minecraft)?
    ));

    let config = locked(&config).get_read()?;
    let feedback = Feedback::new(&say, &|_| {});
    if repair {
        say(&format!(
            "Réparation : {:?}",
            minecraft.repair(&config, feedback)?
        ));
        return Ok(());
    }
    let game = minecraft.prepare(&config, feedback, &say)?;
    let command = game.command();
    say(&format!("Dossier : {}", command.dir.display()));
    say(&format!(
        "Commande : {} {}",
        command.program.display(),
        command.args.join(" ")
    ));
    Ok(())
}
