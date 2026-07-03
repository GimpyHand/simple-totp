use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Portable paths relative to the executable.
/// Layout: `{package_root}/usb-otp` with vault at `{package_root}/vault/vault.enc`.
/// The binary may live at package root (`usb-otp`) or in `bin/`.
pub struct AppPaths {
    pub vault_path: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> AppResult<Self> {
        let exe = std::env::current_exe()?;
        let exe_dir = exe
            .parent()
            .ok_or_else(|| AppError::Path("cannot resolve executable directory".into()))?;

        let package_root = if exe_dir.file_name().and_then(|n| n.to_str()) == Some("bin") {
            exe_dir.parent().unwrap_or(exe_dir).to_path_buf()
        } else {
            exe_dir.to_path_buf()
        };

        Ok(Self {
            vault_path: package_root.join("vault").join("vault.enc"),
        })
    }

    pub fn with_vault_override(vault_path: Option<PathBuf>) -> AppResult<Self> {
        let mut paths = Self::resolve()?;
        if let Some(path) = vault_path {
            paths.vault_path = path;
        }
        Ok(paths)
    }

    pub fn ensure_vault_dir(&self) -> AppResult<()> {
        let vault_dir = self
            .vault_path
            .parent()
            .ok_or_else(|| AppError::Path("invalid vault path".into()))?;

        if !vault_dir.exists() {
            std::fs::create_dir_all(vault_dir)?;
        }

        if !is_writable_dir(vault_dir) {
            return Err(AppError::VaultDirNotWritable(
                vault_dir.display().to_string(),
            ));
        }

        Ok(())
    }
}

fn is_writable_dir(path: &Path) -> bool {
    path.metadata()
        .map(|m| !m.permissions().readonly())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_vault_path_from_exe() {
        let paths = AppPaths::resolve().expect("paths");
        assert_eq!(paths.vault_path.file_name().unwrap(), "vault.enc");
        assert_eq!(
            paths.vault_path.parent().and_then(|p| p.file_name()),
            Some(std::ffi::OsStr::new("vault"))
        );
    }
}
