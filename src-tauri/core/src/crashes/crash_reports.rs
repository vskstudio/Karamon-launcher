use std::cmp::Ordering;
use std::fs;
use std::path::PathBuf;

use serde::Serialize;
use thiserror::Error;

use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::pattern::Pattern;
use crate::shared::player_file_name::{InvalidFileName, player_file_in};

const EXCERPT_LINES: usize = 40;
const EXCERPT_LINES_WITHOUT_DESCRIPTION: usize = 30;
const SUMMARY_CHARS: usize = 80;

static CAUSES: [(Pattern, &str); 8] = [
    (
        Pattern::new(r"(?i)java\.lang\.OutOfMemoryError"),
        "Mémoire insuffisante (OOM)",
    ),
    (
        Pattern::new(r"(?i)java\.lang\.NoSuchMethodError"),
        "Mod incompatible (NoSuchMethod)",
    ),
    (
        Pattern::new(r"(?i)java\.lang\.NoClassDefFoundError"),
        "Mod manquant (NoClassDefFound)",
    ),
    (Pattern::new(r"(?i)Mixin (.+) failed"), "Mixin échoué"),
    (
        Pattern::new(r"(?i)Mod \S+ requires"),
        "Dépendance de mod manquante",
    ),
    (
        Pattern::new(r"(?i)UnsatisfiedLinkError"),
        "Native lib manquante",
    ),
    (Pattern::new(r"(?i)OpenGL"), "Erreur GPU/OpenGL"),
    (
        Pattern::new(r"(?i)Pixel format not accelerated"),
        "Driver GPU",
    ),
];

static DESCRIPTION: Pattern = Pattern::new(r"Description:\s*(.+)");

/// Why a crash report could not be read or deleted.
#[derive(Debug, Error)]
pub enum CrashReportError {
    /// The report name is not a plain file name.
    #[error(transparent)]
    Name(#[from] InvalidFileName),
    /// The report could not be read or deleted.
    #[error(transparent)]
    File(#[from] FileError),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub(crate) struct CrashReport {
    pub(crate) name: String,
    pub(crate) mtime: f64,
    pub(crate) size: u64,
    pub(crate) summary: String,
    pub(crate) excerpt: String,
}

/// The crash reports of a game folder, newest first, each with its summary.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CrashReportsList {
    pub(crate) dir: PathBuf,
    pub(crate) reports: Vec<CrashReport>,
}

pub(crate) fn is_crash_report_name(name: &str) -> bool {
    name.strip_suffix(".txt").is_some()
}

pub(crate) fn summarize_crash(content: &str) -> String {
    CAUSES
        .iter()
        .find(|(cause, _)| cause.is_match(content))
        .map(|(_, tag)| (*tag).to_owned())
        .or_else(|| {
            let found = DESCRIPTION.captures(content)?;
            Some(
                found
                    .get(1)?
                    .as_str()
                    .trim()
                    .chars()
                    .take(SUMMARY_CHARS)
                    .collect(),
            )
        })
        .unwrap_or_else(|| "Crash inconnu".to_owned())
}

/// Lists the crash reports of `instance`. An unreadable report is left out.
pub fn list(instance: &GameInstance) -> CrashReportsList {
    let dir = instance.crash_reports_dir();
    let mut reports: Vec<CrashReport> = files::names_in(&dir)
        .into_iter()
        .filter(|name| is_crash_report_name(name))
        .filter_map(|name| {
            let file = dir.join(&name);
            let meta = fs::metadata(&file).ok().filter(fs::Metadata::is_file)?;
            let content = files::read_text(&file).ok()?;
            Some(CrashReport {
                mtime: files::modified_ms(&meta),
                size: meta.len(),
                summary: summarize_crash(&content),
                excerpt: excerpt(&content),
                name,
            })
        })
        .collect();
    reports.sort_by(|left, right| {
        right
            .mtime
            .partial_cmp(&left.mtime)
            .unwrap_or(Ordering::Equal)
    });
    CrashReportsList { dir, reports }
}

/// Reads a whole crash report.
///
/// # Errors
///
/// Returns [`CrashReportError::Name`] when `name` could leave the folder, and
/// [`CrashReportError::File`] when the report cannot be read.
pub fn read(instance: &GameInstance, name: &str) -> Result<String, CrashReportError> {
    Ok(files::read_text(&report_path(instance, name)?)?)
}

/// Deletes a crash report and returns the ones left.
///
/// # Errors
///
/// Returns [`CrashReportError::Name`] when `name` could leave the folder, and
/// [`CrashReportError::File`] when the file resists.
pub fn delete(instance: &GameInstance, name: &str) -> Result<CrashReportsList, CrashReportError> {
    files::remove_file(&report_path(instance, name)?)?;
    Ok(list(instance))
}

/// The path of a crash report, whether it exists or not.
///
/// # Errors
///
/// Returns [`CrashReportError::Name`] when `name` could leave the folder.
pub fn report_path(instance: &GameInstance, name: &str) -> Result<PathBuf, CrashReportError> {
    Ok(player_file_in(&instance.crash_reports_dir(), name)?)
}

fn excerpt(content: &str) -> String {
    let lines: Vec<&str> = content.split('\n').collect();
    let described = lines.iter().position(|line| line.contains("Description:"));
    let kept = if described.is_some() {
        EXCERPT_LINES
    } else {
        EXCERPT_LINES_WITHOUT_DESCRIPTION
    };
    lines
        .iter()
        .skip(described.unwrap_or(0))
        .take(kept)
        .copied()
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crash_is_named_by_its_cause_then_its_description() {
        assert_eq!(
            summarize_crash("java.lang.OutOfMemoryError: Java heap space"),
            "Mémoire insuffisante (OOM)"
        );
        assert_eq!(
            summarize_crash("Description: Ticking entity\n"),
            "Ticking entity"
        );
        assert_eq!(summarize_crash("rien"), "Crash inconnu");
    }

    #[test]
    fn reports_are_listed_read_and_deleted_inside_their_folder() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        assert_eq!(list(&instance).reports.len(), 0);
        fs::create_dir_all(instance.crash_reports_dir()).unwrap();
        fs::write(
            instance.crash_reports_dir().join("a.txt"),
            "tête\nDescription: Boum\nsuite",
        )
        .unwrap();
        fs::write(instance.crash_reports_dir().join("b.log"), "").unwrap();

        let found = list(&instance).reports;
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].excerpt, "Description: Boum\nsuite");
        assert_eq!(
            read(&instance, "a.txt").unwrap(),
            "tête\nDescription: Boum\nsuite"
        );
        assert!(matches!(
            read(&instance, "../options.txt"),
            Err(CrashReportError::Name(_))
        ));
        assert_eq!(delete(&instance, "a.txt").unwrap().reports.len(), 0);
    }
}
