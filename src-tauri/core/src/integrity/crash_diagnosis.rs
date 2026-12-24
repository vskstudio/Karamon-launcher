use crate::crashes::session_evidence::{SessionEvidence, read_file_tail};
use crate::shared::game_instance::GameInstance;
use crate::shared::pattern::Pattern;

const EARLY_CRASH_WINDOW_MS: u64 = 2 * 60 * 1000;
const LOG_TAIL_BYTES: u64 = 256 * 1024;
const NORMAL_SHUTDOWN_LINE: &str = "[Render thread/INFO]: Stopping!";
const NUL_CONTEXT_LINES: usize = 3;

static SIGNATURES: [(Pattern, &str); 3] = [
    (
        Pattern::new("(?i)zip END header not found"),
        "archive tronquée (zip END header not found)",
    ),
    (
        Pattern::new("ZipException"),
        "archive illisible (ZipException)",
    ),
    (
        Pattern::new(r"Error analyzing \["),
        "mod illisible (Error analyzing)",
    ),
];
static NUL_MARKER: Pattern = Pattern::new(r"\\u0000|\x00");
static JSON_ERROR: Pattern =
    Pattern::new("(?i)Not a JSON Object|json|gson|BEGIN_OBJECT|BEGIN_ARRAY|Malformed");
const NUL_REASON: &str = r"fichier de config rempli d’octets nuls (\u0000)";

pub(crate) fn is_early_crash(exit_code: Option<i32>, started_at_ms: u64, ended_at_ms: u64) -> bool {
    exit_code != Some(0) && ended_at_ms.saturating_sub(started_at_ms) <= EARLY_CRASH_WINDOW_MS
}

pub(crate) fn detect_corruption(text: &str) -> Vec<&'static str> {
    SIGNATURES
        .iter()
        .filter(|(signature, _)| signature.is_match(text))
        .map(|(_, reason)| *reason)
        .chain(nul_near_json_error(text).then_some(NUL_REASON))
        .collect()
}

pub(crate) fn read_crash_evidence(instance: &GameInstance, since_ms: f64) -> String {
    let evidence = SessionEvidence::new(instance, since_ms);
    [
        evidence.newest_crash_report_text(),
        evidence
            .latest_log()
            .map(|log| read_file_tail(&log, LOG_TAIL_BYTES)),
    ]
    .into_iter()
    .flatten()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join("\n")
}

pub(crate) fn stopped_cleanly(instance: &GameInstance, since_ms: f64) -> bool {
    let evidence = SessionEvidence::new(instance, since_ms);
    evidence.newest_crash_report().is_none()
        && evidence
            .latest_log()
            .is_some_and(|log| read_file_tail(&log, LOG_TAIL_BYTES).contains(NORMAL_SHUTDOWN_LINE))
}

fn nul_near_json_error(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    lines.iter().enumerate().any(|(at, line)| {
        NUL_MARKER.is_match(line)
            && lines
                .get(at.saturating_sub(NUL_CONTEXT_LINES)..=at)
                .is_some_and(|context| JSON_ERROR.is_match(&context.join("\n")))
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn a_corrupted_file_is_recognised_in_the_log() {
        assert_eq!(
            detect_corruption("java.util.zip.ZipException: zip END header not found"),
            [
                "archive tronquée (zip END header not found)",
                "archive illisible (ZipException)"
            ]
        );
        assert_eq!(
            detect_corruption("Failed to parse json\nligne\nvaleur \\u0000\\u0000"),
            [NUL_REASON]
        );
        assert_eq!(detect_corruption("valeur \\u0000 loin de tout"), [""; 0]);
        assert_eq!(detect_corruption("java.lang.OutOfMemoryError"), [""; 0]);
    }

    #[test]
    fn a_crash_is_early_during_the_first_two_minutes() {
        assert!(is_early_crash(Some(1), 0, 120_000));
        assert!(is_early_crash(None, 0, 1));
        assert!(!is_early_crash(Some(1), 0, 120_001));
        assert!(!is_early_crash(Some(0), 0, 1));
    }

    #[test]
    fn a_normal_shutdown_leaves_its_line_and_no_report() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        fs::create_dir_all(instance.logs_dir()).unwrap();
        fs::write(
            instance.latest_log(),
            "[12:00:00] [Render thread/INFO]: Stopping!\n",
        )
        .unwrap();
        assert!(stopped_cleanly(&instance, 0.0));
        fs::create_dir_all(instance.crash_reports_dir()).unwrap();
        fs::write(instance.crash_reports_dir().join("crash.txt"), "Boum").unwrap();
        assert!(!stopped_cleanly(&instance, 0.0));
        assert!(read_crash_evidence(&instance, 0.0).starts_with("Boum\n["));
    }
}
