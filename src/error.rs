use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("vault not found at {0}")]
    VaultNotFound(String),

    #[error("vault already exists at {0}")]
    VaultExists(String),

    #[error("invalid master password")]
    InvalidPassword,

    #[error("entry not found: {0}")]
    EntryNotFound(String),

    #[error("vault directory is not writable: {0}")]
    VaultDirNotWritable(String),

    #[error("import error: {0}")]
    Import(String),

    #[error("clipboard error: {0}")]
    Clipboard(String),

    #[error("{0}")]
    Validation(String),

    #[error("{0}")]
    Path(String),

    #[error("{0}")]
    Gui(String),

    #[error("{0}")]
    Io(#[from] std::io::Error),

    #[error("{0}")]
    Json(#[from] serde_json::Error),

    #[error("{0}")]
    Crypto(String),
}

pub type AppResult<T> = Result<T, AppError>;
