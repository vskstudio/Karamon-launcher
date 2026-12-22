use reqwest::header::{ACCEPT, AUTHORIZATION};
use serde::Deserialize;
use serde_json::json;

use super::xbox_auth::XboxToken;
use super::{AccountKind, AuthError, MinecraftProfile};
use crate::shared::files::now_ms;
use crate::shared::http::{HttpClient, RequestOptions};

const LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
const DEFAULT_LIFETIME_S: u64 = 86400;
const SHOWN_DETAIL_LENGTH: usize = 300;

#[derive(Debug, Default, Deserialize)]
struct LoginAnswer {
    #[serde(default)]
    access_token: String,
    expires_in: Option<u64>,
}

#[derive(Debug, Default, Deserialize)]
struct ProfileAnswer {
    #[serde(default)]
    id: String,
    #[serde(default)]
    name: String,
}

pub(super) struct MinecraftToken {
    pub(super) access: String,
    pub(super) expires_at_ms: u64,
}

pub(super) fn login(http: &HttpClient, xbox: &XboxToken) -> Result<MinecraftToken, AuthError> {
    let identity = format!("XBL3.0 x={};{}", xbox.user_hash, xbox.token);
    let answer = http.post_json(
        LOGIN_URL,
        &json!({ "identityToken": identity }),
        &RequestOptions::default(),
    )?;
    if !answer.is_success() {
        let body: String = String::from_utf8_lossy(&answer.body)
            .chars()
            .take(SHOWN_DETAIL_LENGTH)
            .collect();
        return Err(AuthError::MinecraftRefused {
            status: answer.status,
            detail: if body.is_empty() {
                body
            } else {
                format!(": {body}")
            },
        });
    }
    let token: LoginAnswer = answer.json().unwrap_or_default();
    if token.access_token.is_empty() {
        return Err(AuthError::InvalidMinecraftAnswer);
    }
    let lifetime_s = token.expires_in.unwrap_or(DEFAULT_LIFETIME_S);
    Ok(MinecraftToken {
        access: token.access_token,
        expires_at_ms: now_ms().saturating_add(lifetime_s.saturating_mul(1000)),
    })
}

pub(super) fn fetch_profile(
    http: &HttpClient,
    access_token: &str,
) -> Result<MinecraftProfile, AuthError> {
    let options = RequestOptions::default()
        .header(AUTHORIZATION, format!("Bearer {access_token}"))
        .header(ACCEPT, "application/json");
    let answer = http.get(PROFILE_URL, &options)?;
    if answer.status == 404 {
        return Err(AuthError::GameNotOwned);
    }
    if !answer.is_success() {
        return Err(AuthError::ProfileMissing(answer.status));
    }
    let profile: ProfileAnswer = answer.json().unwrap_or_default();
    if profile.id.is_empty() || profile.name.is_empty() {
        return Err(AuthError::InvalidProfile);
    }
    Ok(MinecraftProfile {
        id: profile.id,
        name: profile.name,
        kind: AccountKind::Microsoft,
    })
}
