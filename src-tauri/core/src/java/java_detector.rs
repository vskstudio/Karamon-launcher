use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::java_runtime::{
    CHOSEN_JAVA_TIMEOUT, JavaInstall, SCAN_TIMEOUT, candidates, install_roots, newest_java_first,
    probe,
};
use crate::shared::identity::JAVA_MAJOR;
use crate::shared::locked::locked;
use crate::shared::paths::Paths;

/// Finds the Java installations of the machine, and remembers them.
#[derive(Debug)]
pub struct JavaDetector {
    roots: Vec<PathBuf>,
    known: Mutex<Option<Vec<JavaInstall>>>,
}

impl JavaDetector {
    /// Looks in the usual folders of the system and in the runtime of the launcher.
    pub fn for_launcher(paths: &Paths) -> Self {
        let mut roots = install_roots();
        roots.push(paths.java_runtime_dir(JAVA_MAJOR));
        Self::new(roots)
    }

    pub(crate) fn new(roots: Vec<PathBuf>) -> Self {
        Self {
            roots,
            known: Mutex::new(None),
        }
    }

    pub(crate) fn detect(&self) -> Vec<JavaInstall> {
        let mut found: Vec<JavaInstall> = candidates(&self.roots)
            .iter()
            .filter_map(|java| probe(java, SCAN_TIMEOUT))
            .collect();
        found.sort_by(newest_java_first);
        found
    }

    /// The Java installations found. Only the first call searches the disk.
    pub fn list(&self) -> Vec<JavaInstall> {
        locked(&self.known)
            .get_or_insert_with(|| self.detect())
            .clone()
    }

    pub(crate) fn invalidate(&self) {
        *locked(&self.known) = None;
    }

    pub(crate) fn version_in_use(&self, configured: &str, required_major: u32) -> Option<String> {
        if let Some(java) = Some(configured)
            .filter(|path| !path.is_empty())
            .and_then(|path| probe(Path::new(path), CHOSEN_JAVA_TIMEOUT))
        {
            return Some(java.version);
        }
        let installs = self.list();
        installs
            .iter()
            .find(|java| java.major == required_major)
            .or_else(|| installs.first())
            .map(|java| java.version.clone())
    }
}
