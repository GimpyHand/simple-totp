use std::fs;
use std::path::Path;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce};
use getrandom::getrandom;
use zeroize::Zeroizing;

use super::Vault;
use crate::error::{AppError, AppResult};

const MAGIC: &[u8; 4] = b"OTPV";
const VERSION: u8 = 1;
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

pub fn create_vault_file(path: &Path, password: &str, vault: &Vault) -> AppResult<()> {
    if path.exists() {
        return Err(AppError::VaultExists(path.display().to_string()));
    }
    save_vault(path, password, vault)
}

pub fn load_vault(path: &Path, password: &str) -> AppResult<Vault> {
    if !path.exists() {
        return Err(AppError::VaultNotFound(path.display().to_string()));
    }

    let data = fs::read(path)?;
    decrypt_vault(&data, password)
}

pub fn save_vault(path: &Path, password: &str, vault: &Vault) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let plaintext = serde_json::to_vec(vault)?;
    let encrypted = encrypt_vault(&plaintext, password)?;
    fs::write(path, encrypted)?;
    Ok(())
}

fn derive_key(password: &str, salt: &[u8]) -> AppResult<Zeroizing<[u8; 32]>> {
    let params = Params::new(19 * 1024, 2, 1, Some(32))
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    Ok(key)
}

fn encrypt_vault(plaintext: &[u8], password: &str) -> AppResult<Vec<u8>> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom(&mut salt).map_err(|e| AppError::Crypto(e.to_string()))?;
    getrandom(&mut nonce_bytes).map_err(|e| AppError::Crypto(e.to_string()))?;

    let key = derive_key(password, &salt)?;
    let cipher = ChaCha20Poly1305::new_from_slice(key.as_ref())
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|e| AppError::Crypto(e.to_string()))?;

    let mut out = Vec::with_capacity(4 + 1 + SALT_LEN + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.extend_from_slice(&salt);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

fn decrypt_vault(data: &[u8], password: &str) -> AppResult<Vault> {
    if data.len() < 4 + 1 + SALT_LEN + NONCE_LEN + 16 {
        return Err(AppError::InvalidPassword);
    }
    if &data[..4] != MAGIC {
        return Err(AppError::Crypto("invalid vault file format".into()));
    }
    if data[4] != VERSION {
        return Err(AppError::Crypto("unsupported vault version".into()));
    }

    let salt = &data[5..5 + SALT_LEN];
    let nonce_bytes = &data[5 + SALT_LEN..5 + SALT_LEN + NONCE_LEN];
    let ciphertext = &data[5 + SALT_LEN + NONCE_LEN..];

    let key = derive_key(password, salt)?;
    let cipher = ChaCha20Poly1305::new_from_slice(key.as_ref())
        .map_err(|e| AppError::Crypto(e.to_string()))?;
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| AppError::InvalidPassword)?;

    serde_json::from_slice(&plaintext).map_err(|_| AppError::InvalidPassword)
}
