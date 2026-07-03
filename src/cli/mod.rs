use std::io::{self, IsTerminal, Write};
use std::path::PathBuf;

use clap::{Parser, Subcommand};

use crate::error::{AppError, AppResult};
use crate::paths::AppPaths;
use crate::totp;
use crate::vault::{self, LoginInput, VaultChange};

#[derive(Parser)]
#[command(
    name = "otp",
    about = "Portable USB password manager and TOTP authenticator",
    disable_version_flag = true
)]
pub struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,

    #[arg(long, global = true, help = "Override vault file path")]
    vault_path: Option<PathBuf>,
}

#[derive(Subcommand)]
enum Commands {
    /// Create a new encrypted vault
    Init {
        #[arg(short, long, help = "Master password (prompted if omitted)")]
        password: Option<String>,
        #[arg(long, help = "Confirm master password (required with --password)")]
        confirm_password: Option<String>,
    },
    /// Unlock vault and print entry count
    Unlock {
        #[arg(short, long)]
        password: Option<String>,
    },
    /// List standalone authenticator OTP accounts
    List {
        #[arg(short, long)]
        password: Option<String>,
    },
    /// List password logins (no passwords printed)
    ListLogins {
        #[arg(short, long)]
        password: Option<String>,
    },
    /// List secure notes (no note body printed)
    ListNotes {
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Print current TOTP code for a standalone authenticator account
    Code {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Copy current TOTP code to clipboard
    Copy {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Add a password login
    AddLogin {
        #[arg(help = "Site or account name")]
        name: String,
        #[arg(short = 'u', long, help = "Username")]
        username: Option<String>,
        #[arg(short, long, help = "Password (prompted if omitted)")]
        password: Option<String>,
        #[arg(long, help = "URL")]
        url: Option<String>,
        #[arg(long, help = "Notes")]
        notes: Option<String>,
        #[arg(long, help = "TOTP secret (base32 or otpauth://)")]
        totp_secret: Option<String>,
        #[arg(short, long, help = "Vault master password")]
        master_password: Option<String>,
    },
    /// Print password for a login
    GetPassword {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Copy password to clipboard
    CopyPassword {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Copy username to clipboard
    CopyUsername {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Copy secure note body to clipboard
    CopyNote {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Import entries from a Bitwarden JSON export
    Import {
        #[command(subcommand)]
        source: ImportCommands,
    },
    /// Change the vault master password
    ChangePassword {
        #[arg(short, long, help = "Current master password")]
        password: Option<String>,
        #[arg(long, help = "New master password")]
        new_password: Option<String>,
        #[arg(long, help = "Confirm new master password")]
        confirm_new_password: Option<String>,
    },
    /// Remove a standalone authenticator OTP account
    Remove {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Remove a password login
    RemoveLogin {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
    /// Remove a secure note
    RemoveNote {
        name: String,
        #[arg(short, long)]
        password: Option<String>,
    },
}

#[derive(Subcommand)]
enum ImportCommands {
    /// Import from Bitwarden vault or Authenticator JSON export
    Bitwarden {
        file: PathBuf,
        #[arg(short, long, help = "Bitwarden export password (for encrypted exports)")]
        export_password: Option<String>,
        #[arg(short, long, help = "Vault master password")]
        password: Option<String>,
    },
}

pub fn run(args: Vec<String>) -> AppResult<()> {
    let cli = Cli::parse_from(std::iter::once("otp".into()).chain(args));

    match cli.command {
        None => Err(AppError::Validation("no CLI command specified".into())),
        Some(Commands::Init {
            password,
            confirm_password,
        }) => cmd_init(cli.vault_path, password, confirm_password),
        Some(Commands::Unlock { password }) => cmd_unlock(cli.vault_path, password),
        Some(Commands::List { password }) => cmd_list(cli.vault_path, password),
        Some(Commands::ListLogins { password }) => cmd_list_logins(cli.vault_path, password),
        Some(Commands::ListNotes { password }) => cmd_list_notes(cli.vault_path, password),
        Some(Commands::Code { name, password }) => cmd_code(cli.vault_path, password, &name),
        Some(Commands::Copy { name, password }) => cmd_copy(cli.vault_path, password, &name),
        Some(Commands::AddLogin {
            name,
            username,
            password,
            url,
            notes,
            totp_secret,
            master_password,
        }) => cmd_add_login(
            cli.vault_path,
            master_password,
            &name,
            username,
            password,
            url,
            notes,
            totp_secret,
        ),
        Some(Commands::GetPassword { name, password }) => {
            cmd_get_password(cli.vault_path, password, &name)
        }
        Some(Commands::CopyPassword { name, password }) => {
            cmd_copy_password(cli.vault_path, password, &name)
        }
        Some(Commands::CopyUsername { name, password }) => {
            cmd_copy_username(cli.vault_path, password, &name)
        }
        Some(Commands::CopyNote { name, password }) => {
            cmd_copy_note(cli.vault_path, password, &name)
        }
        Some(Commands::Import { source }) => match source {
            ImportCommands::Bitwarden {
                file,
                export_password,
                password,
            } => cmd_import_bitwarden(cli.vault_path, file, export_password, password),
        },
        Some(Commands::ChangePassword {
            password,
            new_password,
            confirm_new_password,
        }) => cmd_change_password(
            cli.vault_path,
            password,
            new_password,
            confirm_new_password,
        ),
        Some(Commands::Remove { name, password }) => {
            cmd_remove(cli.vault_path, password, &name)
        }
        Some(Commands::RemoveLogin { name, password }) => {
            cmd_remove_login(cli.vault_path, password, &name)
        }
        Some(Commands::RemoveNote { name, password }) => {
            cmd_remove_note(cli.vault_path, password, &name)
        }
    }
}

fn cmd_init(
    vault_path: Option<PathBuf>,
    password: Option<String>,
    confirm_password: Option<String>,
) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    paths.ensure_vault_dir()?;

    let password = read_password("New master password", password)?;
    let confirm = match confirm_password {
        Some(value) => value,
        None if !io::stdin().is_terminal() => password.clone(),
        None => read_password("Confirm master password", None)?,
    };

    vault::init_vault(&paths.vault_path, &password, &confirm)?;
    println!("Vault created at {}", paths.vault_path.display());
    Ok(())
}

fn cmd_unlock(vault_path: Option<PathBuf>, password: Option<String>) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    println!(
        "Unlocked. {} passwords, {} authenticator entries.",
        vault.login_count(),
        vault.totp_count()
    );
    Ok(())
}

fn cmd_list(vault_path: Option<PathBuf>, password: Option<String>) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;

    if vault.totp_count() == 0 {
        println!("No authenticator entries.");
        return Ok(());
    }

    for entry in vault.totp_entries() {
        let code = totp::generate_code(entry)?;
        println!(
            "{:<40} {} ({}s)",
            entry.display_name(),
            code.code,
            code.remaining_seconds
        );
    }
    Ok(())
}

fn cmd_list_logins(vault_path: Option<PathBuf>, password: Option<String>) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;

    if vault.login_count() == 0 {
        println!("No logins.");
        return Ok(());
    }

    for login in vault.logins() {
        let totp_marker = if login.totp.is_some() { " [TOTP]" } else { "" };
        println!(
            "{:<30} {:<30} {}{}",
            login.name,
            login.username,
            login.url,
            totp_marker
        );
    }
    Ok(())
}

fn cmd_list_notes(vault_path: Option<PathBuf>, password: Option<String>) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;

    if vault.secure_note_count() == 0 {
        println!("No secure notes.");
        return Ok(());
    }

    for note in vault.secure_notes() {
        println!("{:<40} ({} chars)", note.name, note.notes.len());
    }
    Ok(())
}

fn cmd_copy_note(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let note = vault
        .find_secure_note_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;

    copy_to_clipboard(&note.notes)?;
    println!("Copied note for {}", note.name);
    Ok(())
}

fn cmd_code(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let entry = vault
        .find_totp_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;
    let code = totp::generate_code(entry)?;
    println!("{}", code.code);
    Ok(())
}

fn cmd_copy(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let entry = vault
        .find_totp_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;
    let code = totp::generate_code(entry)?;

    copy_to_clipboard(&code.code)?;
    println!("Copied {} for {}", code.code, entry.display_name());
    Ok(())
}

fn cmd_add_login(
    vault_path: Option<PathBuf>,
    master_password: Option<String>,
    name: &str,
    username: Option<String>,
    password: Option<String>,
    url: Option<String>,
    notes: Option<String>,
    totp_secret: Option<String>,
) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    if !paths.vault_path.exists() {
        return Err(AppError::VaultNotFound(paths.vault_path.display().to_string()));
    }

    let master = read_password("Master password", master_password)?;
    let login_password = match password {
        Some(value) => value,
        None if !io::stdin().is_terminal() => String::new(),
        None => read_password("Login password", None)?,
    };

    let input = LoginInput {
        name,
        username: username.as_deref().unwrap_or(""),
        password: &login_password,
        url: url.as_deref().unwrap_or(""),
        notes: notes.as_deref().unwrap_or(""),
        totp_secret: totp_secret.as_deref(),
    };

    let VaultChange { added, total, .. } =
        vault::add_login(&paths.vault_path, &master, input)?;

    if added == 0 {
        return Err(AppError::Import(
            "login with this name and username already exists".into(),
        ));
    }

    println!("Added login. {total} entries total.");
    Ok(())
}

fn cmd_get_password(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let login = vault
        .find_login_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;
    println!("{}", login.password);
    Ok(())
}

fn cmd_copy_password(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let login = vault
        .find_login_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;
    copy_to_clipboard(&login.password)?;
    println!("Copied password for {}", login.name);
    Ok(())
}

fn cmd_copy_username(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    let password = read_password("Master password", password)?;
    let vault = vault::load_vault(&paths.vault_path, &password)?;
    let login = vault
        .find_login_by_query(name)
        .ok_or_else(|| AppError::EntryNotFound(name.to_string()))?;
    copy_to_clipboard(&login.username)?;
    println!("Copied username for {}", login.name);
    Ok(())
}

fn cmd_import_bitwarden(
    vault_path: Option<PathBuf>,
    file: PathBuf,
    export_password: Option<String>,
    password: Option<String>,
) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    paths.ensure_vault_dir()?;

    let export_pw = if export_password.is_none() {
        read_optional_password("Bitwarden export password (leave empty if unencrypted)")?
    } else {
        export_password
    };

    let master = read_password("Master password", password)?;
    let VaultChange {
        added,
        skipped,
        removed: _,
        total,
        ..
    } = vault::import_bitwarden(
        &paths.vault_path,
        &file,
        export_pw.as_deref(),
        &master,
    )?;

    println!("Imported {added} entries ({skipped} skipped, {total} total).");
    Ok(())
}

fn cmd_change_password(
    vault_path: Option<PathBuf>,
    password: Option<String>,
    new_password: Option<String>,
    confirm_new_password: Option<String>,
) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    if !paths.vault_path.exists() {
        return Err(AppError::VaultNotFound(paths.vault_path.display().to_string()));
    }

    let current = read_password("Current master password", password)?;
    let new_password = read_password("New master password", new_password)?;
    let confirm = match confirm_new_password {
        Some(value) => value,
        None if !io::stdin().is_terminal() => new_password.clone(),
        None => read_password("Confirm new master password", None)?,
    };

    vault::change_master_password_confirmed(
        &paths.vault_path,
        &current,
        &new_password,
        &confirm,
    )?;
    println!("Master password changed.");
    Ok(())
}

fn cmd_remove(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    if !paths.vault_path.exists() {
        return Err(AppError::VaultNotFound(paths.vault_path.display().to_string()));
    }

    let master = read_password("Master password", password)?;
    let VaultChange { removed, total, .. } =
        vault::remove_entry(&paths.vault_path, &master, name)?;

    if removed == 0 {
        return Err(AppError::EntryNotFound(name.to_string()));
    }

    println!("Removed {name}. {total} entries remaining.");
    Ok(())
}

fn cmd_remove_login(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    if !paths.vault_path.exists() {
        return Err(AppError::VaultNotFound(paths.vault_path.display().to_string()));
    }

    let master = read_password("Master password", password)?;
    let VaultChange { removed, total, .. } =
        vault::remove_login(&paths.vault_path, &master, name)?;

    if removed == 0 {
        return Err(AppError::EntryNotFound(name.to_string()));
    }

    println!("Removed {name}. {total} entries remaining.");
    Ok(())
}

fn cmd_remove_note(vault_path: Option<PathBuf>, password: Option<String>, name: &str) -> AppResult<()> {
    let paths = AppPaths::with_vault_override(vault_path)?;
    if !paths.vault_path.exists() {
        return Err(AppError::VaultNotFound(paths.vault_path.display().to_string()));
    }

    let master = read_password("Master password", password)?;
    let VaultChange { removed, total, .. } =
        vault::remove_secure_note(&paths.vault_path, &master, name)?;

    if removed == 0 {
        return Err(AppError::EntryNotFound(name.to_string()));
    }

    println!("Removed {name}. {total} entries remaining.");
    Ok(())
}

fn copy_to_clipboard(text: &str) -> AppResult<()> {
    let mut clipboard = arboard::Clipboard::new()
        .map_err(|e| AppError::Clipboard(e.to_string()))?;
    clipboard
        .set_text(text)
        .map_err(|e| AppError::Clipboard(e.to_string()))?;
    Ok(())
}

fn read_password(prompt: &str, provided: Option<String>) -> AppResult<String> {
    if let Some(pw) = provided {
        return Ok(pw);
    }

    if io::stdin().is_terminal() {
        let pw = rpassword::prompt_password(format!("{prompt}: "))
            .map_err(|e| AppError::Validation(e.to_string()))?;
        Ok(pw)
    } else {
        print!("{prompt}: ");
        io::stdout().flush()?;
        let mut buf = String::new();
        io::stdin().read_line(&mut buf)?;
        Ok(buf.trim_end_matches('\n').to_string())
    }
}

fn read_optional_password(prompt: &str) -> AppResult<Option<String>> {
    if !io::stdin().is_terminal() {
        return Ok(None);
    }
    let pw = rpassword::prompt_password(format!("{prompt}: "))
        .map_err(|e| AppError::Validation(e.to_string()))?;
    if pw.is_empty() {
        Ok(None)
    } else {
        Ok(Some(pw))
    }
}
