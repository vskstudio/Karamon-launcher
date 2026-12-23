use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageError, ImageReader};
use percent_encoding::{NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use serde::Serialize;
use thiserror::Error;

use crate::shared::files::{self, FileError};
use crate::shared::game_instance::GameInstance;
use crate::shared::player_file_name::{InvalidFileName, player_file_in};

/// The address scheme the interface reads screenshots with.
pub const SCHEME: &str = "karamon-shot";

const ORIGINAL: &str = "original";
const THUMBNAIL: &str = "thumbnail";
const THUMBNAIL_WIDTH: u32 = 480;
const THUMBNAIL_HEIGHT: u32 = 300;
const THUMBNAIL_QUALITY: u8 = 82;

const IMAGES: &[(&str, &str)] = &[
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
];

/// Why a screenshot could not be read or deleted.
#[derive(Debug, Error)]
pub enum ScreenshotError {
    /// The name is not a plain file name.
    #[error(transparent)]
    Name(#[from] InvalidFileName),
    /// The file could not be read or deleted.
    #[error(transparent)]
    File(#[from] FileError),
    /// The screenshot no longer exists.
    #[error("Capture introuvable.")]
    Missing,
    /// The image could not be decoded.
    #[error("Capture illisible : {0}")]
    Unreadable(#[from] ImageError),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Screenshot {
    pub(crate) name: String,
    pub(crate) url: String,
    pub(crate) thumbnail_url: String,
    pub(crate) size: u64,
    pub(crate) mtime: f64,
}

/// The screenshots of a game folder, newest first, each with its addresses.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScreenshotsList {
    pub(crate) dir: PathBuf,
    pub(crate) screenshots: Vec<Screenshot>,
}

/// An image, ready to be served to the interface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedImage {
    /// The media type of the image.
    pub media_type: &'static str,
    /// The encoded image.
    pub bytes: Vec<u8>,
}

/// A decoded image, ready for the clipboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pixels {
    /// The width, in pixels.
    pub width: u32,
    /// The height, in pixels.
    pub height: u32,
    /// Four bytes a pixel, row by row: red, green, blue, opacity.
    pub rgba: Vec<u8>,
}

/// Lists the screenshots of `instance`.
pub fn list(instance: &GameInstance) -> ScreenshotsList {
    let dir = instance.screenshots_dir();
    let screenshots = files::newest_first(&dir, |name| media_type(name).is_some())
        .into_iter()
        .map(|file| Screenshot {
            url: address_of(ORIGINAL, &file.name),
            thumbnail_url: address_of(THUMBNAIL, &file.name),
            name: file.name,
            size: file.size,
            mtime: file.mtime,
        })
        .collect();
    ScreenshotsList { dir, screenshots }
}

/// Deletes a screenshot and returns the ones left.
///
/// # Errors
///
/// Returns [`ScreenshotError::Name`] when `name` could leave the folder, and
/// [`ScreenshotError::File`] when the file resists.
pub fn delete(instance: &GameInstance, name: &str) -> Result<ScreenshotsList, ScreenshotError> {
    files::remove_file(&player_file_in(&instance.screenshots_dir(), name)?)?;
    Ok(list(instance))
}

/// Serves the path of a [`SCHEME`] address, or `None` when it names no screenshot.
///
/// A thumbnail that cannot be made is replaced by the original.
pub fn serve(instance: &GameInstance, url_path: &str) -> Option<ServedImage> {
    let (rendition, encoded) = url_path.strip_prefix('/')?.split_once('/')?;
    let name = percent_decode_str(encoded).decode_utf8().ok()?;
    let media_type = media_type(&name)?;
    let file = capture_file(instance, &name).ok()?;
    let original = || {
        files::read(&file)
            .ok()
            .map(|bytes| ServedImage { media_type, bytes })
    };
    match rendition {
        ORIGINAL => original(),
        THUMBNAIL => thumbnail(&file).ok().or_else(original),
        _ => None,
    }
}

/// Decodes a screenshot.
///
/// # Errors
///
/// Returns [`ScreenshotError::Name`] when `name` could leave the folder,
/// [`ScreenshotError::Missing`] when the file no longer exists, and
/// [`ScreenshotError::File`] or [`ScreenshotError::Unreadable`] when it cannot
/// be read or decoded.
pub fn pixels(instance: &GameInstance, name: &str) -> Result<Pixels, ScreenshotError> {
    let image = decoded(&capture_file(instance, name)?)?.into_rgba8();
    Ok(Pixels {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    })
}

fn capture_file(instance: &GameInstance, name: &str) -> Result<PathBuf, ScreenshotError> {
    let file = player_file_in(&instance.screenshots_dir(), name)?;
    let is_capture = media_type(name).is_some()
        && fs::symlink_metadata(&file).is_ok_and(|metadata| metadata.is_file());
    is_capture.then_some(file).ok_or(ScreenshotError::Missing)
}

fn decoded(file: &Path) -> Result<DynamicImage, ScreenshotError> {
    let bytes = Cursor::new(files::read(file)?);
    let reader = ImageReader::new(bytes)
        .with_guessed_format()
        .map_err(ImageError::from)?;
    Ok(reader.decode()?)
}

fn thumbnail(file: &Path) -> Result<ServedImage, ScreenshotError> {
    let small = decoded(file)?
        .thumbnail(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT)
        .into_rgb8();
    let mut bytes = Vec::new();
    small.write_with_encoder(JpegEncoder::new_with_quality(&mut bytes, THUMBNAIL_QUALITY))?;
    Ok(ServedImage {
        media_type: "image/jpeg",
        bytes,
    })
}

fn address_of(rendition: &str, name: &str) -> String {
    let name = utf8_percent_encode(name, NON_ALPHANUMERIC);
    if cfg!(windows) {
        format!("http://{SCHEME}.localhost/{rendition}/{name}")
    } else {
        format!("{SCHEME}://localhost/{rendition}/{name}")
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
    use image::{Rgba, RgbaImage};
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
        let unreadable = Url::parse(&listed[0].thumbnail_url).unwrap();
        assert_eq!(
            serve(&instance, unreadable.path()),
            serve(&instance, address.path())
        );
        assert_eq!(delete(&instance, "été 1%.PNG").unwrap().screenshots, []);
        assert!(matches!(
            delete(&instance, "../secret.png"),
            Err(ScreenshotError::Name(_))
        ));
    }

    #[test]
    fn a_capture_is_shown_small_and_copied_whole() {
        let (_root, instance) = with_captures();
        let capture = RgbaImage::from_pixel(1920, 1080, Rgba([10, 20, 30, 255]));
        capture
            .save(instance.screenshots_dir().join("grande.png"))
            .unwrap();
        let small = serve(&instance, "/thumbnail/grande.png").unwrap();
        assert_eq!(small.media_type, "image/jpeg");
        let shown = image::load_from_memory(&small.bytes).unwrap();
        assert_eq!((shown.width(), shown.height()), (480, 270));

        let copied = pixels(&instance, "grande.png").unwrap();
        assert_eq!((copied.width, copied.height), (1920, 1080));
        assert_eq!(copied.rgba.first_chunk(), Some(&[10, 20, 30, 255]));
        assert!(matches!(
            pixels(&instance, "../secret.png"),
            Err(ScreenshotError::Name(_))
        ));
        assert!(matches!(
            pixels(&instance, "été 1%.PNG"),
            Err(ScreenshotError::Unreadable(_))
        ));
        assert!(matches!(
            pixels(&instance, "notes.txt"),
            Err(ScreenshotError::Missing)
        ));
    }

    #[test]
    fn nothing_but_a_capture_is_served() {
        let (_root, instance) = with_captures();
        for path in [
            "/original/notes.txt",
            "/original/dossier.png",
            "/original/..%2Fsecret.png",
            "/thumbnail/..%2Fsecret.png",
            "/original/../secret.png",
            "/original/absente.png",
            "/ailleurs/%C3%A9t%C3%A9%201%25.PNG",
            "/original/",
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
        assert_eq!(serve(&instance, "/original/lien.png"), None);
    }
}
