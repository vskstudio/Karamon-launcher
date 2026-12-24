use std::time::Duration;

use md5::{Digest, Md5};
use reqwest::header::ACCEPT;
use serde::Serialize;
use thiserror::Error;

use super::AuthError;
use crate::shared::digest::hex;
use crate::shared::github_pack::encode_uri_component;
use crate::shared::http::{HttpClient, RequestOptions};

const NAME_LOOKUP_URL: &str = "https://api.minecraftservices.com/minecraft/profile/lookup/name/";
const NAME_LOOKUP_TIMEOUT: Duration = Duration::from_secs(4);
const NAME_MIN: usize = 3;
const NAME_MAX: usize = 16;

pub(super) const OFFLINE_ACCESS_TOKEN: &str = "0";

/// Whether an offline name can be used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NameStatus {
    /// No official account has this name.
    Free,
    /// An official account has this name.
    Taken,
    /// Mojang could not be asked, or the name breaks the rules.
    Unknown,
}

/// The naming rule an offline name breaks, worded for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum NameProblem {
    /// There is no name.
    #[error("Choisis un pseudo.")]
    Empty,
    /// The name is shorter than the minimum.
    #[error("Au moins {NAME_MIN} caractères.")]
    TooShort,
    /// The name is longer than the maximum.
    #[error("{NAME_MAX} caractères au plus.")]
    TooLong,
    /// The name contains a space.
    #[error("Pas d’espace : lettres, chiffres et _ seulement.")]
    Space,
    /// The name contains something else than ASCII letters, digits and `_`.
    #[error("Lettres sans accent, chiffres et _ seulement.")]
    Symbol,
}

pub(crate) fn offline_uuid(name: &str) -> String {
    let mut bytes: [u8; 16] = Md5::digest(format!("OfflinePlayer:{name}")).into();
    let [_, _, _, _, _, _, version, _, variant, ..] = &mut bytes;
    *version = (*version & 0x0f) | 0x30;
    *variant = (*variant & 0x3f) | 0x80;
    dashed(&hex(&bytes))
}

pub(crate) fn dashed(id: &str) -> String {
    let bare: String = id.chars().filter(|&symbol| symbol != '-').collect();
    let parts = [0..8, 8..12, 12..16, 16..20, 20..32].map(|range| bare.get(range));
    match parts {
        [Some(low), Some(mid), Some(high), Some(clock), Some(node)] if bare.len() == 32 => {
            format!("{low}-{mid}-{high}-{clock}-{node}")
        }
        _ => id.to_owned(),
    }
}

pub(super) fn name_problem(name: &str) -> Option<NameProblem> {
    let allowed = |symbol: char| symbol.is_ascii_alphanumeric() || symbol == '_';
    if name.is_empty() {
        Some(NameProblem::Empty)
    } else if name.chars().all(allowed) {
        match name.len() {
            0..NAME_MIN => Some(NameProblem::TooShort),
            NAME_MIN..=NAME_MAX => None,
            _ => Some(NameProblem::TooLong),
        }
    } else if name.contains(char::is_whitespace) {
        Some(NameProblem::Space)
    } else {
        Some(NameProblem::Symbol)
    }
}

pub(super) fn is_valid_name(name: &str) -> bool {
    name_problem(name).is_none()
}

pub(super) fn require_valid_name(name: &str) -> Result<(), AuthError> {
    name_problem(name).map_or(Ok(()), |problem| Err(problem.into()))
}

pub(super) fn name_status(name: &str, http: &HttpClient) -> NameStatus {
    if !is_valid_name(name) {
        return NameStatus::Unknown;
    }
    let options = RequestOptions::default()
        .header(ACCEPT, "application/json")
        .total(NAME_LOOKUP_TIMEOUT);
    match http.get(
        &format!("{NAME_LOOKUP_URL}{}", encode_uri_component(name)),
        &options,
    ) {
        Ok(answer) => match answer.status {
            200 => NameStatus::Taken,
            204 | 404 => NameStatus::Free,
            _ => NameStatus::Unknown,
        },
        Err(_) => NameStatus::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERFACE_RULES: &str = include_str!("../../../../src/shared/OfflineName.ts");

    #[test]
    fn the_id_is_the_one_the_server_computes() {
        assert_eq!(
            offline_uuid("Notch"),
            "b50ad385-829d-3141-a216-7e7d7539ba7f"
        );
    }

    #[test]
    fn a_bare_id_gets_its_dashes() {
        assert_eq!(
            dashed("069a79f444e94726a5befca90e38aaf5"),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        assert_eq!(dashed("court"), "court");
    }

    #[test]
    fn a_name_is_refused_for_the_same_reasons_as_in_the_interface() {
        for (name, problem) in [
            ("", NameProblem::Empty),
            ("a b", NameProblem::Space),
            ("Zoé", NameProblem::Symbol),
            ("ab", NameProblem::TooShort),
            ("abcdefghijklmnopq", NameProblem::TooLong),
        ] {
            assert_eq!(name_problem(name), Some(problem), "{name}");
        }
        assert!(is_valid_name("Joueur_16"));
        assert!(INTERFACE_RULES.contains("/^[A-Za-z0-9_]{3,16}$/"));
        assert!(INTERFACE_RULES.contains(&AuthError::NameTaken.to_string()));
    }
}
