use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::shared::graphics_preset::LoweredPreset;

#[derive(Debug, Clone, Copy)]
enum Lower {
    AtMost {
        target: &'static str,
        fallback: f64,
    },
    AtLeast {
        target: &'static str,
        fallback: f64,
    },
    Cheapest {
        order: &'static [&'static str],
        target: &'static str,
        fallback: &'static str,
    },
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Rule {
    key: &'static str,
    lower: Lower,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct FileBackup {
    pub(crate) before: BTreeMap<String, Option<String>>,
    pub(crate) applied: BTreeMap<String, String>,
}

#[derive(Debug)]
pub(crate) enum SettingsDoc {
    KeyValue(KeyValueDoc),
    Json(Map<String, Value>),
}

#[derive(Debug)]
pub(crate) struct KeyValueDoc {
    separator: char,
    newline: &'static str,
    lines: Vec<String>,
}

const OFF: &[&str] = &["false", "true"];
const ON: &[&str] = &["true", "false"];
const QUALITY: &[&str] = &["\"FAST\"", "\"DEFAULT\"", "\"FANCY\""];
const CLOUDS: &[&str] = &["\"false\"", "\"fast\"", "\"true\""];

const OPTIONS_RULES: &[Rule] = &[
    at_most("renderDistance", "6", 12.0),
    at_most("simulationDistance", "5", 12.0),
    at_most("graphicsMode", "0", 1.0),
    off("ao"),
    at_least("particles", "2", 0.0),
    cheapest("renderClouds", CLOUDS, "\"false\"", "\"true\""),
    off("entityShadows"),
    at_most("biomeBlendRadius", "0", 2.0),
    at_most("mipmapLevels", "0", 4.0),
    at_most("entityDistanceScaling", "0.75", 1.0),
    at_most("menuBackgroundBlurriness", "0", 5.0),
];

const BALANCED_OPTIONS_RULES: &[Rule] = &[
    at_most("renderDistance", "8", 12.0),
    at_most("simulationDistance", "5", 12.0),
    at_least("particles", "1", 0.0),
    cheapest("renderClouds", CLOUDS, "\"fast\"", "\"true\""),
];

const IRIS_RULES: &[Rule] = &[off("enableShaders")];

const CULLING_RULES: &[Rule] = &[
    on("performance.use_entity_culling"),
    on("performance.use_fog_occlusion"),
    on("performance.use_block_face_culling"),
    on("performance.animate_only_visible_textures"),
];

const SODIUM_RULES: &[Rule] = &[
    cheapest("quality.leaves_quality", QUALITY, "\"FAST\"", "\"DEFAULT\""),
    cheapest(
        "quality.weather_quality",
        QUALITY,
        "\"FAST\"",
        "\"DEFAULT\"",
    ),
    off("quality.enable_vignette"),
    on("performance.use_entity_culling"),
    on("performance.use_fog_occlusion"),
    on("performance.use_block_face_culling"),
    on("performance.animate_only_visible_textures"),
];

const fn at_most(key: &'static str, target: &'static str, fallback: f64) -> Rule {
    Rule {
        key,
        lower: Lower::AtMost { target, fallback },
    }
}

const fn at_least(key: &'static str, target: &'static str, fallback: f64) -> Rule {
    Rule {
        key,
        lower: Lower::AtLeast { target, fallback },
    }
}

const fn cheapest(
    key: &'static str,
    order: &'static [&'static str],
    target: &'static str,
    fallback: &'static str,
) -> Rule {
    Rule {
        key,
        lower: Lower::Cheapest {
            order,
            target,
            fallback,
        },
    }
}

const fn off(key: &'static str) -> Rule {
    cheapest(key, OFF, "false", "true")
}

const fn on(key: &'static str) -> Rule {
    cheapest(key, ON, "true", "true")
}

pub(crate) fn options_rules(preset: LoweredPreset) -> &'static [Rule] {
    match preset {
        LoweredPreset::Light => OPTIONS_RULES,
        LoweredPreset::Balanced => BALANCED_OPTIONS_RULES,
    }
}

pub(crate) fn iris_rules(_: LoweredPreset) -> &'static [Rule] {
    IRIS_RULES
}

