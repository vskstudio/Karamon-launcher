use std::fs::File;
use std::io::Read;
use std::path::Path;

use sha1::Sha1;
use sha2::{Digest, Sha256};

use super::files::{AtPath, FileError};

const SHA256_HEX_LENGTH: usize = 64;

/// The digests the launcher checks downloads with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algorithm {
    /// SHA-1, the one Mojang publishes.
    Sha1,
    /// SHA-256.
    Sha256,
}

impl Algorithm {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Sha1 => "SHA1",
            Self::Sha256 => "SHA256",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Checksum<'hex> {
    pub(crate) algorithm: Algorithm,
    pub(crate) expected: &'hex str,
}

impl<'hex> Checksum<'hex> {
    pub(crate) fn sha1(published: &'hex str) -> Option<Self> {
        Self::of(Algorithm::Sha1, published)
    }

    pub(crate) fn sha256(published: &'hex str) -> Option<Self> {
        Self::of(Algorithm::Sha256, published)
    }

    fn of(algorithm: Algorithm, published: &'hex str) -> Option<Self> {
        (!published.is_empty()).then_some(Self {
            algorithm,
            expected: published,
        })
    }

    pub(crate) fn accepts(self, digest: &str) -> bool {
        digest.eq_ignore_ascii_case(self.expected)
    }
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 0x0f])
        .filter_map(|nibble| char::from_digit(u32::from(nibble), 16))
        .collect()
}

pub(crate) fn sha1_hex(bytes: &[u8]) -> String {
    hex(&Sha1::digest(bytes))
}

#[cfg(test)]
pub(crate) fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub(crate) fn is_sha256(text: &str) -> bool {
    text.len() == SHA256_HEX_LENGTH && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

pub(crate) fn file_digest(path: &Path, algorithm: Algorithm) -> Result<String, FileError> {
    match algorithm {
        Algorithm::Sha1 => hash_file::<Sha1>(path),
        Algorithm::Sha256 => hash_file::<Sha256>(path),
    }
}

fn hash_file<Hash: Digest>(path: &Path) -> Result<String, FileError> {
    let mut file = File::open(path).at(path)?;
    let mut hash = Hash::new();
    let mut buffer = vec![0; 1 << 18];
    loop {
        let count = file.read(&mut buffer).at(path)?;
        if count == 0 {
            return Ok(hex(&hash.finalize()));
        }
        hash.update(buffer.get(..count).unwrap_or_default());
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn digests_match_the_published_vectors() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("abc");
        fs::write(&file, "abc").unwrap();
        assert_eq!(
            file_digest(&file, Algorithm::Sha1).unwrap(),
            "a9993e364706816aba3e25717850c26c9cd0d89d"
        );
        assert_eq!(
            file_digest(&file, Algorithm::Sha256).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn a_sha256_is_64_hexadecimal_digits() {
        assert!(is_sha256(&"aF".repeat(32)));
        assert!(!is_sha256(&"zz".repeat(32)));
        assert!(!is_sha256("ab"));
    }
}
