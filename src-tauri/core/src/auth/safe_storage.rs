#[cfg(any(not(windows), test))]
use aes::Aes128;
#[cfg(any(windows, test))]
use aes_gcm::Aes256Gcm;
#[cfg(any(windows, test))]
use aes_gcm::aead::{Aead, KeyInit};
#[cfg(any(not(windows), test))]
use cbc::cipher::block_padding::Pkcs7;
#[cfg(any(not(windows), test))]
use cbc::cipher::{BlockModeDecrypt, BlockModeEncrypt, KeyIvInit};
#[cfg(any(not(windows), test))]
use cbc::{Decryptor, Encryptor};
#[cfg(any(not(windows), test))]
use pbkdf2::pbkdf2_hmac;
#[cfg(any(not(windows), test))]
use sha1::Sha1;
use thiserror::Error;

#[cfg(any(target_os = "linux", test))]
const KEYRING_TAG: &[u8] = b"v11";
const PLAIN_TAG: &[u8] = b"v10";
#[cfg(any(not(windows), test))]
const SALT: &[u8] = b"saltysalt";
#[cfg(any(not(windows), test))]
const CBC_IV: [u8; 16] = [b' '; 16];
#[cfg(any(windows, test))]
const NONCE_LENGTH: usize = 12;
#[cfg(any(target_os = "linux", test))]
const PASSWORD_WITHOUT_KEYRING: &[u8] = b"peanuts";
#[cfg(any(target_os = "linux", test))]
const LINUX_ROUNDS: u32 = 1;
#[cfg(all(target_os = "macos", not(test)))]
const MACOS_ROUNDS: u32 = 1003;
#[cfg(any(windows, not(test)))]
const ELECTRON_APP_NAME: &str = "karamon-launcher";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Stockage chiffré indisponible sur ce système")]
    Unavailable,
    #[error("chiffrement impossible")]
    Seal,
    #[error("nombre aléatoire indisponible : {0}")]
    Random(#[from] getrandom::Error),
}

#[derive(Clone, PartialEq, Eq)]
enum Key {
    #[cfg(any(not(windows), test))]
    Cbc([u8; 16]),
    #[cfg(any(windows, test))]
    Gcm([u8; 32]),
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct StorageKey {
    tag: &'static [u8],
    key: Key,
}

impl StorageKey {
    #[cfg(any(not(windows), test))]
    fn from_password(tag: &'static [u8], password: &[u8], rounds: u32) -> Self {
        let mut key = [0; 16];
        pbkdf2_hmac::<Sha1>(password, SALT, rounds, &mut key);
        Self {
            tag,
            key: Key::Cbc(key),
        }
    }

    pub(super) fn seal(&self, secret: &str) -> Result<Vec<u8>, StorageError> {
        let sealed = match &self.key {
            #[cfg(any(not(windows), test))]
            Key::Cbc(key) => {
                let mut buffer = [secret.as_bytes(), &[0; CBC_IV.len()]].concat();
                Encryptor::<Aes128>::new(&(*key).into(), &CBC_IV.into())
                    .encrypt_padded::<Pkcs7>(&mut buffer, secret.len())
                    .or(Err(StorageError::Seal))?
                    .to_vec()
            }
            #[cfg(any(windows, test))]
            Key::Gcm(key) => {
                let mut nonce = [0; NONCE_LENGTH];
                getrandom::fill(&mut nonce)?;
                let body = Aes256Gcm::new(&(*key).into())
                    .encrypt(&nonce.into(), secret.as_bytes())
                    .or(Err(StorageError::Seal))?;
                [nonce.as_slice(), &body].concat()
            }
        };
        Ok([self.tag, &sealed].concat())
    }

