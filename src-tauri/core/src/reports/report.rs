use std::io;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::auth::offline_account::dashed;
use crate::minecraft::ExitTrigger;
use crate::shared::digest::hex;
use crate::shared::files::FileError;

#[derive(Debug, Error)]
pub(crate) enum ReportError {
    #[error(transparent)]
    File(#[from] FileError),
    #[error("compression du rapport impossible : {0}")]
    Compress(#[from] io::Error),
    #[error("rapport illisible : {0}")]
    Json(#[from] serde_json::Error),
    #[error("numéro de rapport impossible à tirer : {0}")]
    Random(#[from] getrandom::Error),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReportTrigger {
    CrashEarly,
    Crash,
    SyncFailed,
    LaunchFailed,
    Manual,
}

impl ReportTrigger {
    pub(super) fn name(self) -> &'static str {
        match self {
            Self::CrashEarly => "crash_early",
            Self::Crash => "crash",
            Self::SyncFailed => "sync_failed",
            Self::LaunchFailed => "launch_failed",
            Self::Manual => "manual",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct ReportFile {
    pub(crate) name: String,
    pub(crate) content: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LauncherReport {
    pub(crate) report_id: String,
    pub(crate) launcher_version: String,
    pub(crate) pack_version: String,
    pub(crate) os: String,
    pub(crate) arch: String,
    pub(crate) java_version: String,
    pub(crate) ram_mb: u64,
    pub(crate) trigger: ReportTrigger,
    pub(crate) summary: Vec<String>,
    pub(crate) files: Vec<ReportFile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) gpu: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) player_name: Option<String>,
}

impl LauncherReport {
    pub(super) fn short_code(&self) -> String {
        self.report_id.chars().take(8).collect()
    }
}

pub(super) fn new_report_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    let [_, _, _, _, _, _, version, _, variant, ..] = &mut bytes;
    *version = (*version & 0x0f) | 0x40;
    *variant = (*variant & 0x3f) | 0x80;
    Ok(dashed(&hex(&bytes)))
}

impl From<ExitTrigger> for ReportTrigger {
    fn from(trigger: ExitTrigger) -> Self {
        match trigger {
            ExitTrigger::CrashEarly => Self::CrashEarly,
            ExitTrigger::Crash => Self::Crash,
        }
    }
}
