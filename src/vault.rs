//! Local AES-256-GCM secret encryption for stored remote API keys.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{Ordering, compiler_fence};

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use rand::RngCore;

use crate::error::{BridgeError, Result};

const ENC_PREFIX: &str = "enc:v1:";
const KEY_LEN: usize = 32;
const NONCE_LEN: usize = 12;

/// Encrypts and decrypts API keys using a local 256-bit keyfile.
#[derive(Clone)]
pub struct Vault {
    key: [u8; KEY_LEN],
    key_path: PathBuf,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("key_path", &self.key_path)
            .field("key", &"[redacted]")
            .finish()
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        #[expect(
            unsafe_code,
            reason = "volatile zeroize of 256-bit vault key material on drop"
        )]
        // SAFETY: `self.key` is uniquely owned valid stack memory of `KEY_LEN` bytes.
        unsafe {
            for b in &mut self.key {
                std::ptr::write_volatile(b, 0);
            }
        }
        compiler_fence(Ordering::SeqCst);
    }
}

impl Vault {
    /// Load or generate a local keyfile inside `data_dir`.
    ///
    /// # Errors
    /// Returns [`BridgeError::Io`] or [`BridgeError::Vault`] if the keyfile cannot be read, created, or decoded.
    pub fn open(data_dir: &Path) -> Result<Self> {
        fs::create_dir_all(data_dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Err(err) = fs::set_permissions(data_dir, fs::Permissions::from_mode(0o700)) {
                tracing::debug!(error = %err, dir = %data_dir.display(), "could not tighten vault directory permissions");
            }
        }
        let key_path = data_dir.join(".vault.key");
        let key = match read_keyfile(&key_path) {
            Ok(existing) => existing,
            Err(BridgeError::Io(err)) if err.kind() == std::io::ErrorKind::NotFound => {
                let mut generated = [0u8; KEY_LEN];
                rand::thread_rng().fill_bytes(&mut generated);
                match write_secret_file(&key_path, &BASE64.encode(generated)) {
                    Ok(()) => generated,
                    Err(BridgeError::Io(werr)) if werr.kind() == std::io::ErrorKind::AlreadyExists => {
                        read_keyfile(&key_path)?
                    }
                    Err(other) => return Err(other),
                }
            }
            Err(other) => return Err(other),
        };
        Ok(Self { key, key_path })
    }

    /// Construct a vault from an explicit key (used in unit tests).
    #[cfg(test)]
    pub(crate) fn from_key(key: [u8; KEY_LEN]) -> Self {
        Self {
            key,
            key_path: PathBuf::new(),
        }
    }

    /// Encrypt plaintext unless it is empty or already a valid encrypted token for this vault.
    ///
    /// # Errors
    /// Returns [`BridgeError::Vault`] if AES-GCM encryption fails or an `enc:v1:` token is corrupt.
    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        let trimmed = plaintext.trim();
        if trimmed.is_empty() {
            return Ok(String::new());
        }
        if trimmed.starts_with(ENC_PREFIX) {
            let _ = self.decrypt(trimmed)?;
            return Ok(trimmed.to_owned());
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| BridgeError::Vault(format!("cipher init failed: {e}")))?;
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, trimmed.as_bytes())
            .map_err(|e| BridgeError::Vault(format!("encryption failed: {e}")))?;
        let mut payload = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        payload.extend_from_slice(&nonce_bytes);
        payload.extend_from_slice(&ciphertext);
        Ok(format!("{ENC_PREFIX}{}", BASE64.encode(payload)))
    }

    /// Decrypt an `enc:v1:` token, or pass through legacy plaintext.
    ///
    /// # Errors
    /// Returns [`BridgeError::Vault`] if ciphertext decoding or authentication fails.
    pub fn decrypt(&self, stored: &str) -> Result<String> {
        let Some(encoded) = stored.strip_prefix(ENC_PREFIX) else {
            return Ok(stored.to_owned());
        };
        let payload = BASE64
            .decode(encoded)
            .map_err(|e| BridgeError::Vault(format!("ciphertext decode failed: {e}")))?;
        if payload.len() <= NONCE_LEN {
            return Err(BridgeError::Vault("ciphertext truncated".to_owned()));
        }
        let (nonce_bytes, ciphertext) = payload.split_at(NONCE_LEN);
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| BridgeError::Vault(format!("cipher init failed: {e}")))?;
        let plaintext = cipher
            .decrypt(Nonce::from_slice(nonce_bytes), ciphertext)
            .map_err(|_| BridgeError::Vault("decryption failed (wrong key or corrupted secret)".to_owned()))?;
        String::from_utf8(plaintext)
            .map_err(|e| BridgeError::Vault(format!("decrypted secret is not utf-8: {e}")))
    }

    /// Return a safe masked preview of a secret for UI display.
    #[must_use]
    pub fn mask(plaintext: &str) -> String {
        let trimmed = plaintext.trim();
        if trimmed.is_empty() {
            return String::new();
        }
        let chars: Vec<char> = trimmed.chars().collect();
        if chars.len() <= 8 {
            return "••••••••".to_owned();
        }
        let prefix: String = chars.iter().take(4).collect();
        let suffix: String = chars.iter().skip(chars.len() - 4).collect();
        format!("{prefix}••••{suffix}")
    }
}

