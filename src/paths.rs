use std::path::{Path, PathBuf};

use crate::error::{AppError, AppResult};

/// Resolve portable paths relative to the executable location.
/// Layout: `{app_root}/bin/otp-{platform}` with vault at `{app_root}/vault/vault.enc`
pub struct AppPaths {
    pub app_root: PathBuf,
    pub vault_path: PathBuf,
}

impl AppPaths {
    pub fn resolve() -> AppResult<Self> {
        let exe = std::env::current_exe()?;
        let exe_dir = exe
            .parent()
            .ok_or_else(|| AppError::Crypto("cannot resolve executable directory".into()))?;

        // Binary lives in `bin/`; app root is parent of `bin/`.
        let app_root = if exe_dir.file_name().and_then(|n| n.to_str()) == Some("bin") {
            exe_dir.parent().unwrap_or(exe_dir).to_path_buf()
        } else {
            exe_dir.to_path_buf()
        };

        let vault_dir = app_root.join("vault");
        let vault_path = vault_dir.join("vault.enc");

        Ok(Self {
            app_root,
            vault_path,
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
            .ok_or_else(|| AppError::Crypto("invalid vault path".into()))?;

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
    fn resolve_paths_from_exe() {
        let paths = AppPaths::resolve().expect("paths");
        assert!(paths.app_root.is_absolute() || !paths.app_root.as_os_str().is_empty());
        assert_eq!(paths.vault_path.file_name().unwrap(), "vault.enc");
    }
}
