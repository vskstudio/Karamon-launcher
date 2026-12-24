use reqwest::header::{ACCEPT, CONTENT_TYPE};
use serde::Deserialize;
use url::Url;
use url::form_urlencoded::Serializer;

use super::AuthError;
use crate::shared::digest::hex;
use crate::shared::http::{HttpClient, HttpResponse, RequestOptions};

const CLIENT_ID: &str = "00000000402b5328";
const REDIRECT_URI: &str = "https://login.live.com/oauth20_desktop.srf";
const SCOPE: &str = "XboxLive.signin offline_access";
const AUTH_URL: &str = "https://login.live.com/oauth20_authorize.srf";
const TOKEN_URL: &str = "https://login.live.com/oauth20_token.srf";
const EXPIRED_GRANT_ERRORS: &[&str] =
    &["invalid_grant", "interaction_required", "consent_required"];

#[derive(Debug, Default, Deserialize)]
struct TokenAnswer {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
}

#[derive(Debug, Default, Deserialize)]
struct TokenFailure {
    #[serde(default)]
    error: String,
}

pub(super) struct MicrosoftToken {
    pub(super) access: String,
    pub(super) refresh: String,
}

/// One Microsoft sign-in, bound to its answer by a random `state` value.
#[derive(Debug, Clone)]
pub struct LoginAttempt {
    state: String,
}

impl LoginAttempt {
    pub(super) fn new() -> Result<Self, AuthError> {
        let mut random = [0; 16];
        getrandom::fill(&mut random)?;
        Ok(Self {
            state: hex(&random),
        })
    }

    /// The page the player signs in on.
    pub fn url(&self) -> String {
        let query = form(&[
            ("client_id", CLIENT_ID),
            ("response_type", "code"),
            ("redirect_uri", REDIRECT_URI),
            ("response_mode", "query"),
            ("scope", SCOPE),
            ("state", &self.state),
            ("prompt", "select_account"),
        ]);
        format!("{AUTH_URL}?{query}")
    }

    /// Reads the authorization code from a visited address.
    ///
    /// Returns `None` while the window is still on a page of Microsoft.
    pub fn answer(&self, visited: &Url) -> Option<Result<String, AuthError>> {
        if !visited.as_str().starts_with(REDIRECT_URI) {
            return None;
        }
        let field = |name: &str| {
            visited
                .query_pairs()
                .find(|(key, value)| key == name && !value.is_empty())
                .map(|(_, value)| value.into_owned())
        };
        Some(if let Some(error) = field("error") {
            Err(AuthError::MicrosoftRefused(
                field("error_description").unwrap_or(error),
            ))
        } else if field("state").as_ref() == Some(&self.state) {
            field("code").ok_or(AuthError::MissingCode)
        } else {
            Err(AuthError::WrongState)
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct MicrosoftAuth<'http> {
    http: &'http HttpClient,
}

impl<'http> MicrosoftAuth<'http> {
    pub(super) fn new(http: &'http HttpClient) -> Self {
        Self { http }
    }

    pub(super) fn exchange(self, code: &str) -> Result<MicrosoftToken, AuthError> {
        let answer = self.ask(&[("code", code), ("grant_type", "authorization_code")])?;
        if !answer.is_success() {
            return Err(AuthError::CodeRefused(answer.status));
        }
        token(&answer)
    }

    pub(super) fn refresh(self, refresh_token: &str) -> Result<MicrosoftToken, AuthError> {
        let answer = self.ask(&[
            ("refresh_token", refresh_token),
            ("grant_type", "refresh_token"),
        ])?;
        if answer.is_success() {
            return token(&answer);
        }
        let failure: TokenFailure = answer.json().unwrap_or_default();
        if EXPIRED_GRANT_ERRORS.contains(&failure.error.as_str()) {
            return Err(AuthError::SessionExpired);
        }
        Err(AuthError::RefreshRefused(answer.status))
    }

    fn ask(self, fields: &[(&str, &str)]) -> Result<HttpResponse, AuthError> {
        let common = [
            ("client_id", CLIENT_ID),
            ("redirect_uri", REDIRECT_URI),
            ("scope", SCOPE),
        ];
        let options = RequestOptions::default()
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(ACCEPT, "application/json");
        let body = form(&[&common, fields].concat());
        Ok(self.http.post(TOKEN_URL, body.into_bytes(), &options)?)
    }
}

fn token(answer: &HttpResponse) -> Result<MicrosoftToken, AuthError> {
    let answer: TokenAnswer = answer.json().unwrap_or_default();
    if answer.access_token.is_empty() || answer.refresh_token.is_empty() {
        return Err(AuthError::InvalidMicrosoftAnswer);
    }
    Ok(MicrosoftToken {
        access: answer.access_token,
        refresh: answer.refresh_token,
    })
}

fn form(fields: &[(&str, &str)]) -> String {
    Serializer::new(String::new()).extend_pairs(fields).finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visited(query: &str) -> Url {
        Url::parse(&format!("{REDIRECT_URI}?{query}")).unwrap()
    }

    #[test]
    fn only_the_return_page_ends_the_login() {
        let attempt = LoginAttempt {
            state: "abc".to_owned(),
        };
        assert!(
            attempt
                .answer(&Url::parse(&attempt.url()).unwrap())
                .is_none()
        );
        assert_eq!(
            attempt
                .answer(&visited("code=M.1&state=abc"))
                .unwrap()
                .unwrap(),
            "M.1"
        );
    }

    #[test]
    fn a_forged_or_refused_return_is_an_error() {
        let attempt = LoginAttempt {
            state: "abc".to_owned(),
        };
        let failed = |query| attempt.answer(&visited(query)).unwrap().unwrap_err();
        assert!(matches!(
            failed("code=M.1&state=autre"),
            AuthError::WrongState
        ));
        assert!(matches!(failed("state=abc"), AuthError::MissingCode));
        assert!(matches!(
            failed("error=access_denied&error_description=Refus%C3%A9"),
            AuthError::MicrosoftRefused(reason) if reason == "Refusé"
        ));
    }

    #[test]
    fn each_attempt_has_its_own_state() {
        assert_ne!(
            LoginAttempt::new().unwrap().state,
            LoginAttempt::new().unwrap().state
        );
    }
}
