use serde::Deserialize;
use serde_json::{Value, json};
use thiserror::Error;

use super::AuthError;
use crate::shared::http::{HttpClient, HttpResponse, RequestOptions};

const XBL_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";

#[derive(Debug, Deserialize)]
struct XboxAnswer {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    claims: DisplayClaims,
}

#[derive(Debug, Deserialize)]
struct DisplayClaims {
    xui: Vec<XboxUser>,
}

#[derive(Debug, Deserialize)]
struct XboxUser {
    uhs: String,
}

pub(super) struct XboxToken {
    pub(super) token: String,
    pub(super) user_hash: String,
}

pub(super) fn authenticate(
    http: &HttpClient,
    microsoft_token: &str,
) -> Result<XboxToken, AuthError> {
    let live = http.post_json(
        XBL_URL,
        &json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_token}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }),
        &RequestOptions::default(),
    )?;
    if !live.is_success() {
        return Err(AuthError::XboxRefused(live.status));
    }
    let xsts = http.post_json(
        XSTS_URL,
        &json!({
            "Properties": { "SandboxId": "RETAIL", "UserTokens": [token(&live)?.token] },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT",
        }),
        &RequestOptions::default(),
    )?;
    if xsts.status == 401 {
        let body: Value = xsts.json().unwrap_or_default();
        let code = body.get("XErr").and_then(Value::as_u64);
        return Err(XstsRefusal::from_code(code).into());
    }
    if !xsts.is_success() {
        return Err(AuthError::XstsFailed(xsts.status));
    }
    token(&xsts)
}

fn token(answer: &HttpResponse) -> Result<XboxToken, AuthError> {
    let answer: XboxAnswer = answer.json().ok_or(AuthError::InvalidXboxAnswer)?;
    let user_hash = answer
        .claims
        .xui
        .into_iter()
        .next()
        .map_or_default(|user| user.uhs);
    if answer.token.is_empty() || user_hash.is_empty() {
        return Err(AuthError::InvalidXboxAnswer);
    }
    Ok(XboxToken {
        token: answer.token,
        user_hash,
    })
}

/// Why XSTS refuses an account, worded for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum XstsRefusal {
    /// The Microsoft account never created an Xbox profile.
    #[error(
        "Ce compte Microsoft n'a pas de profil Xbox. Connectez-vous une fois sur xbox.com pour en créer un."
    )]
    NoXboxProfile,
    /// Xbox Live is not offered in the country of the account.
    #[error("Xbox Live n'est pas disponible dans votre pays/région.")]
    Country,
    /// The adult of the account must prove their age first.
    #[error("Vérification d'âge requise sur le compte adulte associé.")]
    AgeCheck,
    /// The account belongs to a child outside any family group.
    #[error("Compte mineur : il doit être ajouté à une famille par un adulte.")]
    Child,
    /// XSTS gave an `XErr` code this launcher does not know.
    #[error("XSTS a refusé l'authentification (XErr={0})")]
    Other(u64),
    /// XSTS refused without an `XErr` code.
    #[error("XSTS a refusé l'authentification (XErr=inconnu)")]
    Unexplained,
}

impl XstsRefusal {
    fn from_code(code: Option<u64>) -> Self {
        match code {
            Some(2_148_916_233) => Self::NoXboxProfile,
            Some(2_148_916_235) => Self::Country,
            Some(2_148_916_236 | 2_148_916_237) => Self::AgeCheck,
            Some(2_148_916_238) => Self::Child,
            Some(other) => Self::Other(other),
            None => Self::Unexplained,
        }
    }
}
