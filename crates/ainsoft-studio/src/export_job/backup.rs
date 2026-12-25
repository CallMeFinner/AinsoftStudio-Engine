//! Password-protected copy of the signing key. Without the key, a new
//! phone or a reinstall cannot update games that are already installed.
//!
//! Layout: magic, salt, nonce, then the key and certificate encrypted
//! with ChaCha20-Poly1305 under an Argon2id key from the password.

use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use rand::RngCore;

const MAGIC: &[u8; 8] = b"AINKEY01";
const SALT: usize = 16;
const NONCE: usize = 12;
const HEADER: usize = MAGIC.len() + SALT + NONCE;
/// Far above a real backup; refuses the wrong file early.
const MAX_BYTES: usize = 64 * 1024;
pub(crate) const MIN_PASSWORD: usize = 8;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Restored {
    Installed,
    AlreadyCurrent,
    /// A different key is in use; nothing was changed.
    WouldReplace,
}

/// Fixed for `AINKEY01`: changing them breaks existing backups.
fn cipher(password: &str, salt: &[u8]) -> Result<ChaCha20Poly1305, String> {
    let params = Params::new(19 * 1024, 2, 1, Some(32)).map_err(|e| e.to_string())?;
    let mut key = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| e.to_string())?;
    Ok(ChaCha20Poly1305::new(Key::from_slice(&key)))
}

fn seal(key: &[u8], cert: &[u8], password: &str) -> Result<Vec<u8>, String> {
    if password.chars().count() < MIN_PASSWORD {
        return Err(format!("Use at least {MIN_PASSWORD} characters"));
    }
    let mut out = MAGIC.to_vec();
    out.resize(HEADER, 0);
    rand::thread_rng().fill_bytes(&mut out[MAGIC.len()..]);
    let mut plain = (key.len() as u32).to_le_bytes().to_vec();
    plain.extend_from_slice(key);
    plain.extend_from_slice(cert);
    let (salt, nonce) = out[MAGIC.len()..].split_at(SALT);
    let sealed = cipher(password, salt)?
        .encrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: &plain,
                aad: &out,
            },
        )
        .map_err(|_| "Could not encrypt the key".to_string())?;
    out.extend(sealed);
    Ok(out)
}

fn open(data: &[u8], password: &str) -> Result<(Vec<u8>, Vec<u8>), String> {
    let not_backup = || "Not an Ainsoft key backup".to_string();
    if data.len() <= HEADER || data.len() > MAX_BYTES || !data.starts_with(MAGIC) {
        return Err(not_backup());
    }
    let (header, sealed) = data.split_at(HEADER);
    let (salt, nonce) = header[MAGIC.len()..].split_at(SALT);
    let plain = cipher(password, salt)?
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: sealed,
                aad: header,
            },
        )
        .map_err(|_| "Wrong password, or the file is damaged".to_string())?;
    let (len, rest) = plain.split_first_chunk::<4>().ok_or_else(not_backup)?;
    let (key, cert) = rest
        .split_at_checked(u32::from_le_bytes(*len) as usize)
        .ok_or_else(not_backup)?;
    check_pair(key, cert)?;
    Ok((key.to_vec(), cert.to_vec()))
}

/// The certificate must carry the key's public half.
fn check_pair(key: &[u8], cert: &[u8]) -> Result<(), String> {
    use rsa::pkcs8::{DecodePrivateKey, EncodePublicKey};
    let private = rsa::RsaPrivateKey::from_pkcs8_der(key).map_err(|e| e.to_string())?;
    let public = rsa::RsaPublicKey::from(&private)
        .to_public_key_der()
        .map_err(|e| e.to_string())?;
    let public = public.as_bytes();
    if !cert.windows(public.len()).any(|w| w == public) {
        return Err("The key and certificate do not match".into());
    }
    Ok(())
}

