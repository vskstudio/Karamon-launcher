#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod events;
mod launcher;
mod main_window;
mod microsoft_window;
mod request;

use std::error::Error;
use std::panic;
use std::sync::Arc;
use std::thread;

use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::paths::Paths;
use karamon_core::system::{platform_name, processor_name};
use serde::Serialize;
use serde_json::Value;
use tauri::async_runtime::spawn_blocking;
use tauri::{App, AppHandle, Manager, RunEvent};

use crate::launcher::{Launcher, LauncherError};

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Outcome {
    Done { ok: bool, value: Value },
    Failed { ok: bool, message: String },
}

impl From<Result<Value, LauncherError>> for Outcome {
    fn from(answer: Result<Value, LauncherError>) -> Self {
        match answer {
            Ok(value) => Self::Done { ok: true, value },
            Err(cause) => Self::Failed {
                ok: false,
                message: cause.to_string(),
            },
        }
    }
}

#[tauri::command]
async fn request(app: AppHandle, channel: String, input: Option<Value>) -> Result<Outcome, String> {
    spawn_blocking(move || {
        app.state::<Launcher>()
            .answer(&channel, input.unwrap_or_default())
            .into()
    })
    .await
    .map_err(|cause| cause.to_string())
}

fn main() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| reopen(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .invoke_handler(tauri::generate_handler![request])
        .setup(|app| start(app))
        .build(tauri::generate_context!())?
        .run(follow);
    Ok(())
}

fn start(app: &App) -> Result<(), Box<dyn Error>> {
    let paths = Paths::of_this_user();
    let log = Arc::new(FileLog::new(paths.launcher_log()));
    log.info(&format!(
        "Karamon Launcher {} démarré ({} {}, Tauri {})",
        app.package_info().version,
        platform_name(),
        processor_name(),
        tauri::VERSION
    ));
    let crashes = Arc::clone(&log);
    panic::set_hook(Box::new(move |crash| {
        crashes.error(&format!("Exception non gérée : {crash}"));
    }));
    app.manage(Launcher::new(app.handle(), paths, log)?);
    app.state::<Launcher>().start()?;
    Ok(())
}

fn reopen(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || app.state::<Launcher>().window_requested());
}

fn follow(app: &AppHandle, event: RunEvent) {
    #[cfg(target_os = "macos")]
    if let RunEvent::Reopen { .. } = event {
        reopen(app);
        return;
    }
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
    {
        api.prevent_exit();
        app.state::<Launcher>().all_windows_closed();
    }
}