fn read_keyfile(path: &Path) -> Result<[u8; KEY_LEN]> {
    let raw = fs::read_to_string(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(err) = fs::set_permissions(path, fs::Permissions::from_mode(0o600)) {
            tracing::debug!(error = %err, file = %path.display(), "could not tighten vault keyfile permissions");
        }
    }
    let bytes = BASE64
        .decode(raw.trim())
        .map_err(|e| BridgeError::Vault(format!("invalid keyfile encoding: {e}")))?;
    if bytes.len() != KEY_LEN {
        return Err(BridgeError::Vault("invalid keyfile length".to_owned()));
    }
    let mut key = [0u8; KEY_LEN];
    key.copy_from_slice(&bytes);
    Ok(key)
}

fn write_secret_file(path: &Path, content: &str) -> Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        if let Err(err) = f.write_all(content.as_bytes()).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = fs::remove_file(path);
            return Err(err.into());
        }
        Ok(())
    }
    #[cfg(not(unix))]
    {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?;
        if let Err(err) = f.write_all(content.as_bytes()).and_then(|()| f.sync_all()) {
            drop(f);
            let _ = fs::remove_file(path);
            return Err(err.into());
        }
        #[cfg(windows)]
        restrict_windows_key_acl(path);
        Ok(())
    }
}

#[cfg(windows)]
fn restrict_windows_key_acl(path: &Path) {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let Ok(whoami) = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return;
    };
    if !whoami.status.success() {
        return;
    }
    let line = String::from_utf8_lossy(&whoami.stdout);
    let Some(sid) = line
        .trim()
        .rsplit(',')
        .next()
        .map(|s| s.trim().trim_matches('"'))
        .filter(|s| s.starts_with("S-1-"))
    else {
        return;
    };
    let grant = format!("*{sid}:F");
    match Command::new("icacls")
        .arg(path)
        .args(["/inheritance:r", "/grant:r", &grant])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
    {
        Ok(st) if st.success() => {}
        Ok(st) => {
            tracing::debug!(status = %st, file = %path.display(), "icacls keyfile restriction returned non-zero");
        }
        Err(err) => {
            tracing::debug!(error = %err, file = %path.display(), "icacls keyfile restriction failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_secret_and_masks() {
        let vault = Vault::from_key([7u8; KEY_LEN]);
        let enc = vault.encrypt("sk-super-secret-1234").expect("encrypt");
        assert!(enc.starts_with(ENC_PREFIX));
        assert_ne!(enc, "sk-super-secret-1234");
        assert_eq!(vault.decrypt(&enc).expect("decrypt"), "sk-super-secret-1234");
        assert_eq!(Vault::mask("sk-super-secret-1234"), "sk-s••••1234");
        assert_eq!(Vault::mask("short"), "••••••••");
    }

    #[test]
    fn encrypt_rejects_corrupt_or_foreign_enc_prefix() {
        let vault = Vault::from_key([7u8; KEY_LEN]);
        let other = Vault::from_key([9u8; KEY_LEN]);
        let valid = vault.encrypt("sk-valid-secret").expect("encrypt");
        assert_eq!(vault.encrypt(&valid).expect("passthrough valid"), valid);

        let foreign = other.encrypt("sk-other-secret").expect("other encrypt");
        assert!(vault.encrypt(&foreign).is_err());
        assert!(vault.encrypt("enc:v1:not-valid-base64!!!").is_err());
        assert!(vault.encrypt("enc:v1:AAAA").is_err());
    }

    #[test]
    fn open_creates_and_reloads_keyfile_without_overwriting() {
        let dir = tempfile::tempdir().expect("tempdir");
        let v1 = Vault::open(dir.path()).expect("open v1");
        let enc = v1.encrypt("sk-persist-me").expect("encrypt");
        let v2 = Vault::open(dir.path()).expect("open v2");
        assert_eq!(v2.decrypt(&enc).expect("decrypt v2"), "sk-persist-me");
    }
}
