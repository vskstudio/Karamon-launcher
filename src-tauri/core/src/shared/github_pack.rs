use serde::Deserialize;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;
use url::Url;

use super::http::{HttpClient, HttpError};
use super::pattern::Pattern;

static RELEASE_DOWNLOAD: Pattern = Pattern::new(
    r"(?i)^https://github\.com/([^/]+)/([^/]+)/releases/(?:latest/download|download/([^/]+))/([^/?#]*)$",
);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHubFreshness {
    NotGitHub,
    Found(String),
    Unknown(String),
}

#[derive(Debug, Deserialize)]
struct Release {
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(Debug, Deserialize)]
struct Asset {
    name: String,
    #[serde(default)]
    size: u64,
    #[serde(default)]
    digest: Option<String>,
}

pub fn pack_asset_url(base_url: &str, name: &str, folder: &str) -> String {
    let base = with_trailing_slash(base_url);
    if RELEASE_DOWNLOAD.is_match(&base) {
        return format!("{base}{}", encode_uri_component(&release_asset_name(name)));
    }
    let folder = if folder.is_empty() {
        String::new()
    } else {
        with_trailing_slash(folder)
    };
    format!("{base}{folder}{}", encode_uri_component(name))
}

pub fn asset_freshness(http: &HttpClient, file_url: &str) -> GitHubFreshness {
    freshness_from(file_url, |api| http.get_json(api))
}

fn freshness_from(
    file_url: &str,
    release_at: impl Fn(&str) -> Result<Release, HttpError>,
) -> GitHubFreshness {
    let Some((api, tag, file)) = release_of(file_url) else {
        return GitHubFreshness::NotGitHub;
    };
    let release = match release_at(&api) {
        Ok(release) => release,
        Err(cause) => return GitHubFreshness::Unknown(format!("API GitHub: {cause}")),
    };
    let Some(asset) = release.assets.iter().find(|asset| asset.name == file) else {
        return GitHubFreshness::Unknown(format!("{file} absent de la release {tag}"));
    };
    asset.freshness_key().map_or_else(
        || GitHubFreshness::Unknown(format!("{file} sans taille ni empreinte")),
        GitHubFreshness::Found,
    )
}

impl Asset {
    fn freshness_key(&self) -> Option<String> {
        let digest = self
            .digest
            .as_deref()
            .unwrap_or_default()
            .trim()
            .to_lowercase();
        let hash = digest.strip_prefix("sha256:").unwrap_or_default();
        if hash.len() == 64 && hash.chars().all(|digit| digit.is_ascii_hexdigit()) {
            return Some(digest);
        }
        (self.size > 0).then(|| format!("size:{}", self.size))
    }
}

fn release_of(file_url: &str) -> Option<(String, String, String)> {
    let without_query = file_url.split(['?', '#']).next()?;
    let found = RELEASE_DOWNLOAD.captures(without_query)?;
    let part = |index| found.get(index).map(|text| text.as_str());
    let (owner, repo, file) = (part(1)?, part(2)?, part(4).filter(|file| !file.is_empty())?);
    let api = format!("https://api.github.com/repos/{owner}/{repo}/releases");
    let file = decode(file)?;
    Some(match part(3) {
        None => (format!("{api}/latest"), "latest".to_owned(), file),
        Some(tag) => (format!("{api}/tags/{tag}"), decode(tag)?, file),
    })
}

fn decode(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((first, tail)) = rest.split_first() {
        if *first == b'%' {
            let pair = str::from_utf8(tail.get(..2)?).ok()?;
            decoded.push(u8::from_str_radix(pair, 16).ok()?);
            rest = tail.get(2..)?;
        } else {
            decoded.push(*first);
            rest = tail;
        }
    }
    String::from_utf8(decoded).ok()
}

