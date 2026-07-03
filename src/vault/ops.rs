use std::path::Path;

use super::{CardEntry, IdentityEntry, LoginEntry, SecureNoteEntry, TotpFields, Vault, VaultEntry, VaultItem};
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

pub struct SecureNoteInput<'a> {
    pub name: &'a str,
    pub notes: &'a str,
}

pub fn add_secure_note(
    vault_path: &Path,
    master_password: &str,
    input: SecureNoteInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if input.notes.trim().is_empty() {
        return Err(AppError::Import("notes are required".into()));
    }

    let note = SecureNoteEntry::new(input.name.trim(), input.notes);
    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_items(vec![VaultItem::SecureNote(note)]);
    if added == 0 {
        return Err(AppError::Import(
            "secure note with this name already exists".into(),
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

pub fn update_secure_note(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
    input: SecureNoteInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if input.notes.trim().is_empty() {
        return Err(AppError::Import("notes are required".into()));
    }

    let mut vault = super::load_vault(vault_path, master_password)?;
    let item = vault
        .items
        .iter_mut()
        .find(|i| i.id() == id)
        .ok_or_else(|| AppError::EntryNotFound(id.to_string()))?;

    let VaultItem::SecureNote(note) = item else {
        return Err(AppError::EntryNotFound(id.to_string()));
    };

    note.name = input.name.trim().to_string();
    note.notes = input.notes.to_string();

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

pub struct CardInput<'a> {
    pub name: &'a str,
    pub notes: &'a str,
    pub cardholder_name: &'a str,
    pub brand: &'a str,
    pub number: &'a str,
    pub exp_month: &'a str,
    pub exp_year: &'a str,
    pub code: &'a str,
}

fn apply_card_input(card: &mut CardEntry, input: CardInput<'_>) {
    card.name = input.name.trim().to_string();
    card.notes = input.notes.trim().to_string();
    card.cardholder_name = input.cardholder_name.trim().to_string();
    card.brand = input.brand.trim().to_string();
    card.number = input.number.trim().to_string();
    card.exp_month = input.exp_month.trim().to_string();
    card.exp_year = input.exp_year.trim().to_string();
    card.code = input.code.trim().to_string();
}

fn card_has_data(input: &CardInput<'_>) -> bool {
    !input.number.trim().is_empty()
        || !input.cardholder_name.trim().is_empty()
        || !input.code.trim().is_empty()
}

pub fn add_card(
    vault_path: &Path,
    master_password: &str,
    input: CardInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if !card_has_data(&input) {
        return Err(AppError::Import("card number or cardholder is required".into()));
    }

    let mut card = CardEntry {
        id: uuid::Uuid::new_v4(),
        name: String::new(),
        notes: String::new(),
        cardholder_name: String::new(),
        brand: String::new(),
        number: String::new(),
        exp_month: String::new(),
        exp_year: String::new(),
        code: String::new(),
    };
    apply_card_input(&mut card, input);

    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_items(vec![VaultItem::Card(card)]);
    if added == 0 {
        return Err(AppError::Import("card with this name and number already exists".into()));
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

pub fn update_card(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
    input: CardInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if !card_has_data(&input) {
        return Err(AppError::Import("card number or cardholder is required".into()));
    }

    let mut vault = super::load_vault(vault_path, master_password)?;
    let item = vault
        .items
        .iter_mut()
        .find(|i| i.id() == id)
        .ok_or_else(|| AppError::EntryNotFound(id.to_string()))?;

    let VaultItem::Card(card) = item else {
        return Err(AppError::EntryNotFound(id.to_string()));
    };

    apply_card_input(card, input);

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

pub struct IdentityInput<'a> {
    pub name: &'a str,
    pub notes: &'a str,
    pub title: &'a str,
    pub first_name: &'a str,
    pub middle_name: &'a str,
    pub last_name: &'a str,
    pub address1: &'a str,
    pub address2: &'a str,
    pub address3: &'a str,
    pub city: &'a str,
    pub state: &'a str,
    pub postal_code: &'a str,
    pub country: &'a str,
    pub company: &'a str,
    pub email: &'a str,
    pub phone: &'a str,
    pub ssn: &'a str,
    pub username: &'a str,
    pub passport_number: &'a str,
    pub license_number: &'a str,
}

fn apply_identity_input(identity: &mut IdentityEntry, input: IdentityInput<'_>) {
    identity.name = input.name.trim().to_string();
    identity.notes = input.notes.trim().to_string();
    identity.title = input.title.trim().to_string();
    identity.first_name = input.first_name.trim().to_string();
    identity.middle_name = input.middle_name.trim().to_string();
    identity.last_name = input.last_name.trim().to_string();
    identity.address1 = input.address1.trim().to_string();
    identity.address2 = input.address2.trim().to_string();
    identity.address3 = input.address3.trim().to_string();
    identity.city = input.city.trim().to_string();
    identity.state = input.state.trim().to_string();
    identity.postal_code = input.postal_code.trim().to_string();
    identity.country = input.country.trim().to_string();
    identity.company = input.company.trim().to_string();
    identity.email = input.email.trim().to_string();
    identity.phone = input.phone.trim().to_string();
    identity.ssn = input.ssn.trim().to_string();
    identity.username = input.username.trim().to_string();
    identity.passport_number = input.passport_number.trim().to_string();
    identity.license_number = input.license_number.trim().to_string();
}

fn identity_has_data(input: &IdentityInput<'_>) -> bool {
    [
        input.first_name,
        input.last_name,
        input.email,
        input.phone,
        input.username,
        input.ssn,
        input.address1,
        input.company,
    ]
    .iter()
    .any(|v| !v.trim().is_empty())
}

pub fn add_identity(
    vault_path: &Path,
    master_password: &str,
    input: IdentityInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if !identity_has_data(&input) {
        return Err(AppError::Import("at least one identity field is required".into()));
    }

    let mut identity = IdentityEntry {
        id: uuid::Uuid::new_v4(),
        name: String::new(),
        notes: String::new(),
        title: String::new(),
        first_name: String::new(),
        middle_name: String::new(),
        last_name: String::new(),
        address1: String::new(),
        address2: String::new(),
        address3: String::new(),
        city: String::new(),
        state: String::new(),
        postal_code: String::new(),
        country: String::new(),
        company: String::new(),
        email: String::new(),
        phone: String::new(),
        ssn: String::new(),
        username: String::new(),
        passport_number: String::new(),
        license_number: String::new(),
    };
    apply_identity_input(&mut identity, input);

    let mut vault = super::load_vault(vault_path, master_password)?;
    let added = vault.merge_items(vec![VaultItem::Identity(identity)]);
    if added == 0 {
        return Err(AppError::Import("identity with this name already exists".into()));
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

pub fn update_identity(
    vault_path: &Path,
    master_password: &str,
    id: uuid::Uuid,
    input: IdentityInput<'_>,
) -> AppResult<VaultChange> {
    if input.name.trim().is_empty() {
        return Err(AppError::Import("name is required".into()));
    }
    if !identity_has_data(&input) {
        return Err(AppError::Import("at least one identity field is required".into()));
    }

    let mut vault = super::load_vault(vault_path, master_password)?;
    let item = vault
        .items
        .iter_mut()
        .find(|i| i.id() == id)
        .ok_or_else(|| AppError::EntryNotFound(id.to_string()))?;

    let VaultItem::Identity(identity) = item else {
        return Err(AppError::EntryNotFound(id.to_string()));
    };

    apply_identity_input(identity, input);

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

pub fn remove_secure_note(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_secure_note_by_query(query)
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

pub fn remove_card(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_card_by_query(query)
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

pub fn remove_identity(
    vault_path: &Path,
    master_password: &str,
    query: &str,
) -> AppResult<VaultChange> {
    let mut vault = super::load_vault(vault_path, master_password)?;
    let id = vault
        .find_identity_by_query(query)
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
