use std::path::PathBuf;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use thiserror::Error;

use super::AuthError;
use super::offline_account::is_valid_name;
use crate::shared::files;
use crate::shared::game_instance::GameInstance;
use crate::shared::identity::SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const HEADER_CHUNK: &[u8] = b"IHDR";

/// The arm width a skin is drawn for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkinModel {
    /// Arms four pixels wide.
    Classic,
    /// Arms three pixels wide.
    Slim,
}

/// Why a skin was refused, worded for the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SkinProblem {
    /// The account name cannot name a file.
    #[error("Pseudo invalide.")]
    Owner,
    /// The image is heavier than the Karamon mod accepts.
    #[error("Image trop lourde : 32 Ko au plus.")]
    TooHeavy,
    /// The image is neither 64 by 64 nor 64 by 32 pixels.
    #[error("Un skin fait 64 × 64 ou 64 × 32 pixels.")]
    Dimensions,
    /// The file is not a PNG image.
    #[error("Ce fichier n'est pas une image PNG.")]
    NotPng,
}

struct SkinFiles {
    choice: PathBuf,
    image: PathBuf,
}

/// Saves a PNG as the skin of an offline account.
///
/// # Errors
///
/// Returns [`AuthError::Skin`] when the image or the name is refused, and
/// [`AuthError::File`] when the skin cannot be written.
pub fn save_skin(
    instance: &GameInstance,
    name: &str,
    png: &[u8],
    model: SkinModel,
) -> Result<(), AuthError> {
    check(png)?;
    let skin = files_read_by_the_karamon_mod(instance, name)?;
    files::create_dirs(&instance.skins_dir())?;
    files::write_atomic(&skin.image, png)?;
    let choice = json!({ "mode": "custom", "model": model });
    Ok(files::write_atomic(
        &skin.choice,
        &serde_json::to_vec(&choice)?,
    )?)
}

/// Gives an offline account its default skin back.
///
/// # Errors
///
/// Returns [`AuthError::Skin`] when the name is refused, and
/// [`AuthError::File`] when the saved skin cannot be replaced.
pub fn reset_skin(instance: &GameInstance, name: &str) -> Result<(), AuthError> {
    let skin = files_read_by_the_karamon_mod(instance, name)?;
    files::create_dirs(&instance.skins_dir())?;
    files::remove_file(&skin.image)?;
    let choice = json!({ "mode": "default" });
    Ok(files::write_atomic(
        &skin.choice,
        &serde_json::to_vec(&choice)?,
    )?)
}

pub(crate) fn saved_skin_data_url(instance: &GameInstance, name: &str) -> Option<String> {
    let skin = files_read_by_the_karamon_mod(instance, name).ok()?;
    let choice: Value = serde_json::from_slice(&files::read(&skin.choice).ok()?).ok()?;
    if choice.get("mode")?.as_str()? != "custom" {
        return None;
    }
    let png = files::read(&skin.image).ok()?;
    check(&png).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(png)))
}

fn files_read_by_the_karamon_mod(
    instance: &GameInstance,
    name: &str,
) -> Result<SkinFiles, AuthError> {
    if !is_valid_name(name) {
        return Err(SkinProblem::Owner.into());
    }
    let base = instance.skins_dir().join(name.to_lowercase());
    Ok(SkinFiles {
        choice: base.with_extension("json"),
        image: base.with_extension("png"),
    })
}

fn check(png: &[u8]) -> Result<(), SkinProblem> {
    if png.len() > SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD {
        return Err(SkinProblem::TooHeavy);
    }
    match png_size(png) {
        Some((64, 64 | 32)) => Ok(()),
        Some(_) => Err(SkinProblem::Dimensions),
        None => Err(SkinProblem::NotPng),
    }
}

fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    let (_, chunk) = png.strip_prefix(PNG_SIGNATURE)?.split_first_chunk::<4>()?;
    let (width, rest) = chunk.strip_prefix(HEADER_CHUNK)?.split_first_chunk()?;
    let (height, _) = rest.split_first_chunk()?;
    Some((u32::from_be_bytes(*width), u32::from_be_bytes(*height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        [
            PNG_SIGNATURE,
            &[0, 0, 0, 13],
            HEADER_CHUNK,
            &width.to_be_bytes(),
            &height.to_be_bytes(),
        ]
        .concat()
    }

    #[test]
    fn a_skin_is_saved_shown_then_forgotten() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        save_skin(&instance, "Joueur", &png(64, 64), SkinModel::Slim).unwrap();
        let choice = files::read_text(&instance.skins_dir().join("joueur.json")).unwrap();
        assert_eq!(choice, r#"{"mode":"custom","model":"slim"}"#);
        assert!(
            saved_skin_data_url(&instance, "Joueur")
                .unwrap()
                .starts_with("data:image/png;base64,")
        );

        reset_skin(&instance, "Joueur").unwrap();
        assert_eq!(saved_skin_data_url(&instance, "Joueur"), None);
    }

    #[test]
    fn an_image_the_mod_would_refuse_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(dir.path());
        let too_heavy = vec![0; SKIN_MAX_BYTES_ACCEPTED_BY_KARAMON_MOD + 1];
        for (owner, image, expected) in [
            ("Joueur", png(128, 128), SkinProblem::Dimensions),
            ("Joueur", b"GIF89a".to_vec(), SkinProblem::NotPng),
            ("Joueur", too_heavy, SkinProblem::TooHeavy),
            ("../joueur", png(64, 32), SkinProblem::Owner),
        ] {
            let saved = save_skin(&instance, owner, &image, SkinModel::Classic);
            assert!(
                matches!(saved, Err(AuthError::Skin(problem)) if problem == expected),
                "{saved:?}"
            );
        }
        assert!(!instance.skins_dir().exists());
    }
}
