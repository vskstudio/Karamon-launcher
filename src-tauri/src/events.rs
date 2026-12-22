use std::sync::Arc;

use karamon_core::play::{PlayEvents, RepairOffer};
use karamon_core::reports::{ConsentRequest, ReportEvents};
use karamon_core::shared::file_log::FileLog;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager};

use crate::launcher::Launcher;
use crate::main_window;
use crate::updater::UpdateInstall;

#[derive(Debug, Clone)]
pub(crate) struct WindowEvents {
    app: AppHandle,
    log: Arc<FileLog>,
}

impl WindowEvents {
    pub(crate) fn new(app: AppHandle, log: Arc<FileLog>) -> Self {
        Self { app, log }
    }

    pub(crate) fn update_ready(&self, version: &str, install: UpdateInstall) {
        self.emit(
            "update:ready",
            json!({ "version": version, "install": install }),
        );
    }

    fn emit(&self, channel: &str, payload: impl Serialize + Clone) {
        if let Err(cause) = self.app.emit_to(main_window::LABEL, channel, payload) {
            self.log.warn(&format!(
                "Message {channel} non transmis à la fenêtre : {cause}"
            ));
        }
    }
}

impl PlayEvents for WindowEvents {
    fn status(&self, message: &str) {
        self.log.info(message);
        self.console_line(message);
    }

    fn progress(&self, fraction: f64) {
        self.emit("progress:update", fraction.clamp(0.0, 1.0));
    }

    fn console_line(&self, line: &str) {
        self.emit("status:update", line);
    }

    fn game_running(&self, running: bool) {
        self.app.state::<Launcher>().game_running(running);
        self.emit("game:state", json!({ "running": running }));
    }

    fn horizon_crashed(&self) {
        self.emit("horizon:crashed", ());
    }

    fn repair_offer(&self, offer: RepairOffer) {
        self.emit("repair:offer", offer);
    }

    fn log(&self, message: &str) {
        self.log.info(message);
    }
}

impl ReportEvents for WindowEvents {
    fn consent_requested(&self, request: ConsentRequest) {
        self.emit("reports:consent-request", request);
    }

    fn announce(&self, message: &str) {
        self.console_line(message);
    }

    fn log(&self, message: &str) {
        self.log.info(message);
    }
}
