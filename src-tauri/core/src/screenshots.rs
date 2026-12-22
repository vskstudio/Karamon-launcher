use std::fs;
use std::path::{Path, PathBuf};

use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Serialize;
use thiserror::Error;

use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::player_file_name::{InvalidFileName, player_file_in};

pub const SCHEME: &str = "karamon-shot";

const IMAGES: [(&str, &str); 4] = [
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
];

#[derive(Debug, Error)]
pub enum ScreenshotError {
    #[error(transparent)]
    Name(#[from] InvalidFileName),
    #[error(transparent)]
    File(#[from] FileError),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Screenshot {
    pub name: String,
    pub url: String,
    pub size: u64,
    pub mtime: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScreenshotsList {
    pub dir: PathBuf,
    pub screenshots: Vec<Screenshot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedImage {
    pub media_type: &'static str,
    pub bytes: Vec<u8>,
}

pub fn list(instance: &GameInstance) -> ScreenshotsList {
    let dir = instance.screenshots_dir();
    let screenshots = files::newest_first(&dir, |name| media_type(name).is_some())
        .into_iter()
        .map(|file| Screenshot {
            url: address_of(&file.name),
            name: file.name,
            size: file.size,
            mtime: file.mtime,
        })
        .collect();
    ScreenshotsList { dir, screenshots }
}

pub fn delete(instance: &GameInstance, name: &str) -> Result<ScreenshotsList, ScreenshotError> {
    files::remove_file(&player_file_in(&instance.screenshots_dir(), name)?)?;
    Ok(list(instance))
}

pub fn serve(instance: &GameInstance, url_path: &str) -> Option<ServedImage> {
    let encoded = url_path.strip_prefix('/')?;
    let name = percent_decode_str(encoded).decode_utf8().ok()?;
    let media_type = media_type(&name)?;
    let file = player_file_in(&instance.screenshots_dir(), &name).ok()?;
    fs::symlink_metadata(&file)
        .ok()
        .filter(fs::Metadata::is_file)?;
    Some(ServedImage {
        media_type,
        bytes: files::read(&file).ok()?,
    })
}

fn address_of(name: &str) -> String {
    let name = utf8_percent_encode(name, NON_ALPHANUMERIC);
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{name}")
    } else {
        format!("{SCHEME}://localhost/{name}")
    }
}

fn media_type(name: &str) -> Option<&'static str> {
    let extension = Path::new(name).extension()?.to_str()?;
    IMAGES
        .iter()
        .find(|(known, _)| extension.eq_ignore_ascii_case(known))
        .map(|(_, media_type)| *media_type)
}

#[cfg(test)]
mod tests {
    use url::Url;

    use super::*;

    fn with_captures() -> (tempfile::TempDir, GameInstance) {
        let root = tempfile::tempdir().unwrap();
        let instance = GameInstance::new(root.path().join("jeu"));
        let dir = instance.screenshots_dir();
        fs::create_dir_all(dir.join("dossier.png")).unwrap();
        fs::write(dir.join("été 1%.PNG"), "image").unwrap();
        fs::write(dir.join("notes.txt"), "texte").unwrap();
        fs::write(root.path().join("jeu/secret.png"), "secret").unwrap();
        (root, instance)
    }

    #[test]
    fn a_listed_capture_is_served_at_its_address_then_deleted() {
        let (_root, instance) = with_captures();
        let listed = list(&instance).screenshots;
        assert_eq!(listed.len(), 1);
        let address = Url::parse(&listed[0].url).unwrap();
        assert_eq!(
            serve(&instance, address.path()),
            Some(ServedImage {
                media_type: "image/png",
                bytes: b"image".to_vec()
            })
        );
        assert_eq!(delete(&instance, "été 1%.PNG").unwrap().screenshots, []);
        assert!(delete(&instance, "../secret.png").is_err());
    }

    #[test]
    fn nothing_but_a_capture_is_served() {
        let (_root, instance) = with_captures();
        for path in [
            "/notes.txt",
            "/dossier.png",
            "/..%2Fsecret.png",
            "/../secret.png",
            "/absente.png",
            "/",
            "",
        ] {
            assert_eq!(serve(&instance, path), None, "{path}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_another_file_is_not_served() {
        use std::os::unix::fs::symlink;

        let (root, instance) = with_captures();
        symlink(
            root.path().join("jeu/secret.png"),
            instance.screenshots_dir().join("lien.png"),
        )
        .unwrap();
        assert_eq!(serve(&instance, "/lien.png"), None);
    }
}