pub(crate) fn sodium_rules(preset: LoweredPreset) -> &'static [Rule] {
    match preset {
        LoweredPreset::Light => SODIUM_RULES,
        LoweredPreset::Balanced => CULLING_RULES,
    }
}

impl Lower {
    fn next(self, current: Option<&str>) -> Option<&'static str> {
        let (target, enough) = match self {
            Self::AtMost { target, fallback } => {
                (target, number_or(current, fallback) <= number(target))
            }
            Self::AtLeast { target, fallback } => {
                (target, number_or(current, fallback) >= number(target))
            }
            Self::Cheapest {
                order,
                target,
                fallback,
            } => {
                let rank = |value: &str| order.iter().position(|known| *known == value);
                let at = rank(current.map_or(fallback, str::trim));
                (target, at.is_some() && at <= rank(target))
            }
        };
        (!enough).then_some(target)
    }
}

fn number(text: &str) -> f64 {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return 0.0;
    }
    trimmed
        .parse()
        .ok()
        .filter(|value: &f64| value.is_finite())
        .unwrap_or(f64::NAN)
}

fn number_or(current: Option<&str>, fallback: f64) -> f64 {
    current.map_or(fallback, number)
}

pub(crate) fn apply_rules(
    doc: &mut SettingsDoc,
    rules: &[Rule],
    backup: &mut FileBackup,
) -> Vec<String> {
    let mut written = Vec::new();
    for rule in rules {
        let current = doc.get(rule.key);
        let Some(next) = rule.lower.next(current.as_deref()) else {
            continue;
        };
        if current.as_deref() == Some(next) {
            continue;
        }
        backup.before.entry(rule.key.to_owned()).or_insert(current);
        backup.applied.insert(rule.key.to_owned(), next.to_owned());
        doc.set(rule.key, next);
        written.push(rule.key.to_owned());
    }
    written
}

pub(crate) fn restore_rules(doc: &mut SettingsDoc, backup: &FileBackup) -> Vec<String> {
    let mut restored = Vec::new();
    for (key, before) in &backup.before {
        let applied = backup.applied.get(key);
        if applied.is_none() || doc.get(key).as_ref() != applied {
            continue;
        }
        match before {
            Some(value) => doc.set(key, value),
            None => doc.delete(key),
        }
        restored.push(key.clone());
    }
    restored
}

impl SettingsDoc {
    pub(crate) fn key_value(text: &str, separator: char) -> Self {
        let mut lines: Vec<String> = text
            .split('\n')
            .map(|line| line.strip_suffix('\r').unwrap_or(line).to_owned())
            .collect();
        lines.pop_if(|last| last.is_empty());
        Self::KeyValue(KeyValueDoc {
            separator,
            newline: if text.contains("\r\n") { "\r\n" } else { "\n" },
            lines,
        })
    }

    pub(crate) fn json(text: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(text).map(Self::Json)
    }

    pub(crate) fn get(&self, key: &str) -> Option<String> {
        match self {
            Self::KeyValue(doc) => {
                let line = doc.lines.iter().find(|line| doc.holds(line, key))?;
                Some(line.split_once(doc.separator)?.1.to_owned())
            }
            Self::Json(root) => {
                let (parents, leaf) = json_path(key);
                let mut node = root;
                for part in parents {
                    node = node.get(part)?.as_object()?;
                }
                Some(node.get(leaf)?.to_string())
            }
        }
    }

    pub(crate) fn set(&mut self, key: &str, value: &str) {
        match self {
            Self::KeyValue(doc) => {
                let written = format!("{key}{}{value}", doc.separator);
                match doc.lines.iter().position(|line| doc.holds(line, key)) {
                    Some(at) => doc.lines.splice(at..=at, [written]).for_each(drop),
                    None => doc.lines.push(written),
                }
            }
            Self::Json(root) => {
                let (parents, leaf) = json_path(key);
                let parsed = serde_json::from_str(value).unwrap_or_else(|_| Value::from(value));
                if let Some(node) = created_parent(root, &parents) {
                    node.insert(leaf.to_owned(), parsed);
                }
            }
        }
    }

