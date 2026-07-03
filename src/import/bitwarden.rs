use base64::Engine;
use serde::Deserialize;

use crate::error::{AppError, AppResult};
use crate::vault::{CardEntry, IdentityEntry, LoginEntry, OtpAlgorithm, SecureNoteEntry, TotpFields, VaultEntry, VaultItem};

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
    #[serde(default, rename = "type")]
    item_type: Option<u32>,
    name: Option<String>,
    notes: Option<String>,
    login: Option<BitwardenLogin>,
    #[serde(default)]
    card: Option<BitwardenCard>,
    #[serde(default)]
    identity: Option<BitwardenIdentity>,
}

#[derive(Debug, Deserialize)]
struct BitwardenCard {
    #[serde(default, rename = "cardholderName")]
    cardholder_name: Option<String>,
    #[serde(default)]
    brand: Option<String>,
    #[serde(default)]
    number: Option<String>,
    #[serde(default, rename = "expMonth")]
    exp_month: Option<String>,
    #[serde(default, rename = "expYear")]
    exp_year: Option<String>,
    #[serde(default)]
    code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenIdentity {
    #[serde(default)]
    title: Option<String>,
    #[serde(default, rename = "firstName")]
    first_name: Option<String>,
    #[serde(default, rename = "middleName")]
    middle_name: Option<String>,
    #[serde(default, rename = "lastName")]
    last_name: Option<String>,
    #[serde(default)]
    address1: Option<String>,
    #[serde(default)]
    address2: Option<String>,
    #[serde(default)]
    address3: Option<String>,
    #[serde(default)]
    city: Option<String>,
    #[serde(default)]
    state: Option<String>,
    #[serde(default, rename = "postalCode")]
    postal_code: Option<String>,
    #[serde(default)]
    country: Option<String>,
    #[serde(default)]
    company: Option<String>,
    #[serde(default)]
    email: Option<String>,
    #[serde(default)]
    phone: Option<String>,
    #[serde(default)]
    ssn: Option<String>,
    #[serde(default)]
    username: Option<String>,
    #[serde(default, rename = "passportNumber")]
    passport_number: Option<String>,
    #[serde(default, rename = "licenseNumber")]
    license_number: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenLogin {
    #[serde(default)]
    username: Option<String>,
    #[serde(default)]
    password: Option<String>,
    #[serde(default)]
    uris: Vec<BitwardenUri>,
    #[serde(default)]
    totp: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenUri {
    #[serde(default)]
    uri: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BitwardenDecryptedBody {
    #[serde(default)]
    items: Vec<BitwardenItem>,
}

pub struct ImportResult {
    pub items: Vec<VaultItem>,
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
    let mut vault_items = Vec::new();
    let mut skipped = 0;

    for item in items {
        if let Some(item_type) = item.item_type {
            if item_type == 2 {
                let name = item
                    .name
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "Untitled".to_string());
                let notes = item.notes.unwrap_or_default();
                if notes.trim().is_empty() {
                    skipped += 1;
                    continue;
                }
                vault_items.push(VaultItem::SecureNote(SecureNoteEntry::new(name, notes)));
                continue;
            }
            if item_type == 3 {
                if let Some(card) = parse_card_item(&item) {
                    vault_items.push(VaultItem::Card(card));
                } else {
                    skipped += 1;
                }
                continue;
            }
            if item_type == 4 {
                if let Some(identity) = parse_identity_item(&item) {
                    vault_items.push(VaultItem::Identity(identity));
                } else {
                    skipped += 1;
                }
                continue;
            }
            if item_type != 1 {
                skipped += 1;
                continue;
            }
        }

        let Some(login) = item.login else {
            skipped += 1;
            continue;
        };

        let name = item.name.unwrap_or_else(|| "Unknown".to_string());
        let has_credentials = has_credentials(&login);
        let totp_raw = login.totp.filter(|s| !s.trim().is_empty());

        if has_credentials {
            let mut entry = LoginEntry::new(
                name.clone(),
                login.username.unwrap_or_default(),
                login.password.unwrap_or_default(),
            );
            entry.url = first_uri(&login.uris);
            entry.notes = item.notes.unwrap_or_default();
            if let Some(totp_raw) = totp_raw {
                match parse_totp_to_fields(&totp_raw, &name) {
                    Ok(fields) => entry.totp = Some(fields),
                    Err(_) => skipped += 1,
                }
            }
            vault_items.push(VaultItem::Login(entry));
        } else if let Some(totp_raw) = totp_raw {
            match parse_totp_field(&totp_raw, &name) {
                Ok(entry) => vault_items.push(VaultItem::Totp(entry)),
                Err(_) => skipped += 1,
            }
        } else {
            skipped += 1;
        }
    }

    Ok(ImportResult {
        items: vault_items,
        skipped,
    })
}

fn has_credentials(login: &BitwardenLogin) -> bool {
    login
        .username
        .as_ref()
        .is_some_and(|s| !s.trim().is_empty())
        || login
            .password
            .as_ref()
            .is_some_and(|s| !s.trim().is_empty())
        || login
            .uris
            .iter()
            .any(|u| u.uri.as_ref().is_some_and(|s| !s.trim().is_empty()))
}

fn first_uri(uris: &[BitwardenUri]) -> String {
    uris.iter()
        .find_map(|u| u.uri.as_ref().filter(|s| !s.trim().is_empty()))
        .cloned()
        .unwrap_or_default()
}

fn opt_str(value: Option<String>) -> String {
    value.unwrap_or_default()
}

fn parse_card_item(item: &BitwardenItem) -> Option<CardEntry> {
    let card = item.card.as_ref()?;
    let name = item
        .name
        .as_ref()
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| "Untitled card".to_string());
    let notes = item.notes.clone().unwrap_or_default();
    let number = opt_str(card.number.clone());
    let cardholder_name = opt_str(card.cardholder_name.clone());
    let code = opt_str(card.code.clone());
    let brand = opt_str(card.brand.clone());
    let exp_month = opt_str(card.exp_month.clone());
    let exp_year = opt_str(card.exp_year.clone());

    if number.trim().is_empty()
        && cardholder_name.trim().is_empty()
        && code.trim().is_empty()
        && notes.trim().is_empty()
    {
        return None;
    }

    Some(CardEntry {
        id: uuid::Uuid::new_v4(),
        name,
        notes,
        cardholder_name,
        brand,
        number,
        exp_month,
        exp_year,
        code,
    })
}

fn parse_identity_item(item: &BitwardenItem) -> Option<IdentityEntry> {
    let identity = item.identity.as_ref()?;
    let name = item
        .name
        .as_ref()
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| "Untitled identity".to_string());
    let notes = item.notes.clone().unwrap_or_default();
    let entry = IdentityEntry {
        id: uuid::Uuid::new_v4(),
        name,
        notes,
        title: opt_str(identity.title.clone()),
        first_name: opt_str(identity.first_name.clone()),
        middle_name: opt_str(identity.middle_name.clone()),
        last_name: opt_str(identity.last_name.clone()),
        address1: opt_str(identity.address1.clone()),
        address2: opt_str(identity.address2.clone()),
        address3: opt_str(identity.address3.clone()),
        city: opt_str(identity.city.clone()),
        state: opt_str(identity.state.clone()),
        postal_code: opt_str(identity.postal_code.clone()),
        country: opt_str(identity.country.clone()),
        company: opt_str(identity.company.clone()),
        email: opt_str(identity.email.clone()),
        phone: opt_str(identity.phone.clone()),
        ssn: opt_str(identity.ssn.clone()),
        username: opt_str(identity.username.clone()),
        passport_number: opt_str(identity.passport_number.clone()),
        license_number: opt_str(identity.license_number.clone()),
    };

    if entry.notes.trim().is_empty()
        && entry.full_name().is_empty()
        && entry.email.trim().is_empty()
        && entry.phone.trim().is_empty()
        && entry.username.trim().is_empty()
        && entry.address1.trim().is_empty()
        && entry.company.trim().is_empty()
        && entry.ssn.trim().is_empty()
    {
        return None;
    }

    Some(entry)
}

pub fn parse_totp_for_import(totp_raw: &str, item_name: &str) -> AppResult<VaultEntry> {
    parse_totp_field(totp_raw, item_name)
}

pub fn parse_totp_to_fields(totp_raw: &str, item_name: &str) -> AppResult<TotpFields> {
    let entry = parse_totp_field(totp_raw, item_name)?;
    Ok(TotpFields {
        secret: entry.secret.clone(),
        algorithm: entry.algorithm,
        digits: entry.digits,
        period: entry.period,
    })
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

    let salt = base64::engine::general_purpose::STANDARD
        .decode(salt_b64)
        .map_err(|e| AppError::Import(format!("invalid salt: {e}")))?;

    let key = derive_bitwarden_key(export, password, &salt)?;

    let cipher = ChaCha20Poly1305::new_from_slice(key.as_ref())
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

fn derive_bitwarden_key(
    export: &BitwardenExport,
    password: &str,
    salt: &[u8],
) -> AppResult<zeroize::Zeroizing<[u8; 32]>> {
    use argon2::{Algorithm, Argon2, Params, Version};
    use pbkdf2::pbkdf2_hmac;
    use zeroize::Zeroizing;

    let kdf_type = export.kdf.unwrap_or(0);
    let mut key = Zeroizing::new([0u8; 32]);

    match kdf_type {
        0 => {
            let iterations = export.kdf_iterations.unwrap_or(600_000);
            pbkdf2_hmac::<sha2::Sha256>(password.as_bytes(), salt, iterations, key.as_mut());
        }
        1 => {
            let memory_kb = export.kdf_memory.unwrap_or(64 * 1024);
            let iterations = export.kdf_iterations.unwrap_or(3);
            let parallelism = export.kdf_parallelism.unwrap_or(4);
            let params = Params::new(memory_kb, iterations, parallelism, Some(32))
                .map_err(|e| AppError::Import(format!("invalid Argon2 params: {e}")))?;
            let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
            argon2
                .hash_password_into(password.as_bytes(), salt, key.as_mut())
                .map_err(|e| AppError::Import(format!("Argon2 key derivation failed: {e}")))?;
        }
        other => {
            return Err(AppError::Import(format!(
                "unsupported Bitwarden KDF type: {other}"
            )));
        }
    }

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_unencrypted_authenticator_export() {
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
        assert_eq!(result.items.len(), 2);
        assert_eq!(result.skipped, 0);
        assert!(matches!(result.items[0], VaultItem::Totp(_)));
        assert!(matches!(result.items[1], VaultItem::Login(_)));
    }

    #[test]
    fn parse_full_vault_login_with_password_and_totp() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 1,
                    "name": "Example",
                    "login": {
                        "username": "user@example.com",
                        "password": "hunter2",
                        "uris": [{"uri": "https://example.com"}],
                        "totp": "JBSWY3DPEHPK3PXP"
                    }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 1);
        let VaultItem::Login(login) = &result.items[0] else {
            panic!("expected login");
        };
        assert_eq!(login.username, "user@example.com");
        assert_eq!(login.password, "hunter2");
        assert_eq!(login.url, "https://example.com");
        assert!(login.totp.is_some());
    }

