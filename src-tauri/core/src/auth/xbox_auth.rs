use serde::Deserialize;
use serde_json::{Value, json};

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
        return Err(AuthError::XstsRefused(xsts_refusal(
            body.get("XErr").and_then(Value::as_u64),
        )));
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

fn xsts_refusal(code: Option<u64>) -> String {
    match code {
        Some(2_148_916_233) => {
            "Ce compte Microsoft n'a pas de profil Xbox. Connectez-vous une fois sur xbox.com pour en créer un.".to_owned()
        }
        Some(2_148_916_235) => "Xbox Live n'est pas disponible dans votre pays/région.".to_owned(),
        Some(2_148_916_236 | 2_148_916_237) => "Vérification d'âge requise sur le compte adulte associé.".to_owned(),
        Some(2_148_916_238) => "Compte mineur : il doit être ajouté à une famille par un adulte.".to_owned(),
        Some(other) => format!("XSTS a refusé l'authentification (XErr={other})"),
        None => "XSTS a refusé l'authentification (XErr=inconnu)".to_owned(),
    }
}
