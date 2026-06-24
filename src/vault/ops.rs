use std::path::Path;

use super::{Vault, VaultEntry};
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
    let added = vault.merge_entries(import_result.entries);
    let total = vault.entries.len();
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
    let added = vault.merge_entries(vec![entry]);
    if added == 0 {
        return Err(AppError::Import(
            "entry with this name and issuer already exists".into(),
        ));
    }
    let total = vault.entries.len();
    super::save_vault(vault_path, master_password, &vault)?;

    Ok(VaultChange {
        vault,
        added,
        skipped: 0,
        removed: 0,
        total,
    })
}

pub fn remove_entry(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_by_query(query)
        .ok_or_else(|| AppError::EntryNotFound(query.to_string()))?
        .id;

    if !vault.remove_by_id(id) {
        return Err(AppError::EntryNotFound(query.to_string()));
    }

    let total = vault.entries.len();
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
    let mut vault = super::load_vault(vault_path, master_password)?;

    if !vault.remove_by_id(id) {
        return Err(AppError::EntryNotFound(id.to_string()));
    }

    let total = vault.entries.len();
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
