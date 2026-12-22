use std::collections::HashSet;
use std::env;
use std::path::{Path, PathBuf};

use sysinfo::System;

use super::ReportError;
use super::redactor::Redactor;
use super::report::{LauncherReport, ReportFile, ReportTrigger, new_report_id};
use crate::crashes::session_evidence::{SessionEvidence, read_file_tail, trim_to_tail};
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::paths::home_dir;
use crate::shared::pattern::Pattern;
use crate::system::{platform_name, processor_name};

const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;
pub(super) const MAX_REPORT_JSON_BYTES: usize = 5 * 1024 * 1024;
const SUMMARY_MAX_TAGS: usize = 20;
const SUMMARY_TAG_LENGTH: usize = 200;
const PANEL_FILE_NAME_MAX: usize = 128;

static PANEL_FILE_NAME: Pattern = Pattern::new(r"^[A-Za-z0-9._-]+$");

pub(super) struct SessionFacts<'run> {
    pub(super) trigger: ReportTrigger,
    pub(super) summary: &'run [String],
    pub(super) since_ms: f64,
    pub(super) instance: &'run GameInstance,
    pub(super) ram_mb: u64,
    pub(super) pack_version: String,
    pub(super) java_version: String,
    pub(super) gpu: Option<String>,
    pub(super) player_name: Option<String>,
}

#[derive(Debug)]
pub(super) struct ReportCollector {
    launcher_log: PathBuf,
    launcher_version: String,
    redactor: Redactor,
}

impl ReportCollector {
    pub(super) fn new(launcher_log: PathBuf, launcher_version: String) -> Self {
        Self {
            launcher_log,
            launcher_version,
            redactor: Redactor::new(&home_dir().to_string_lossy(), &local_names()),
        }
    }

    pub(super) fn collect(&self, facts: SessionFacts<'_>) -> Result<LauncherReport, ReportError> {
        let mut report = LauncherReport {
            report_id: new_report_id()?,
            launcher_version: self.launcher_version.clone(),
            pack_version: facts.pack_version,
            os: platform_name().to_owned(),
            arch: processor_name().to_owned(),
            java_version: facts.java_version,
            ram_mb: facts.ram_mb,
            trigger: facts.trigger,
            summary: facts
                .summary
                .iter()
                .map(|tag| {
                    let masked = self.redactor.redact(tag);
                    masked.trim().chars().take(SUMMARY_TAG_LENGTH).collect()
                })
                .filter(|tag: &String| !tag.is_empty())
                .take(SUMMARY_MAX_TAGS)
                .collect(),
            files: self.files_of(&SessionEvidence::new(facts.instance, facts.since_ms)),
            gpu: facts.gpu.map(|gpu| self.redactor.redact(&gpu)),
            player_name: facts.player_name,
        };
        fit(&mut report)?;
        Ok(report)
    }

    fn files_of(&self, evidence: &SessionEvidence<'_>) -> Vec<ReportFile> {
        let accepted = |file: &PathBuf| panel_limit(file).is_some();
        [
            Some(self.launcher_log.clone()),
            evidence.latest_log(),
            evidence.crash_reports().into_iter().find(accepted),
            evidence.hs_err_logs().into_iter().find(accepted),
        ]
        .into_iter()
        .flatten()
        .filter_map(|file| {
            let limit = panel_limit(&file)?;
            let content = read_file_tail(&file, limit);
            (!content.is_empty()).then(|| ReportFile {
                name: files::file_name(&file),
                content: trim_to_tail(&self.redactor.redact(&content), limit),
            })
        })
        .collect()
    }
}

fn local_names() -> Vec<String> {
    let host = System::host_name().unwrap_or_default();
    let user = env::var(if cfg!(windows) { "USERNAME" } else { "USER" })
        .unwrap_or_else(|_| files::file_name(&home_dir()));
    let host = host.strip_suffix(".local").unwrap_or(&host).to_owned();
    HashSet::from([host, user]).into_iter().collect()
}

fn panel_limit(file: &Path) -> Option<u64> {
    let name = files::file_name(file);
    if name.len() > PANEL_FILE_NAME_MAX || name.contains("..") || !PANEL_FILE_NAME.is_match(&name) {
        return None;
    }
    match name.as_str() {
        "launcher.log" => Some(256 * KIB),
        "latest.log" => Some(512 * KIB),
        _ if is_java_crash(&name) || (name.starts_with("crash-") && is_text(&name)) => Some(MIB),
        _ => None,
    }
}

fn is_java_crash(name: &str) -> bool {
    name.starts_with("hs_err_pid")
}

fn is_text(name: &str) -> bool {
    name.strip_suffix(".txt").is_some()
}

fn fit(report: &mut LauncherReport) -> Result<(), ReportError> {
    let optional = |name: &str| is_java_crash(name) || is_text(name);
    while too_big(report)? && halve_largest(&mut report.files, optional) {}
    for droppable in [is_java_crash, is_text] {
        if too_big(report)? {
            report.files.retain(|file| !droppable(&file.name));
        }
    }
    while too_big(report)? && halve_largest(&mut report.files, |_| true) {}
    if too_big(report)? {
        report.files.clear();
    }
    Ok(())
}

