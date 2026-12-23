use std::env::consts::{ARCH, OS};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::shared::digest::is_sha256;

const FOLDER_LENGTH: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Build {
    url: String,
    sha256: String,
}

/// What the published pack says about Horizon for this system.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HorizonRelease {
    pub(crate) enabled: bool,
    build: Option<Build>,
}

/// The Horizon build this player can use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HorizonOffer {
    /// Horizon is not shown.
    Hidden,
    /// Horizon is shown, but no build exists for this system.
    NoBuild,
    /// A published build to download.
    Release {
        /// Where the archive is.
        url: String,
        /// The SHA-256 digest the archive must have.
        sha256: String,
    },
    /// A build made on this machine, in this folder.
    Local(PathBuf),
}

/// What the interface shows about Horizon.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HorizonState {
    pub(crate) available: bool,
    pub(crate) installed: bool,
}

impl HorizonRelease {
    pub(crate) fn from_manifest(manifest: &Value) -> Option<Self> {
        Self::for_platform(manifest, &format!("{OS}-{ARCH}"))
    }

    fn for_platform(manifest: &Value, platform: &str) -> Option<Self> {
        let horizon = manifest.get("horizon")?;
        let build = horizon
            .get("builds")
            .and_then(|builds| Build::deserialize(builds.get(platform)?).ok())
            .filter(|build| build.url.starts_with("https://") && is_sha256(&build.sha256));
        Some(Self {
            enabled: horizon.get("enabled")?.as_bool()?,
            build,
        })
    }
}

impl HorizonOffer {
    pub(crate) fn of(release: Option<HorizonRelease>, dev: bool, local: Option<PathBuf>) -> Self {
        if let Some(dir) = local.filter(|_| dev) {
            return Self::Local(dir);
        }
        let build = release
            .filter(|release| release.enabled || dev)
            .and_then(|release| release.build);
        match build {
            Some(Build { url, sha256 }) => Self::Release { url, sha256 },
            None if dev => Self::NoBuild,
            None => Self::Hidden,
        }
    }

    pub(crate) fn is_visible(&self) -> bool {
        *self != Self::Hidden
    }
}

pub(super) fn folder_of(sha256: &str) -> String {
    sha256
        .chars()
        .take(FOLDER_LENGTH)
        .collect::<String>()
        .to_lowercase()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn manifest(enabled: &Value) -> Value {
        json!({"version": "1.0", "horizon": {"enabled": enabled, "builds": {
            "linux-x86_64": {"url": "https://a/horizon.tar.gz", "sha256": "ab".repeat(32)},
            "macos-aarch64": {"url": "http://a/horizon.zip", "sha256": "ab".repeat(32)},
            "macos-x86_64": {"url": "https://a/horizon.zip", "sha256": "ab"},
        }}})
    }

    fn offer(manifest: &Value, platform: &str, dev: bool) -> HorizonOffer {
        HorizonOffer::of(HorizonRelease::for_platform(manifest, platform), dev, None)
    }

    fn published() -> HorizonOffer {
        HorizonOffer::Release {
            url: "https://a/horizon.tar.gz".to_owned(),
            sha256: "ab".repeat(32),
        }
    }

    #[test]
    fn players_only_see_horizon_when_the_manifest_opens_it() {
        let open = manifest(&json!(true));
        assert_eq!(offer(&open, "linux-x86_64", false), published());
        assert!(offer(&open, "linux-x86_64", false).is_visible());
        for closed in [
            manifest(&json!(false)),
            manifest(&json!("true")),
            manifest(&json!(1)),
            json!({"version": "1.0"}),
            json!({"horizon": true}),
            json!({"horizon": {"builds": {}}}),
            json!({"horizon": {"enabled": true}}),
        ] {
            assert_eq!(offer(&closed, "linux-x86_64", false), HorizonOffer::Hidden);
        }
    }

    #[test]
    fn a_system_without_a_safe_build_stays_hidden() {
        let open = manifest(&json!(true));
        for platform in ["windows-x86_64", "macos-aarch64", "macos-x86_64"] {
            assert_eq!(offer(&open, platform, false), HorizonOffer::Hidden);
        }
    }

    #[test]
    fn the_development_setting_shows_it_before_the_opening() {
        let closed = manifest(&json!(false));
        assert_eq!(offer(&closed, "linux-x86_64", true), published());
        assert_eq!(
            offer(&json!({}), "linux-x86_64", true),
            HorizonOffer::NoBuild
        );
        let local = Some(PathBuf::from("/horizon"));
        assert_eq!(
            HorizonOffer::of(None, true, local.clone()),
            HorizonOffer::Local(PathBuf::from("/horizon"))
        );
        assert_eq!(HorizonOffer::of(None, false, local), HorizonOffer::Hidden);
    }
}
