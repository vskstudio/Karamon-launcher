use std::path::{Path, PathBuf};

use thiserror::Error;

/// A name that is not a plain file name, and could leave its folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("Nom invalide")]
pub struct InvalidFileName;

pub(crate) fn player_file_in(folder: &Path, name: &str) -> Result<PathBuf, InvalidFileName> {
    let refused = matches!(name, "" | "." | "..")
        || name.contains(['\\', '/', '\0'])
        || (cfg!(windows) && name.contains(':'));
    if refused {
        return Err(InvalidFileName);
    }
    Ok(folder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bare_file_name_is_accepted() {
        let folder = Path::new("captures");
        assert_eq!(player_file_in(folder, "a.png"), Ok(folder.join("a.png")));
        for name in ["", ".", "..", "../a", "a/b", "a\\b", "a\0"] {
            assert_eq!(
                player_file_in(folder, name),
                Err(InvalidFileName),
                "{name:?}"
            );
        }
    }
}
