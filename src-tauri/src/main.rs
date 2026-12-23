//! `karamon-launcher`: the window of the Karamon launcher.
//!
//! Desktop app on Windows, macOS and Linux. The interface sends each request
//! to a worker thread, and `karamon-core` answers it. Nothing goes to the
//! terminal: diagnostics are written to the launcher log.
//!
//! | Exit code | Meaning |
//! |---|---|
//! | 0 | the player quit, or the launcher was already open |
//! | 1 | the window system does not start |
//! | 101 | the launcher could not be set up, and the log says why |

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checkout_window;
mod events;
mod launcher;
mod main_window;
mod microsoft_window;
mod request;
mod updater;

use std::panic;
use std::sync::Arc;
use std::thread;

use karamon_core::screenshots;
use karamon_core::shared::file_log::FileLog;
use karamon_core::shared::http::HttpError;
use karamon_core::shared::paths::Paths;
use karamon_core::system::{platform_name, processor_name};
use serde::{Serialize, Serializer};
use serde_json::Value;
use tauri::async_runtime::spawn_blocking;
use tauri::http::header::CONTENT_TYPE;
use tauri::http::{self, HeaderValue, StatusCode};
use tauri::{App, AppHandle, Manager, RunEvent, UriSchemeResponder, WebviewWindow};
use thiserror::Error;

use crate::launcher::{Launcher, LauncherError};

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Outcome {
    Done { ok: bool, value: Value },
    Failed { ok: bool, message: String },
}

#[derive(Debug, Error)]
enum RequestError {
    #[error("fenêtre non autorisée")]
    ForeignWindow,
    #[error(transparent)]
    Interrupted(#[from] tauri::Error),
}

impl Serialize for RequestError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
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

#[derive(Debug, Error)]
enum StartError {
    #[error(transparent)]
    Http(#[from] HttpError),
    #[error(transparent)]
    Window(#[from] tauri::Error),
}

#[tauri::command]
async fn request(
    window: WebviewWindow,
    channel: String,
    input: Option<Value>,
) -> Result<Outcome, RequestError> {
    if window.label() != main_window::LABEL {
        return Err(RequestError::ForeignWindow);
    }
    let app = window.app_handle().clone();
    let answered = spawn_blocking(move || {
        app.state::<Launcher>()
            .answer(&channel, input.unwrap_or_default())
    });
    Ok(answered.await?.into())
}

fn main() -> Result<(), tauri::Error> {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| reopen(app)))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol(
            screenshots::SCHEME,
            |context, asked, responder| screenshot(context.app_handle(), asked, responder),
        )
        .invoke_handler(tauri::generate_handler![request])
        .setup(|app| Ok(start(app)?))
        .build(tauri::generate_context!())?
        .run(follow);
    Ok(())
}

fn start(app: &App) -> Result<(), StartError> {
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
    app.manage(Launcher::new(app.handle(), &paths, log)?);
    app.state::<Launcher>().start()?;
    Ok(())
}

fn screenshot(app: &AppHandle, asked: http::Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = app.clone();
    thread::spawn(move || {
        let found = app.state::<Launcher>().screenshot(asked.uri().path());
        responder.respond(found.map_or_else(
            || {
                let mut refused = http::Response::new(Vec::new());
                *refused.status_mut() = StatusCode::FORBIDDEN;
                refused
            },
            |image| {
                let mut served = http::Response::new(image.bytes);
                served
                    .headers_mut()
                    .insert(CONTENT_TYPE, HeaderValue::from_static(image.media_type));
                served
            },
        ));
    });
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
    if matches!(event, RunEvent::Exit) {
        app.state::<Launcher>().leaving();
    }
    if let RunEvent::ExitRequested {
        code: None, api, ..
    } = event
    {
        api.prevent_exit();
        app.state::<Launcher>().all_windows_closed();
    }
}
