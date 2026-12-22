use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::thread;

use serde::Deserialize;

use super::super::game_process::for_each_line;
use super::HorizonError;
use crate::shared::child_process::without_console;
use crate::shared::feedback::Feedback;
use crate::shared::files;
use crate::shared::locked::locked;

const CLIENT: &str = if cfg!(windows) {
    "horizon-client.exe"
} else {
    "horizon-client"
};
const PREPARE: &str = if cfg!(windows) {
    "horizon-prepare.exe"
} else {
    "horizon-prepare"
};
const LOCK: &str = "research-lock.json";

#[derive(Debug, Deserialize)]
struct Lock {
    minecraft: LockedMinecraft,
}

#[derive(Debug, Deserialize)]
pub(super) struct LockedMinecraft {
    pub(super) version: String,
    pub(super) java_major: u32,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct PrepareLine {
    message: Option<String>,
    fraction: Option<f64>,
    error: Option<String>,
}

#[derive(Debug)]
pub(super) struct PrepareInput<'run> {
    pub(super) minecraft_dir: &'run Path,
    pub(super) server_jar: &'run Path,
    pub(super) java: &'run Path,
    pub(super) output: &'run Path,
}

#[derive(Debug)]
pub(super) struct HorizonEngine {
    dir: PathBuf,
}

impl HorizonEngine {
    pub(super) fn open(dir: &Path) -> Option<Self> {
        let nested = files::names_in(dir).into_iter().map(|name| dir.join(name));
        [dir.to_owned()]
            .into_iter()
            .chain(nested)
            .find(|dir| {
                [CLIENT, PREPARE, LOCK].map(|name| files::is_file(&dir.join(name))) == [true; 3]
            })
            .map(|dir| Self { dir })
    }

    pub(super) fn client(&self) -> PathBuf {
        self.dir.join(CLIENT)
    }

    #[cfg(unix)]
    pub(super) fn make_executable(&self) -> Result<(), HorizonError> {
        use std::fs::{Permissions, set_permissions};
        use std::os::unix::fs::PermissionsExt;

        for program in [CLIENT, PREPARE] {
            set_permissions(self.dir.join(program), Permissions::from_mode(0o755))
                .map_err(|source| HorizonError::Start { program, source })?;
        }
        Ok(())
    }

    pub(super) fn minecraft(&self) -> Result<LockedMinecraft, HorizonError> {
        files::read_text(&self.dir.join(LOCK))
            .ok()
            .and_then(|text| serde_json::from_str::<Lock>(&text).ok())
            .map(|lock| lock.minecraft)
            .ok_or(HorizonError::Incomplete(LOCK))
    }

    pub(super) fn is_ready(&self, prepared: &Path) -> Result<bool, HorizonError> {
        if !prepared.is_dir() {
            return Ok(false);
        }
        let mut command = Command::new(self.dir.join(PREPARE));
        command
            .arg("--check")
            .arg("--output")
            .arg(prepared)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        without_console(&mut command)
            .status()
            .map(|status| status.success())
            .map_err(not_started)
    }

    pub(super) fn prepare(
        &self,
        input: &PrepareInput<'_>,
        feedback: Feedback<'_>,
        log: &(dyn Fn(&str) + Sync),
    ) -> Result<(), HorizonError> {
        let mut command = Command::new(self.dir.join(PREPARE));
        command
            .arg("--prepare")
            .arg("--server-jar")
            .arg(input.server_jar)
            .arg("--minecraft-dir")
            .arg(input.minecraft_dir)
            .arg("--java-home")
            .arg(java_home(input.java))
            .arg("--output")
            .arg(input.output)
            .args(["--complete", "--progress", "json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = without_console(&mut command).spawn().map_err(not_started)?;
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());
        let failure = Mutex::new(None);
        thread::scope(|scope| {
            scope.spawn(|| stderr.map(|stream| for_each_line(stream, log)));
            if let Some(stream) = stdout {
                for_each_line(stream, &|line| {
                    let Ok(step) = serde_json::from_str::<PrepareLine>(line) else {
                        log(line);
                        return;
                    };
                    if let Some(message) = step.message {
                        feedback.status(format!("Préparation d'Horizon : {message}"));
                    }
                    if let Some(fraction) = step.fraction {
                        feedback.progress(fraction.clamp(0.0, 1.0));
                    }
                    if let Some(error) = step.error {
                        *locked(&failure) = Some(error);
                    }
                });
            }
        });
        let status = child.wait().map_err(not_started)?;
        if status.success() {
            return Ok(());
        }
        let reason = locked(&failure)
            .take()
            .unwrap_or_else(|| format!("{PREPARE} s'est arrêté ({status})"));
        Err(HorizonError::Preparation(reason))
    }
}

fn not_started(source: io::Error) -> HorizonError {
    HorizonError::Start {
        program: PREPARE,
        source,
    }
}

fn java_home(java: &Path) -> &Path {
    java.parent().and_then(Path::parent).unwrap_or(java)
}