    #[test]
    fn parse_password_only_login() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 1,
                    "name": "Site",
                    "login": {
                        "username": "alice",
                        "password": "secret"
                    }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 1);
        assert!(matches!(result.items[0], VaultItem::Login(_)));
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
        assert_eq!(result.items.len(), 1);
        let VaultItem::Totp(entry) = &result.items[0] else {
            panic!("expected totp");
        };
        assert_eq!(entry.secret, "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn parse_vault_fixture_file() {
        let path = std::path::Path::new("tests/fixtures/bitwarden_vault_unencrypted.json");
        let result = import_from_file(path, None).expect("import");
        assert_eq!(result.items.len(), 3);
        assert_eq!(result.skipped, 0);
    }

    #[test]
    fn parse_secure_note_export() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 2,
                    "name": "Apple",
                    "notes": "KLTX-XNDK-HWRE-ZA3R"
                },
                {
                    "type": 1,
                    "name": "Login",
                    "login": { "username": "a", "password": "b" }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 2);
        assert_eq!(result.skipped, 0);
        let VaultItem::SecureNote(note) = &result.items[0] else {
            panic!("expected secure note first after sort");
        };
        assert_eq!(note.name, "Apple");
        assert_eq!(note.notes, "KLTX-XNDK-HWRE-ZA3R");
    }

    #[test]
    fn skips_non_login_types() {
        let json = r#"{
            "encrypted": false,
            "items": [
                { "type": 2, "name": "Card" },
                {
                    "type": 1,
                    "name": "Login",
                    "login": { "username": "a", "password": "b" }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 1);
        assert_eq!(result.skipped, 1);
    }

    #[test]
    fn skips_empty_card_and_identity() {
        let json = r#"{
            "encrypted": false,
            "items": [
                { "type": 3, "name": "Card", "card": {} },
                { "type": 4, "name": "Identity", "identity": {} }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 0);
        assert_eq!(result.skipped, 2);
    }

    #[test]
    fn parse_card_and_identity_export() {
        let json = r#"{
            "encrypted": false,
            "items": [
                {
                    "type": 3,
                    "name": "Visa",
                    "card": {
                        "cardholderName": "Jane Doe",
                        "brand": "Visa",
                        "number": "4111111111111111",
                        "expMonth": "12",
                        "expYear": "2028",
                        "code": "123"
                    }
                },
                {
                    "type": 4,
                    "name": "Home",
                    "identity": {
                        "firstName": "Jane",
                        "lastName": "Doe",
                        "email": "jane@example.com"
                    }
                }
            ]
        }"#;

        let result = import_from_json(json, None).expect("import");
        assert_eq!(result.items.len(), 2);
        assert_eq!(result.skipped, 0);
        assert!(result.items.iter().any(|i| matches!(i, VaultItem::Card(_))));
        assert!(result.items.iter().any(|i| matches!(i, VaultItem::Identity(_))));
    }
}