    pub(super) fn open(&self, sealed: &[u8]) -> Option<String> {
        let body = sealed.strip_prefix(self.tag)?;
        let secret = match &self.key {
            #[cfg(any(not(windows), test))]
            Key::Cbc(key) => Decryptor::<Aes128>::new(&(*key).into(), &CBC_IV.into())
                .decrypt_padded_vec::<Pkcs7>(body)
                .ok()?,
            #[cfg(any(windows, test))]
            Key::Gcm(key) => {
                let (nonce, body) = body.split_first_chunk::<NONCE_LENGTH>()?;
                Aes256Gcm::new(&(*key).into())
                    .decrypt(&(*nonce).into(), body)
                    .ok()?
            }
        };
        String::from_utf8(secret).ok()
    }
}

#[cfg(test)]
pub(super) fn keys_of_this_system() -> Vec<StorageKey> {
    vec![StorageKey::from_password(
        PLAIN_TAG,
        PASSWORD_WITHOUT_KEYRING,
        LINUX_ROUNDS,
    )]
}

#[cfg(all(target_os = "linux", not(test)))]
pub(super) fn keys_of_this_system() -> Vec<StorageKey> {
    let plain = StorageKey::from_password(PLAIN_TAG, PASSWORD_WITHOUT_KEYRING, LINUX_ROUNDS);
    match linux::keyring_password() {
        Ok(password) => vec![
            StorageKey::from_password(KEYRING_TAG, &password, LINUX_ROUNDS),
            plain,
        ],
        Err(_) => vec![plain],
    }
}

#[cfg(all(target_os = "macos", not(test)))]
pub(super) fn keys_of_this_system() -> Vec<StorageKey> {
    macos::keychain_password()
        .map(|password| StorageKey::from_password(PLAIN_TAG, &password, MACOS_ROUNDS))
        .into_iter()
        .collect()
}

#[cfg(all(windows, not(test)))]
pub(super) fn keys_of_this_system() -> Vec<StorageKey> {
    windows::local_state_key()
        .map(|key| StorageKey {
            tag: PLAIN_TAG,
            key: Key::Gcm(key),
        })
        .into_iter()
        .collect()
}

#[cfg(all(any(target_os = "linux", target_os = "macos"), not(test)))]
fn new_password() -> Result<String, getrandom::Error> {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    let mut random = [0; 16];
    getrandom::fill(&mut random)?;
    Ok(STANDARD.encode(random))
}

#[cfg(all(target_os = "linux", not(test)))]
mod linux {
    use std::collections::HashMap;

    use secret_service::EncryptionType;
    use secret_service::blocking::SecretService;
    use thiserror::Error;

    use super::{ELECTRON_APP_NAME, new_password};

    const SCHEMA: &str = "chrome_libsecret_os_crypt_password_v2";