/// Backup bytes for the key in `dir`, creating the key on first use.
pub(crate) fn create(dir: &Path, password: &str) -> Result<Vec<u8>, String> {
    let (key, cert) = super::identity(dir)?;
    check_pair(&key, &cert)?;
    seal(&key, &cert, password)
}

/// Install the key from a backup. A different existing key is only
/// replaced when `replace` is set, and is kept beside the new one.
pub(crate) fn restore(
    dir: &Path,
    data: &[u8],
    password: &str,
    replace: bool,
) -> Result<Restored, String> {
    let (key, cert) = open(data, password)?;
    let files = [("key.der", key), ("cert.der", cert)];
    let fail = |e: std::io::Error| format!("Signing key: {e}");
    if files
        .iter()
        .all(|(name, bytes)| std::fs::read(dir.join(name)).is_ok_and(|old| old == *bytes))
    {
        return Ok(Restored::AlreadyCurrent);
    }
    let existing = files.iter().any(|(name, _)| dir.join(name).exists());
    if existing && !replace {
        return Ok(Restored::WouldReplace);
    }
    std::fs::create_dir_all(dir).map_err(fail)?;
    if existing {
        let free = (1..1000).find(|n| {
            files
                .iter()
                .all(|(name, _)| !dir.join(format!("{name}.old-{n}")).exists())
        });
        let n = free.ok_or("Signing key: too many old copies")?;
        for (name, _) in &files {
            let path = dir.join(name);
            if path.exists() {
                std::fs::copy(path, dir.join(format!("{name}.old-{n}"))).map_err(fail)?;
            }
        }
    }
    // Write both fully before either takes the live name.
    for (name, bytes) in &files {
        std::fs::write(dir.join(format!("{name}.new")), bytes).map_err(fail)?;
    }
    for (name, _) in &files {
        std::fs::rename(dir.join(format!("{name}.new")), dir.join(name)).map_err(fail)?;
    }
    Ok(Restored::Installed)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(std::path::PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("ainsoft-backup-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn backup_restores_the_same_key_on_a_new_install() {
        let (old, new) = (Temp::new("old"), Temp::new("new"));
        let data = create(&old.0, "correct horse").unwrap();
        assert_eq!(
            restore(&new.0, &data, "correct horse", false),
            Ok(Restored::Installed)
        );
        assert_eq!(
            super::super::identity(&new.0).unwrap(),
            super::super::identity(&old.0).unwrap()
        );
        assert_eq!(
            restore(&new.0, &data, "correct horse", false),
            Ok(Restored::AlreadyCurrent)
        );
    }

    #[test]
    fn another_key_is_replaced_only_on_request_and_kept() {
        let (old, new) = (Temp::new("from"), Temp::new("to"));
        let data = create(&old.0, "correct horse").unwrap();
        let before = super::super::identity(&new.0).unwrap();
        assert_eq!(
            restore(&new.0, &data, "correct horse", false),
            Ok(Restored::WouldReplace)
        );
        assert_eq!(super::super::identity(&new.0).unwrap(), before);
        assert_eq!(
            restore(&new.0, &data, "correct horse", true),
            Ok(Restored::Installed)
        );
        assert_eq!(
            std::fs::read(new.0.join("key.der.old-1")).unwrap(),
            before.0
        );
    }

    #[test]
    fn wrong_password_damage_and_other_files_are_refused() {
        let dir = Temp::new("bad");
        assert!(create(&dir.0, "short").is_err());
        let mut data = create(&dir.0, "correct horse").unwrap();
        let (key, _) = super::super::identity(&dir.0).unwrap();
        assert!(!data.windows(32).any(|w| w == &key[key.len() - 32..]));
        assert!(open(&data, "wrong horse").is_err());
        assert!(open(b"hello", "correct horse").is_err());
        assert!(open(&data[..HEADER], "correct horse").is_err());
        *data.last_mut().unwrap() ^= 1;
        assert!(open(&data, "correct horse").is_err());
    }
}
