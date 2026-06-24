use base64::Engine;
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::vault::{OtpAlgorithm, VaultEntry};

#[derive(Debug, Deserialize)]
struct BitwardenExport {
    #[serde(default)]
    encrypted: bool,
    #[serde(default, rename = "encKeyValidation_DO_NOT_EDIT")]
    enc_key_validation_do_not_edit: Option<String>,
    #[serde(default)]
    salt: Option<String>,
    #[serde(default)]
    kdf: Option<u32>,
    #[serde(default)]
    kdf_iterations: Option<u32>,
    #[serde(default)]
    kdf_memory: Option<u32>,
    #[serde(default)]
    kdf_parallelism: Option<u32>,
    #[serde(default)]
    data: Option<String>,
    #[serde(default)]
    items: Vec<BitwardenItem>,
}

#[derive(Debug, Deserialize)]
struct BitwardenItem {
    name: Option<String>,
    login: Option<BitwardenLogin>,
}

#[derive(Debug, Deserialize)]
struct BitwardenLogin {
    totp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenDecryptedBody {
    #[serde(default)]
    items: Vec<BitwardenItem>,
}

pub struct ImportResult {
    pub entries: Vec<VaultEntry>,
    pub skipped: usize,
}

pub fn import_from_file(path: &std::path::Path, export_password: Option<&str>) -> AppResult<ImportResult> {
    let data = std::fs::read_to_string(path)?;
    import_from_json(&data, export_password)
}

pub fn import_from_json(json: &str, export_password: Option<&str>) -> AppResult<ImportResult> {
    let export: BitwardenExport = serde_json::from_str(json)?;

    if export.encrypted {
        let password = export_password.ok_or_else(|| {
            AppError::Import("Bitwarden export is encrypted; provide export password".into())
        })?;
        let items = decrypt_bitwarden_items(&export, password)?;
        return parse_items(items);
    }

    parse_items(export.items)
}

fn parse_items(items: Vec<BitwardenItem>) -> AppResult<ImportResult> {
    let mut entries = Vec::new();
    let mut skipped = 0;

    for item in items {
        let Some(login) = item.login else {
            skipped += 1;
            continue;
        };
        let Some(totp_raw) = login.totp.filter(|s| !s.trim().is_empty()) else {
            skipped += 1;
            continue;
        };

        let name = item.name.unwrap_or_else(|| "Unknown".to_string());
        match parse_totp_field(&totp_raw, &name) {
            Ok(entry) => entries.push(entry),
            Err(_) => skipped += 1,
        }
    }

    Ok(ImportResult { entries, skipped })
}

pub fn parse_totp_for_import(totp_raw: &str, item_name: &str) -> AppResult<VaultEntry> {
    parse_totp_field(totp_raw, item_name)
}

fn parse_totp_field(totp_raw: &str, item_name: &str) -> AppResult<VaultEntry> {
    let trimmed = totp_raw.trim();

    if trimmed.to_lowercase().starts_with("otpauth://") {
        let totp = totp_rs::TOTP::from_url_unchecked(trimmed)
            .map_err(|e| AppError::Import(format!("invalid otpauth URI for {item_name}: {e}")))?;

        let secret = totp.get_secret_base32();
        let issuer = totp.issuer.clone().unwrap_or_default();
        let account = if totp.account_name.is_empty() {
            item_name.to_string()
        } else {
            totp.account_name.clone()
        };

        let mut entry = VaultEntry::new(account, issuer, secret);
        entry.algorithm = match totp.algorithm {
            totp_rs::Algorithm::SHA1 => OtpAlgorithm::SHA1,
            totp_rs::Algorithm::SHA256 => OtpAlgorithm::SHA256,
            totp_rs::Algorithm::SHA512 => OtpAlgorithm::SHA512,
            #[allow(unreachable_patterns)]
            other => {
                return Err(AppError::Import(format!(
                    "unsupported algorithm for {item_name}: {other:?}"
                )));
            }
        };
        entry.digits = totp.digits as u8;
        entry.period = totp.step;
        return Ok(entry);
    }

    Ok(VaultEntry::new(
        item_name,
        "",
        &crate::totp::normalize_base32_secret(trimmed),
    ))
}

fn decrypt_bitwarden_items(export: &BitwardenExport, password: &str) -> AppResult<Vec<BitwardenItem>> {
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};
    use pbkdf2::pbkdf2_hmac;

    let enc_key_validation = export
        .enc_key_validation_do_not_edit
        .as_ref()
        .ok_or_else(|| AppError::Import("missing encKeyValidation_DO_NOT_EDIT field".into()))?;
    let salt_b64 = export
        .salt
        .as_ref()
        .ok_or_else(|| AppError::Import("missing salt field".into()))?;
    let data_b64 = export
        .data
        .as_ref()
        .ok_or_else(|| AppError::Import("missing data field in encrypted export".into()))?;

    let kdf_type = export.kdf.unwrap_or(0);
    if kdf_type != 0 {
        return Err(AppError::Import(
            "only PBKDF2 Bitwarden exports are supported in v1".into(),
        ));
    }

    let iterations = export.kdf_iterations.unwrap_or(600_000);
    let salt = base64::engine::general_purpose::STANDARD
        .decode(salt_b64)
        .map_err(|e| AppError::Import(format!("invalid salt: {e}")))?;

    let mut key = [0u8; 32];
    pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), &salt, iterations, &mut key);

    let cipher = ChaCha20Poly1305::new_from_slice(&key)
        .map_err(|e| AppError::Import(e.to_string()))?;

    let enc_validation = base64::engine::general_purpose::STANDARD
        .decode(enc_key_validation)
        .map_err(|e| AppError::Import(format!("invalid encKeyValidation: {e}")))?;
    if enc_validation.len() < 12 {
        return Err(AppError::Import("invalid encKeyValidation payload".into()));
    }
    let (nonce_bytes, ciphertext) = enc_validation.split_at(12);
    let nonce = Nonce::from_slice(nonce_bytes);
    let validation = cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| AppError::Import("invalid Bitwarden export password".into()))?;
    if validation != b"2.check" {
        return Err(AppError::Import("invalid Bitwarden export password".into()));
    }

    let enc_data = base64::engine::general_purpose::STANDARD
        .decode(data_b64)
        .map_err(|e| AppError::Import(format!("invalid data field: {e}")))?;
    if enc_data.len() < 12 {
        return Err(AppError::Import("invalid encrypted data payload".into()));
    }
    let (data_nonce_bytes, data_ciphertext) = enc_data.split_at(12);
    let data_nonce = Nonce::from_slice(data_nonce_bytes);
    let plaintext = cipher
        .decrypt(data_nonce, data_ciphertext)
        .map_err(|_| AppError::Import("failed to decrypt Bitwarden export data".into()))?;

    let body: BitwardenDecryptedBody = serde_json::from_slice(&plaintext)?;
    Ok(body.items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_unencrypted_export() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 1,
                    "name": "GitHub",
                    "login": {
                        "totp": "otpauth://totp/GitHub:user@example.com?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&algorithm=SHA1&digits=6&period=30"
                    }
                },
                {
                    "type": 1,
                    "name": "No OTP",
                    "login": { "username": "x" }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.skipped, 1);
        assert_eq!(result.entries[0].issuer, "GitHub");
    }

    #[test]
    fn parse_raw_secret() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 1,
                    "name": "Test",
                    "login": { "totp": "JBSWY3DPEHPK3PXP" }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.entries.len(), 1);
        assert_eq!(result.entries[0].secret, "JBSWY3DPEHPK3PXP");
    }
}