    #[derive(Debug, Error)]
    pub(super) enum KeyringError {
        #[error(transparent)]
        Service(#[from] secret_service::Error),
        #[error(transparent)]
        Random(#[from] getrandom::Error),
    }

    pub(super) fn keyring_password() -> Result<Vec<u8>, KeyringError> {
        let service = SecretService::connect(EncryptionType::Dh)?;
        let attributes =
            HashMap::from([("xdg:schema", SCHEMA), ("application", ELECTRON_APP_NAME)]);
        let found = service.search_items(attributes.clone())?;
        if let Some(item) = found.unlocked.first() {
            return Ok(item.get_secret()?);
        }
        if let Some(item) = found.locked.first() {
            item.unlock()?;
            return Ok(item.get_secret()?);
        }
        let password = new_password()?;
        let collection = service.get_default_collection()?;
        if collection.is_locked()? {
            collection.unlock()?;
        }
        let label = format!("{ELECTRON_APP_NAME} Safe Storage");
        collection.create_item(&label, attributes, password.as_bytes(), false, "text/plain")?;
        Ok(password.into_bytes())
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod macos {
    use security_framework::passwords::{get_generic_password, set_generic_password};

    use super::{ELECTRON_APP_NAME, new_password};

    const ITEM_NOT_FOUND: i32 = -25300;

    pub(super) fn keychain_password() -> Option<Vec<u8>> {
        let service = format!("{ELECTRON_APP_NAME} Safe Storage");
        match get_generic_password(&service, ELECTRON_APP_NAME) {
            Ok(password) => Some(password),
            Err(cause) if cause.code() == ITEM_NOT_FOUND => {
                let password = new_password().ok()?;
                set_generic_password(&service, ELECTRON_APP_NAME, password.as_bytes()).ok()?;
                Some(password.into_bytes())
            }
            Err(_) => None,
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::env;
    use std::path::PathBuf;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use serde_json::{Map, Value, json};
    use windows_dpapi::{Scope, decrypt_data, encrypt_data};

    use super::ELECTRON_APP_NAME;
    use crate::shared::durable_file::{FileState, JsonFile, UnreadablePolicy};
    use crate::shared::paths::user_data_root;

    const DPAPI_TAG: &[u8] = b"DPAPI";

    pub(super) fn local_state_key() -> Option<[u8; 32]> {
        let path = roaming_dir().join(ELECTRON_APP_NAME).join("Local State");
        let mut file = JsonFile::new(path, UnreadablePolicy::Refuse).compact();
        let mut state = match file.read_object() {
            FileState::Read(state) => state,
            FileState::Missing => Map::new(),
            FileState::Unreadable { .. } => return None,
        };
        let stored = state
            .get("os_crypt")
            .and_then(|crypt| crypt.get("encrypted_key"))
            .and_then(Value::as_str);
        if let Some(encoded) = stored {
            let wrapped = STANDARD.decode(encoded).ok()?;
            let key = decrypt_data(wrapped.strip_prefix(DPAPI_TAG)?, Scope::User, None).ok()?;
            return key.try_into().ok();
        }
        let mut key = [0; 32];
        getrandom::fill(&mut key).ok()?;
        let wrapped = encrypt_data(&key, Scope::User, None).ok()?;
        let encoded = STANDARD.encode([DPAPI_TAG, &wrapped].concat());
        state.insert("os_crypt".to_owned(), json!({ "encrypted_key": encoded }));
        file.write(&Value::Object(state)).ok()?;
        Some(key)
    }

    fn roaming_dir() -> PathBuf {
        env::var_os("APPDATA")
            .filter(|dir| !dir.is_empty())
            .map_or_else(user_data_root, PathBuf::from)
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    const SECRET_SEALED_BY_ELECTRON: &str = "jeton-essai-karamon";

    #[test]
    fn a_secret_sealed_by_electron_without_a_keyring_has_the_same_bytes() {
        let key = StorageKey::from_password(PLAIN_TAG, PASSWORD_WITHOUT_KEYRING, LINUX_ROUNDS);
        let sealed = STANDARD
            .decode("djEwAQughUXLFvihliocS+Z4v38rjIhtPgwAFF7qvZAaXgA=")
            .unwrap();
        assert_eq!(
            key.open(&sealed).as_deref(),
            Some(SECRET_SEALED_BY_ELECTRON)
        );
        assert_eq!(key.seal(SECRET_SEALED_BY_ELECTRON).unwrap(), sealed);
    }

    #[test]
    fn a_secret_sealed_by_electron_with_a_keyring_has_the_same_bytes() {
        let key = StorageKey::from_password(KEYRING_TAG, b"ejMcUJW7Mj+xNxby/IAsaw==", LINUX_ROUNDS);
        let sealed = STANDARD
            .decode("djExzc35sMAd2zRqeKocUKZqWxkaGFsITGruB1a1i/ma9jU=")
            .unwrap();
        assert_eq!(
            key.open(&sealed).as_deref(),
            Some(SECRET_SEALED_BY_ELECTRON)
        );
        assert_eq!(key.seal(SECRET_SEALED_BY_ELECTRON).unwrap(), sealed);
    }

    #[test]
    fn a_secret_is_read_back_with_its_own_key_only() {
        let keyring = StorageKey::from_password(KEYRING_TAG, b"mot de passe", LINUX_ROUNDS);
        let other = StorageKey::from_password(KEYRING_TAG, b"autre", LINUX_ROUNDS);
        let windows = StorageKey {
            tag: PLAIN_TAG,
            key: Key::Gcm([7; 32]),
        };
        for key in [&keyring, &windows] {
            let sealed = key.seal("jeton secret").unwrap();
            assert_eq!(key.open(&sealed).as_deref(), Some("jeton secret"));
            assert_ne!(other.open(&sealed).as_deref(), Some("jeton secret"));
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "needs the secret sealed on this machine by scripts/electron-safe-storage.ts"]
    fn electron_and_the_launcher_read_each_other_on_this_windows() {
        use std::{env, fs};

        use serde_json::Value;

        let auth_file = env::var_os("SEALED_AUTH_FILE").unwrap();
        let mut stored: Value = serde_json::from_slice(&fs::read(&auth_file).unwrap()).unwrap();
        let key = StorageKey {
            tag: PLAIN_TAG,
            key: Key::Gcm(windows::local_state_key().unwrap()),
        };
        let sealed = STANDARD
            .decode(stored["refreshTokenEnc"].as_str().unwrap())
            .unwrap();
        assert_eq!(
            key.open(&sealed).as_deref(),
            Some(SECRET_SEALED_BY_ELECTRON)
        );
        let answer = key.seal(SECRET_SEALED_BY_ELECTRON).unwrap();
        stored["refreshTokenEnc"] = STANDARD.encode(answer).into();
        fs::write(&auth_file, stored.to_string()).unwrap();
    }
}
