use std::path::Path;

use super::{LoginEntry, TotpFields, Vault, VaultEntry, VaultItem};
use crate::error::{AppError, AppResult};
use crate::import::bitwarden;
use crate::totp;

#[derive(Debug, Clone)]
pub struct VaultChange {
    pub vault: Vault,
    pub added: usize,
    pub skipped: usize,
    pub removed: usize,
    pub total: usize,
}

pub fn init_vault(path: &Path, password: &str, confirm: &str) -> AppResult<()> {
    super::validate_new_master_password(password, confirm)?;
    if path.exists() {
        return Err(AppError::VaultExists(path.display().to_string()));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    super::create_vault_file(path, password, &Vault::new())
}

pub fn import_bitwarden(
    vault_path: &Path,
    file: &Path,
    export_password: Option<&str>,
    master_password: &str,
) -> AppResult<VaultChange> {
    if !vault_path.exists() {
        return Err(AppError::VaultNotFound(
            "vault not found; run `otp init` first".into(),
        ));
    }

    let import_result = bitwarden::import_from_file(file, export_password)?;
    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_items(import_result.items);
    let total = vault.total_count();
    let skipped = import_result.skipped;
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added,
        skipped,
        removed: 0,
        total,
    })
}

pub fn add_entry(
    vault_path: &Path,
    master_password: &str,
    name: &str,
    issuer: &str,
    secret: &str,
) -> AppResult<VaultChange> {
    if name.trim().is_empty() || secret.trim().is_empty() {
        return Err(AppError::Import("name and secret are required".into()));
    }

    let entry = if secret.trim().to_lowercase().starts_with("otpauth://") {
        bitwarden::parse_totp_for_import(secret.trim(), name)?
    } else {
        VaultEntry::new(
            name.trim(),
            issuer.trim(),
            &totp::normalize_base32_secret(secret.trim()),
        )
    };

    totp::generate_code(&entry)?;

    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_totp_entries(vec![entry]);
    if added == 0 {
        return Err(AppError::Import(
            "entry with this name and issuer already exists".into(),
        ));
    }
    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added,
        skipped: 0,
        removed: 0,
        total,
    })
}

pub struct LoginInput<'a> {
    pub name: &'a str,
    pub username: &'a str,
    pub password: &'a str,
    pub url: &'a str,
    pub notes: &'a str,
    pub totp_secret: Option<&'a str>,
}

pub fn add_login(
    vault_path: &Path,
    master_password: &str,
    input: LoginInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }

    let mut login = LoginEntry::new(
        input.name.trim(),
        input.username.trim(),
        input.password,
    );
    login.url = input.url.trim().to_string();
    login.notes = input.notes.trim().to_string();

    if let Some(secret) = input.totp_secret.filter(|s| !s.trim().is_empty()) {
        login.totp = Some(parse_login_totp(secret.trim(), input.name.trim())?);
    }

    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_items(vec![VaultItem::Login(login)]);
    if added == 0 {
        return Err(AppError::Import(
            "login with this name and username already exists".into(),
        ));
    }
    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added,
        skipped: 0,
        removed: 0,
        total,
    })
}

pub fn update_entry(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
    name: &str,
    issuer: &str,
    secret: &str,
) -> AppResult<VaultChange> {
    if name.trim().is_empty() || secret.trim().is_empty() {
        return Err(AppError::Import("name and secret are required".into()));
    }

    let mut vault = super::load_vault(vault_path, master_password)?;

    let item = vault
        .items
        .iter_mut()
        .find(|i| i.id() == id)
        .ok_or_else(|| AppError::EntryNotFound(id.to_string()))?;

    let VaultItem::Totp(entry) = item else {
        return Err(AppError::EntryNotFound(id.to_string()));
    };

    let updated = if secret.trim().to_lowercase().starts_with("otpauth://") {
        bitwarden::parse_totp_for_import(secret.trim(), name)?
    } else {
        VaultEntry::new(
            name.trim(),
            issuer.trim(),
            &totp::normalize_base32_secret(secret.trim()),
        )
    };

    totp::generate_code(&updated)?;

    entry.name = updated.name.clone();
    entry.issuer = updated.issuer.clone();
    entry.secret = updated.secret.clone();
    entry.algorithm = updated.algorithm;
    entry.digits = updated.digits;
    entry.period = updated.period;

    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added: 0,
        skipped: 0,
        removed: 0,
        total,
    })
}

pub fn update_login(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
    input: LoginInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }

    let mut vault = super::load_vault(vault_path, master_password)?;

    let item = vault
        .items
        .iter_mut()
        .find(|i| i.id() == id)
        .ok_or_else(|| AppError::EntryNotFound(id.to_string()))?;

    let VaultItem::Login(login) = item else {
        return Err(AppError::EntryNotFound(id.to_string()));
    };

    login.name = input.name.trim().to_string();
    login.username = input.username.trim().to_string();
    login.password = input.password.to_string();
    login.url = input.url.trim().to_string();
    login.notes = input.notes.trim().to_string();
    login.totp = match input.totp_secret.filter(|s| !s.trim().is_empty()) {
        Some(secret) => Some(parse_login_totp(secret.trim(), input.name.trim())?),
        None => None,
    };

    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added: 0,
        skipped: 0,
        removed: 0,
        total,
    })
}

fn parse_login_totp(secret: &str, name: &str) -> AppResult<TotpFields> {
    let entry = bitwarden::parse_totp_for_import(secret, name)?;
    totp::generate_code(&entry)?;
    Ok(TotpFields {
        secret: entry.secret.clone(),
        algorithm: entry.algorithm,
        digits: entry.digits,
        period: entry.period,
    })
}

pub fn remove_entry(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_totp_by_query(query)
        .ok_or_else(|| AppError::EntryNotFound(query.to_string()))?
        .id;

    if !vault.remove_by_id(id) {
        return Err(AppError::EntryNotFound(query.to_string()));
    }

    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added: 0,
        skipped: 0,
        removed: 1,
        total,
    })
}

pub fn remove_login(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_login_by_query(query)
        .ok_or_else(|| AppError::EntryNotFound(query.to_string()))?
        .id;

    if !vault.remove_by_id(id) {
        return Err(AppError::EntryNotFound(query.to_string()));
    }

    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added: 0,
        skipped: 0,
        removed: 1,
        total,
    })
}

pub fn remove_entry_by_id(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
) -> AppResult<VaultChange> {
    remove_item_by_id(vault_path, master_password, id)
}

pub fn remove_item_by_id(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;

    if !vault.remove_by_id(id) {
        return Err(AppError::EntryNotFound(id.to_string()));
    }

    let total = vault.total_count();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added: 0,
        skipped: 0,
        removed: 1,
        total,
    })
}

pub fn change_master_password_confirmed(
    path: &Path,
    current_password: &str,
    new_password: &str,
    confirm: &str,
) -> AppResult<()> {
    super::validate_new_master_password(new_password, confirm)?;
    super::change_master_password(path, current_password, new_password)
}
