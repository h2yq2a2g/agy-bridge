//! Domain error types for `agy-bridge`.

use thiserror::Error;

/// Errors produced by `agy-bridge` configuration, storage, and proxy layers.
#[derive(Debug, Error)]
pub enum BridgeError {
    /// Configuration failed validation.
    #[error("invalid configuration: {0}")]
    InvalidConfig(String),

    /// Secret encryption or decryption failed.
    #[error("vault error: {0}")]
    Vault(String),

    /// Filesystem I/O failure.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    /// JSON serialization or parsing error.
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    /// HTTP client or upstream error.
    #[error("upstream error: {0}")]
    Upstream(String),

    /// Antigravity installation lookup or launch error.
    #[error("antigravity error: {0}")]
    Antigravity(String),
}

/// Convenience result alias for crate modules.
pub type Result<T> = std::result::Result<T, BridgeError>;
