use std::collections::BTreeMap;
use std::env::consts::{ARCH, OS};

use regex::Regex;
use serde::Deserialize;

use crate::system::kernel_release;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Action {
    Allow,
    Disallow,
}

#[derive(Debug, Clone, Deserialize)]
pub(super) struct Rule {
    action: Action,
    os: Option<OsRule>,
    #[serde(default)]
    features: BTreeMap<String, bool>,
}

#[derive(Debug, Clone, Deserialize)]
struct OsRule {
    name: Option<String>,
    version: Option<String>,
    arch: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct RuleContext {
    pub(super) os_name: &'static str,
    os_version: String,
    arch: &'static str,
}

impl RuleContext {
    pub(super) fn current() -> Self {
        Self {
            os_name: match OS {
                "windows" => "windows",
                "macos" => "osx",
                _ => "linux",
            },
            os_version: kernel_release(),
            arch: if ARCH == "aarch64" { "arm64" } else { ARCH },
        }
    }

    pub(super) fn allows(&self, rules: &[Rule]) -> bool {
        rules
            .iter()
            .rfind(|rule| self.matches(rule))
            .map_or(rules.is_empty(), |rule| rule.action == Action::Allow)
    }

    fn matches(&self, rule: &Rule) -> bool {
        rule.os.as_ref().is_none_or(|os| self.is(os))
            && rule.features.values().all(|expected| !expected)
    }

    fn is(&self, os: &OsRule) -> bool {
        os.name.as_ref().is_none_or(|name| name == self.os_name)
            && os.arch.as_ref().is_none_or(|arch| arch == self.arch)
            && os.version.as_ref().is_none_or(|version| {
                Regex::new(version).is_ok_and(|version| version.is_match(&self.os_version))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(rules: &str) -> bool {
        let context = RuleContext {
            os_name: "windows",
            os_version: "10.0.22631".to_owned(),
            arch: "x86_64",
        };
        context.allows(&serde_json::from_str::<Vec<Rule>>(rules).unwrap())
    }

    #[test]
    fn no_rule_allows_and_the_last_matching_rule_wins() {
        assert!(allowed("[]"));
        assert!(!allowed(r#"[{"action":"allow","os":{"name":"osx"}}]"#));
        assert!(allowed(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"osx"}}]"#
        ));
        assert!(!allowed(
            r#"[{"action":"allow"},{"action":"disallow","os":{"name":"windows"}}]"#
        ));
    }

    #[test]
    fn the_version_and_the_architecture_are_checked() {
        assert!(allowed(r#"[{"action":"allow","os":{"version":"^10\\."}}]"#));
        assert!(!allowed(r#"[{"action":"allow","os":{"version":"^6\\."}}]"#));
        assert!(!allowed(r#"[{"action":"allow","os":{"version":"("}}]"#));
        assert!(!allowed(r#"[{"action":"allow","os":{"arch":"x86"}}]"#));
    }

    #[test]
    fn a_feature_is_off_by_default() {
        assert!(!allowed(
            r#"[{"action":"allow","features":{"is_demo_user":true}}]"#
        ));
        assert!(allowed(
            r#"[{"action":"allow","features":{"is_demo_user":false}}]"#
        ));
    }
}
