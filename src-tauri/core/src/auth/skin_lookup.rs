use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use super::offline_skin::saved_skin_data_url;
use super::{AccountKind, MinecraftProfile};
use crate::shared::game_instance::GameInstance;
use crate::shared::http::{HttpClient, HttpError, RequestOptions};
use crate::shared::locked::locked;
use crate::shared::pattern::Pattern;

const SESSION_PROFILE_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile/";
const ELY_TEXTURES_URL: &str = "https://skinsystem.ely.by/textures/";
const ELY_LOOKUP_TIMEOUT: Duration = Duration::from_secs(8);

static TEXTURE_URL: Pattern =
    Pattern::new(r"(?i)^https?://textures\.minecraft\.net/texture/[0-9a-f]+$");
static ELY_SKIN_URL: Pattern = Pattern::new(
    r"(?i)^https?://(?:ely\.by/storage/skins/[0-9a-z_-]+\.png|textures\.minecraft\.net/texture/[0-9a-f]+)$",
);
static PROFILE_ID: Pattern = Pattern::new("^[0-9a-f]{32}$");
static ELY_NAME: Pattern = Pattern::new("^[A-Za-z0-9_]{1,16}$");

/// Finds the skin to draw for an account, and remembers the ones already fetched.
#[derive(Debug)]
pub struct SkinLookup {
    http: Arc<HttpClient>,
    known: Mutex<HashMap<String, Option<String>>>,
}

impl SkinLookup {
    /// Builds a lookup that asks the skin services through `http`.
    pub fn new(http: Arc<HttpClient>) -> Self {
        Self {
            http,
            known: Mutex::new(HashMap::new()),
        }
    }

    /// The skin of an account, as a `data:` address the interface can draw.
    ///
    /// An offline account shows the skin saved in `instance` first. Returns `None`
    /// when no skin is known.
    pub fn skin_for(&self, profile: &MinecraftProfile, instance: &GameInstance) -> Option<String> {
        match profile.kind {
            AccountKind::Microsoft => self.mojang_skin(&profile.id),
            AccountKind::Offline => saved_skin_data_url(instance, &profile.name)
                .or_else(|| self.ely_skin(&profile.name)),
        }
    }

    fn mojang_skin(&self, profile_id: &str) -> Option<String> {
        let id = profile_id.replace('-', "").to_lowercase();
        if !PROFILE_ID.is_match(&id) {
            return None;
        }
        self.remembered(&id, || {
            let profile = self.http.get_json(&format!("{SESSION_PROFILE_URL}{id}"))?;
            Ok(skin_of_profile(&profile))
        })
    }

    fn ely_skin(&self, name: &str) -> Option<String> {
        if !ELY_NAME.is_match(name) {
            return None;
        }
        self.remembered(&format!("ely:{}", name.to_lowercase()), || {
            let options = RequestOptions::default().total(ELY_LOOKUP_TIMEOUT);
            let answer = self
                .http
                .get(&format!("{ELY_TEXTURES_URL}{name}"), &options)?;
            Ok(answer
                .json()
                .filter(|_| answer.status == 200)
                .and_then(|textures| skin_url(&textures, &ELY_SKIN_URL)))
        })
    }

    fn remembered(
        &self,
        key: &str,
        lookup: impl FnOnce() -> Result<Option<String>, HttpError>,
    ) -> Option<String> {
        if let Some(known) = locked(&self.known).get(key) {
            return known.clone();
        }
        let found = lookup().ok()?;
        locked(&self.known).insert(key.to_owned(), found.clone());
        found
    }
}

fn skin_of_profile(profile: &Value) -> Option<String> {
    let property = profile
        .get("properties")?
        .as_array()?
        .iter()
        .find(|property| property.get("name").and_then(Value::as_str) == Some("textures"))?;
    let decoded = STANDARD.decode(property.get("value")?.as_str()?).ok()?;
    let textures: Value = serde_json::from_slice(&decoded).ok()?;
    skin_url(textures.get("textures")?, &TEXTURE_URL)
}

fn skin_url(textures: &Value, accepted: &Pattern) -> Option<String> {
    let url = textures
        .get("SKIN")?
        .get("url")?
        .as_str()
        .filter(|url| accepted.is_match(url))?;
    let (_, address) = url.split_once("://")?;
    Some(format!("https://{address}"))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn only_a_mojang_texture_is_shown_and_always_over_https() {
        let profile = |url: &str| {
            let textures = json!({ "textures": { "SKIN": { "url": url } } }).to_string();
            json!({ "properties": [{ "name": "textures", "value": STANDARD.encode(textures) }] })
        };
        assert_eq!(
            skin_of_profile(&profile("http://textures.minecraft.net/texture/ab12")).as_deref(),
            Some("https://textures.minecraft.net/texture/ab12")
        );
        assert_eq!(
            skin_of_profile(&profile("https://exemple.invalid/texture/ab12")),
            None
        );
        assert_eq!(skin_of_profile(&json!({})), None);
    }
}