fn release_asset_name(name: &str) -> String {
    let plain: String = name
        .nfkd()
        .filter(|letter| !is_combining_mark(*letter) && !matches!(letter, '(' | ')' | '[' | ']'))
        .collect();
    let dotted = plain.split_whitespace().collect::<Vec<_>>().join(".");
    let edge = |blank: bool| if blank { "." } else { "" };
    format!(
        "{}{dotted}{}",
        edge(plain.starts_with(char::is_whitespace)),
        edge(plain.ends_with(char::is_whitespace))
    )
}

fn with_trailing_slash(text: &str) -> String {
    if text.ends_with('/') {
        text.to_owned()
    } else {
        format!("{text}/")
    }
}

pub fn encode_uri_component(text: &str) -> String {
    text.bytes()
        .fold(String::with_capacity(text.len()), |mut encoded, byte| {
            if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
                encoded.push(char::from(byte));
            } else {
                encoded.extend(format!("%{byte:02X}").chars());
            }
            encoded
        })
}

pub fn is_https(url: &str) -> bool {
    Url::parse(url).is_ok_and(|parsed| parsed.scheme() == "https")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const RELEASE: &str =
        "https://github.com/vskstudio/Karamon-launcher/releases/download/pack-latest/";

    #[test]
    fn assets_are_named_the_way_github_renames_uploads() {
        for (name, asset) in [
            ("COBBLEVERSE RP [CF].zip", "COBBLEVERSE.RP.CF.zip"),
            (
                "Cobblemon 3D Poké Rods 1.0.zip",
                "Cobblemon.3D.Poke.Rods.1.0.zip",
            ),
            (
                "-1.21.2 Fresh Moves v3.1 (With Animated Eyes).zip",
                "-1.21.2.Fresh.Moves.v3.1.With.Animated.Eyes.zip",
            ),
            ("bushy-leaves-1-6-5.zip", "bushy-leaves-1-6-5.zip"),
        ] {
            assert_eq!(
                pack_asset_url(RELEASE, name, "resourcepacks/"),
                format!("{RELEASE}{asset}")
            );
        }
    }

    #[test]
    fn a_plain_host_keeps_folders() {
        assert_eq!(
            pack_asset_url(
                "https://cdn.karamon.fr/downloads",
                "Karamon UI é.zip",
                "resourcepacks"
            ),
            "https://cdn.karamon.fr/downloads/resourcepacks/Karamon%20UI%20%C3%A9.zip"
        );
    }

    fn freshness(asset: &serde_json::Value) -> GitHubFreshness {
        freshness_from(&format!("{RELEASE}mods.zip"), |api| {
            assert_eq!(
                api,
                "https://api.github.com/repos/vskstudio/Karamon-launcher/releases/tags/pack-latest"
            );
            Ok(serde_json::from_value(json!({"assets": [asset]})).unwrap())
        })
    }

    #[test]
    fn a_digest_then_a_size_make_the_freshness_key() {
        let digest = format!("sha256:{}", "AB".repeat(32));
        assert_eq!(
            freshness(&json!({"name": "mods.zip", "size": 3, "digest": digest})),
            GitHubFreshness::Found(digest.to_lowercase())
        );
        assert_eq!(
            freshness(&json!({"name": "mods.zip", "size": 100})),
            GitHubFreshness::Found("size:100".to_owned())
        );
        assert!(matches!(
            freshness(&json!({"name": "mods.zip", "digest": "nope"})),
            GitHubFreshness::Unknown(_)
        ));
        assert!(matches!(
            freshness(&json!({"name": "autre.zip"})),
            GitHubFreshness::Unknown(_)
        ));
    }

    #[test]
    fn a_failing_api_and_another_host_are_told_apart() {
        let failing = |_: &str| {
            Err(HttpError::Status {
                status: 403,
                url: String::new(),
                retry_after: None,
            })
        };
        assert!(matches!(
            freshness_from(&format!("{RELEASE}mods.zip"), failing),
            GitHubFreshness::Unknown(reason) if reason.contains("HTTP 403")
        ));
        assert_eq!(
            freshness_from("https://karamon.fr/downloads/mods.zip", failing),
            GitHubFreshness::NotGitHub
        );
    }
}