    pub(crate) fn delete(&mut self, key: &str) {
        match self {
            Self::KeyValue(doc) => {
                if let Some(at) = doc.lines.iter().position(|line| doc.holds(line, key)) {
                    doc.lines.remove(at);
                }
            }
            Self::Json(root) => {
                let (parents, leaf) = json_path(key);
                if let Some(node) = existing_parent(root, &parents) {
                    node.shift_remove(leaf);
                }
            }
        }
    }

    pub(crate) fn serialize(&self) -> Result<String, serde_json::Error> {
        match self {
            Self::KeyValue(doc) if doc.lines.is_empty() => Ok(String::new()),
            Self::KeyValue(doc) => Ok(format!("{}{}", doc.lines.join(doc.newline), doc.newline)),
            Self::Json(root) => serde_json::to_string_pretty(root),
        }
    }
}

impl KeyValueDoc {
    fn holds(&self, line: &str, key: &str) -> bool {
        !line.starts_with('#')
            && line
                .split_once(self.separator)
                .is_some_and(|(name, _)| !name.is_empty() && name.trim() == key)
    }
}

fn json_path(key: &str) -> (Vec<&str>, &str) {
    match key.rsplit_once('.') {
        Some((parents, leaf)) => (parents.split('.').collect(), leaf),
        None => (Vec::new(), key),
    }
}

fn existing_parent<'doc>(
    root: &'doc mut Map<String, Value>,
    parents: &[&str],
) -> Option<&'doc mut Map<String, Value>> {
    parents
        .iter()
        .try_fold(root, |node, part| node.get_mut(*part)?.as_object_mut())
}

fn created_parent<'doc>(
    root: &'doc mut Map<String, Value>,
    parents: &[&str],
) -> Option<&'doc mut Map<String, Value>> {
    parents.iter().try_fold(root, |node, part| {
        let child = node.entry(*part).or_insert(Value::Null);
        if !child.is_object() {
            *child = Value::Object(Map::new());
        }
        child.as_object_mut()
    })
}

#[cfg(test)]
mod tests {
    use serde_json::error::Category;

    use super::*;

    #[test]
    fn a_setting_already_lower_is_left_alone() {
        let mut doc = SettingsDoc::key_value(
            "renderDistance:4\nparticles:1\nao:true\nmipmapLevels:x\n",
            ':',
        );
        let mut backup = FileBackup::default();
        let written = apply_rules(&mut doc, OPTIONS_RULES, &mut backup);
        assert!(!written.contains(&"renderDistance".to_owned()));
        assert_eq!(doc.get("particles").as_deref(), Some("2"));
        assert_eq!(doc.get("mipmapLevels").as_deref(), Some("0"));
        assert_eq!(backup.before["particles"].as_deref(), Some("1"));
        assert_eq!(backup.before["biomeBlendRadius"], None);
    }

    #[test]
    fn restoring_gives_the_exact_file_back_except_what_the_player_changed() {
        let text = "ao:true\r\nparticles:0\r\nentityShadows:true\r\n";
        let mut doc = SettingsDoc::key_value(text, ':');
        let mut backup = FileBackup::default();
        apply_rules(&mut doc, OPTIONS_RULES, &mut backup);
        doc.set("particles", "1");
        restore_rules(&mut doc, &backup);
        assert_eq!(
            doc.serialize().unwrap(),
            "ao:true\r\nparticles:1\r\nentityShadows:true\r\n"
        );
    }

    #[test]
    fn json_settings_keep_their_unknown_keys_and_order() {
        let mut doc =
            SettingsDoc::json("{\"z\":1,\"quality\":{\"leaves_quality\":\"FANCY\",\"x\":[1]}}")
                .unwrap();
        let mut backup = FileBackup::default();
        apply_rules(&mut doc, SODIUM_RULES, &mut backup);
        assert_eq!(
            doc.get("quality.leaves_quality").as_deref(),
            Some("\"FAST\"")
        );
        assert_eq!(doc.get("performance.use_entity_culling"), None);
        restore_rules(&mut doc, &backup);
        assert_eq!(
            doc.serialize().unwrap(),
            "{\n  \"z\": 1,\n  \"quality\": {\n    \"leaves_quality\": \"FANCY\",\n    \"x\": [\n      1\n    ]\n  }\n}"
        );
        assert_eq!(
            SettingsDoc::json("[]").unwrap_err().classify(),
            Category::Data
        );
    }
}
