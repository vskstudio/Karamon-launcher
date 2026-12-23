use std::cmp::Ordering;
use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use serde::Serialize;

use crate::shared::child_process::banner_within;
use crate::shared::pattern::Pattern;

pub(super) const SCAN_TIMEOUT: Duration = Duration::from_secs(4);
pub(super) const CHOSEN_JAVA_TIMEOUT: Duration = Duration::from_secs(30);
const SYSTEM_VENDOR: &str = "system";
pub(super) const JAVA_EXECUTABLE: &str = if cfg!(windows) { "java.exe" } else { "java" };

const WINDOWS_INSTALL_ROOTS: &[&str] = &[
    r"C:\Program Files\Java",
    r"C:\Program Files\Eclipse Adoptium",
    r"C:\Program Files\Microsoft",
    r"C:\Program Files\Zulu",
    r"C:\Program Files\Amazon Corretto",
    r"C:\Program Files (x86)\Java",
];
const POSIX_INSTALL_ROOTS: &[&str] = &[
    "/usr/lib/jvm",
    "/usr/java",
    "/Library/Java/JavaVirtualMachines",
    "/opt/java",
    "/opt/homebrew/opt",
];
const BIN_DIRS_IN_A_JAVA_HOME: &[&str] = &["bin", "Contents/Home/bin", "jre/bin"];

static VERSION: Pattern = Pattern::new(r#"version "([^"]+)""#);
static KNOWN_VENDORS: [(Pattern, &str); 6] = [
    (Pattern::new("(?i)Temurin|Adoptium"), "Temurin"),
    (Pattern::new("(?i)Zulu"), "Azul Zulu"),
    (Pattern::new("(?i)Corretto"), "Corretto"),
    (Pattern::new("(?i)OpenJDK"), "OpenJDK"),
    (Pattern::new("(?i)HotSpot"), "Oracle"),
    (Pattern::new("(?i)GraalVM"), "GraalVM"),
];

/// A Java installation found on the machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JavaInstall {
    pub(crate) path: String,
    pub(crate) version: String,
    pub(crate) major: u32,
    pub(crate) vendor: String,
}

pub(super) fn install_roots() -> Vec<PathBuf> {
    let roots: &[&str] = if cfg!(windows) {
        WINDOWS_INSTALL_ROOTS
    } else {
        POSIX_INSTALL_ROOTS
    };
    roots.iter().map(PathBuf::from).collect()
}

pub(super) fn executables_under(root: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(root) else {
        return Vec::new();
    };
    let mut homes: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    homes.sort();
    homes
        .iter()
        .flat_map(|home| {
            BIN_DIRS_IN_A_JAVA_HOME
                .iter()
                .map(|bin| home.join(bin).join(JAVA_EXECUTABLE))
        })
        .filter(|candidate| candidate.exists())
        .collect()
}

pub(super) fn candidates(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = roots
        .iter()
        .flat_map(|root| executables_under(root))
        .collect();
    found.push(PathBuf::from(JAVA_EXECUTABLE));
    if let Some(home) = env::var_os("JAVA_HOME").filter(|home| !home.is_empty()) {
        found.push(Path::new(&home).join("bin").join(JAVA_EXECUTABLE));
    }
    let mut seen = HashSet::new();
    found.retain(|candidate| seen.insert(candidate.clone()));
    found
}

pub(super) fn probe(java: &Path, timeout: Duration) -> Option<JavaInstall> {
    let banner = banner_within(Command::new(java).arg("-version"), timeout)
        .ok()
        .flatten()?;
    Some(describe(java, &banner))
}

fn describe(java: &Path, banner: &str) -> JavaInstall {
    let version = VERSION
        .captures(banner)
        .and_then(|found| found.get(1))
        .map_or("?", |found| found.as_str())
        .to_owned();
    let unknown_vendor = if java == Path::new(JAVA_EXECUTABLE) {
        SYSTEM_VENDOR
    } else {
        ""
    };
    let vendor = KNOWN_VENDORS
        .iter()
        .find(|(pattern, _)| pattern.is_match(banner))
        .map_or(unknown_vendor, |(_, vendor)| vendor);
    JavaInstall {
        path: java.to_string_lossy().into_owned(),
        major: java_major(&version),
        version,
        vendor: vendor.to_owned(),
    }
}

pub(crate) fn java_major(version: &str) -> u32 {
    match version_numbers(version).as_slice() {
        [1, major, ..] | [major, ..] => *major,
        [] => 0,
    }
}

fn version_numbers(version: &str) -> Vec<u32> {
    version
        .split(|letter: char| !letter.is_ascii_digit())
        .filter_map(|number| number.parse().ok())
        .collect()
}

pub(crate) fn newest_java_first(left: &JavaInstall, right: &JavaInstall) -> Ordering {
    right
        .major
        .cmp(&left.major)
        .then_with(|| version_numbers(&right.version).cmp(&version_numbers(&left.version)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn install(version: &str) -> JavaInstall {
        JavaInstall {
            path: String::new(),
            version: version.to_owned(),
            major: java_major(version),
            vendor: String::new(),
        }
    }

    #[test]
    fn the_major_is_read_from_both_numbering_schemes() {
        let majors = ["1.8.0_402", "21.0.5", "17", "?", ""].map(java_major);
        assert_eq!(majors, [8, 21, 17, 0, 0]);
    }

    #[test]
    fn the_newest_install_comes_first() {
        let mut installs = ["17.0.9", "21.0.2", "1.8.0_402", "21.0.10"].map(install);
        installs.sort_by(newest_java_first);
        assert_eq!(
            installs.map(|java| java.version),
            ["21.0.10", "21.0.2", "17.0.9", "1.8.0_402"]
        );
    }

    #[test]
    fn the_banner_gives_the_version_and_the_vendor() {
        let temurin = "openjdk version \"21.0.5\" 2026-10-15 LTS\nOpenJDK Runtime Environment Temurin-21.0.5+11";
        let found = describe(Path::new("/opt/java/21/bin/java"), temurin);
        assert_eq!(
            (found.version.as_str(), found.major, found.vendor.as_str()),
            ("21.0.5", 21, "Temurin")
        );
        assert_eq!(
            describe(Path::new(JAVA_EXECUTABLE), "java").vendor,
            SYSTEM_VENDOR
        );
        assert_eq!(describe(Path::new("/x/java"), "java").vendor, "");
    }

    #[test]
    fn a_missing_executable_is_not_a_java() {
        assert_eq!(probe(Path::new("/nulle/part/java"), SCAN_TIMEOUT), None);
    }
}