fn too_big(report: &LauncherReport) -> Result<bool, ReportError> {
    Ok(serde_json::to_vec(report)?.len() > MAX_REPORT_JSON_BYTES)
}

fn halve_largest(files: &mut [ReportFile], accepts: impl Fn(&str) -> bool) -> bool {
    let largest = files
        .iter_mut()
        .filter(|file| accepts(&file.name) && file.content.len() > 1)
        .max_by_key(|file| file.content.len());
    let Some(largest) = largest else {
        return false;
    };
    let middle = largest.content.len().div_ceil(2);
    let start = largest.content.ceil_char_boundary(middle);
    largest.content.drain(..start);
    true
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;

    struct Session {
        dir: TempDir,
        instance: GameInstance,
        collector: ReportCollector,
    }

    impl Session {
        fn new(names: &[&str]) -> Self {
            let dir = tempfile::tempdir().unwrap();
            let instance = GameInstance::new(dir.path().join("game"));
            fs::create_dir_all(instance.logs_dir()).unwrap();
            fs::create_dir_all(instance.crash_reports_dir()).unwrap();
            let names: Vec<String> = names.iter().map(|&name| name.to_owned()).collect();
            let collector = ReportCollector {
                launcher_log: dir.path().join("launcher.log"),
                launcher_version: "2.1.0".to_owned(),
                redactor: Redactor::new("/home/alice", &names),
            };
            Self {
                dir,
                instance,
                collector,
            }
        }

        fn collect(&self, summary: &[&str], since_ms: f64) -> LauncherReport {
            let summary: Vec<String> = summary.iter().map(|&tag| tag.to_owned()).collect();
            self.collector
                .collect(SessionFacts {
                    trigger: ReportTrigger::Crash,
                    summary: &summary,
                    since_ms,
                    instance: &self.instance,
                    ram_mb: 8192,
                    pack_version: "0.9.5".to_owned(),
                    java_version: "21.0.8".to_owned(),
                    gpu: Some("10de:2684".to_owned()),
                    player_name: Some("Sacha".to_owned()),
                })
                .unwrap()
        }
    }

    fn names(report: &LauncherReport) -> Vec<&str> {
        report.files.iter().map(|file| file.name.as_str()).collect()
    }

    #[test]
    fn the_logs_of_the_session_are_cut_and_masked() {
        let session = Session::new(&[]);
        let latest = format!("{}\n/home/alice 192.168.1.2", "b".repeat(512 * 1024));
        fs::write(session.dir.path().join("launcher.log"), "prêt\n").unwrap();
        fs::write(session.instance.latest_log(), latest).unwrap();
        let crashes = session.instance.crash_reports_dir();
        fs::write(crashes.join("crash-1.txt"), "Description: récent").unwrap();
        fs::write(crashes.join("notes.txt"), "à part").unwrap();
        fs::write(session.instance.dir().join("hs_err_pid42.log"), "SIGSEGV").unwrap();

        let report = session.collect(&["  /home/alice/x ", " "], 0.0);
        assert_eq!(report.summary, ["<user>/x"]);
        assert_eq!(
            names(&report),
            [
                "launcher.log",
                "latest.log",
                "crash-1.txt",
                "hs_err_pid42.log"
            ]
        );
        assert_eq!(report.files[1].content, "[début tronqué]\n<user> <ip>");
        assert_eq!(report.report_id.len(), 36);
        let sent = serde_json::to_value(&report).unwrap();
        assert_eq!(sent["ramMb"], 8192);
        assert_eq!(sent["playerName"], "Sacha");
        assert_eq!(sent["trigger"], "crash");
    }

    #[test]
    fn files_of_an_earlier_session_stay_out() {
        let session = Session::new(&[]);
        fs::write(session.instance.latest_log(), "hier").unwrap();
        fs::write(
            session.instance.crash_reports_dir().join("crash-1.txt"),
            "hier",
        )
        .unwrap();
        let later = files::clock_ms(files::now_ms()) + 60_000.0;
        assert_eq!(names(&session.collect(&[], later)), Vec::<&str>::new());
    }

    #[test]
    fn masks_that_lengthen_the_text_stay_under_the_limit() {
        let session = Session::new(&["zed"]);
        fs::write(session.instance.latest_log(), "zed ok\n".repeat(74_000)).unwrap();
        let report = session.collect(&[], 0.0);
        let content = &report.files[0].content;
        assert!(content.len() <= 512 * 1024 && content.starts_with("[début tronqué]\n<local>"));
    }

    #[test]
    fn a_report_that_json_swells_is_brought_under_the_limit() {
        let session = Session::new(&[]);
        let noise = "\u{1}".repeat(1024 * 1024);
        fs::write(session.instance.latest_log(), "utile\n").unwrap();
        fs::write(
            session.instance.crash_reports_dir().join("crash-1.txt"),
            &noise,
        )
        .unwrap();
        fs::write(session.instance.dir().join("hs_err_pid1.log"), &noise).unwrap();
        let report = session.collect(&[], 0.0);
        assert!(serde_json::to_vec(&report).unwrap().len() <= MAX_REPORT_JSON_BYTES);
        assert_eq!(report.files[0].content, "utile\n");
    }
}
