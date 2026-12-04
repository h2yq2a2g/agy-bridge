//! Configuration schema, validation, and atomic persistence.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::{BridgeError, Result};
use crate::vault::Vault;

/// Default local proxy listen port.
pub const DEFAULT_PORT: u16 = 24190;

/// Global routing mode switch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MasterMode {
    /// Apply configured Remote / Account switches per rule and advertise custom models.
    #[default]
    Remote,
    /// Bypass all intercept rules and send native requests directly to the logged-in Google account.
    Account,
}

/// Destination for a single intercept rule or category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RouteTarget {
    /// Route through the configured remote Gemini endpoint (e.g. CLIProxyAPI).
    #[default]
    Remote,
    /// Use the logged-in Antigravity Google account quota directly.
    Account,
}

/// Native Antigravity role opt-in for Orchestrator and Executor dropdowns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NativeRole {
    Orchestrator,
    Executor,
}

/// Upstream Gemini-compatible authentication header style.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthStyle {
    /// Standard Gemini `x-goog-api-key` header (supported by CLIProxyAPI and Gemini API).
    #[default]
    GoogApiKey,
    /// `Authorization: Bearer <key>` header.
    Bearer,
}

/// Server listening settings.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub upstream_timeout_sec: u64,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_owned(),
            port: DEFAULT_PORT,
            upstream_timeout_sec: 180,
        }
    }
}

/// A remote Gemini-compatible upstream (such as CLIProxyAPI or Google Gemini API).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteConfig {
    pub id: String,
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Base URL ending in `/v1beta` (e.g. `http://127.0.0.1:8317/v1beta`).
    pub base_url: String,
    #[serde(default)]
    pub auth_style: AuthStyle,
    /// Encrypted at rest (`enc:v1:...`), decrypted in memory, masked in public API responses.
    #[serde(default)]
    pub api_key: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom_headers: BTreeMap<String, String>,
}

/// A custom model exposed in Antigravity's native picker and/or used as an intercept target.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CustomModelConfig {
    /// Stable local identifier (e.g. `cpa/claude-opus-5-5-high`).
    pub id: String,
    /// Remote ID referencing [`RemoteConfig::id`].
    pub remote_id: String,
    /// Exact model ID sent to the remote `/v1beta/models/<upstream_model>:streamGenerateContent`.
    pub upstream_model: String,
    /// Label displayed in Antigravity's picker.
    pub display_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Whether this model is advertised in Antigravity's native model picker.
    #[serde(default = "default_true")]
    pub show_in_picker: bool,
    /// Optional explicit group key for `groupedModels` submenu; auto-derived from effort suffix when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort_group: Option<String>,
    /// Native Orchestrator / Executor dropdown roles.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub native_roles: Vec<NativeRole>,
    /// Fallback model IDs (referencing [`CustomModelConfig::id`]) tried on 429/5xx/network errors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fallback_models: Vec<String>,
    #[serde(default = "default_context_window")]
    pub context_window: u32,
    #[serde(default = "default_max_output")]
    pub max_output_tokens: u32,
    #[serde(default = "default_true")]
    pub supports_images: bool,
    #[serde(default = "default_true")]
    pub supports_thinking: bool,
}

/// Kind of native Antigravity traffic matched by an intercept rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RuleKind {
    /// Matches a native model name by exact match or `*` wildcard (e.g. `claude-opus-5-5*`, `*flash*`, `*`).
    #[default]
    ModelPattern,
    /// Matches requests carrying `requestType: "web_search"` or a `googleSearch` tool declaration.
    WebSearch,
}

/// Intercept rule with an instant `Account` ↔ `Remote` switch.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InterceptRule {
    pub id: String,
    pub label: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub kind: RuleKind,
    /// Exact model ID or `*` glob pattern (ignored when `kind == RuleKind::WebSearch`).
    #[serde(default)]
    pub pattern: String,
    /// Instant switch: route to `Remote` or leave on logged-in `Account` quota.
    #[serde(default)]
    pub target: RouteTarget,
    /// Target [`CustomModelConfig::id`] used when `target == RouteTarget::Remote`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_model_id: Option<String>,
}

/// Custom desktop background image overlay injected into Antigravity via loopback CDP.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WallpaperConfig {
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    pub opacity: u8,
    pub blur_px: u8,
}

impl Default for WallpaperConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            filename: None,
            opacity: default_wallpaper_opacity(),
            blur_px: 0,
        }
    }
}

/// Root configuration stored in `config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BridgeConfig {
    pub schema_version: u32,
    pub server: ServerConfig,
    pub master_mode: MasterMode,
    /// Automatically map any native Antigravity model ID 1:1 to a matching enabled remote model.
    #[serde(default = "default_true")]
    pub auto_map_native: bool,
    /// Hide background/internal models (`*flash-lite*`, `tab_*`, `*-sonar`, etc.) from the native picker.
    #[serde(default = "default_true")]
    pub hide_background_in_picker: bool,
    /// Hide remote models from the picker when they duplicate a native catalog model that auto-maps to them.
    #[serde(default = "default_true")]
    pub hide_mapped_duplicates_in_picker: bool,
    /// Group custom effort variants (`-low/-medium/-high/-xhigh/-max`) into native `groupedModels` submenus.
    pub group_thinking_levels: bool,
    /// Optional explicit path to Antigravity Desktop installation or `resources` directory.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antigravity_resources: Option<String>,
    #[serde(default)]
    pub wallpaper: WallpaperConfig,
    pub remotes: Vec<RemoteConfig>,
    pub models: Vec<CustomModelConfig>,
    pub rules: Vec<InterceptRule>,
}

impl Default for BridgeConfig {
    fn default() -> Self {
        Self {
            schema_version: 1,
            server: ServerConfig::default(),
            master_mode: MasterMode::Remote,
            auto_map_native: true,
            hide_background_in_picker: true,
            hide_mapped_duplicates_in_picker: true,
            group_thinking_levels: true,
            antigravity_resources: None,
            wallpaper: WallpaperConfig::default(),
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CLIProxyAPI (Local)".to_owned(),
                enabled: true,
                base_url: "http://127.0.0.1:8317/v1beta".to_owned(),
                auth_style: AuthStyle::GoogApiKey,
                api_key: String::new(),
                custom_headers: BTreeMap::new(),
            }],
            models: Vec::new(),
            rules: vec![
                InterceptRule {
                    id: "rule-background-flash".to_owned(),
                    label: "Background fallback (*flash*, tab_*)".to_owned(),
                    enabled: false,
                    kind: RuleKind::ModelPattern,
                    pattern: "*flash*, tab_*".to_owned(),
                    target: RouteTarget::Account,
                    target_model_id: None,
                },
                InterceptRule {
                    id: "rule-web-search".to_owned(),
                    label: "Web Search (Grounding)".to_owned(),
                    enabled: false,
                    kind: RuleKind::WebSearch,
                    pattern: String::new(),
                    target: RouteTarget::Account,
                    target_model_id: None,
                },
                InterceptRule {
                    id: "rule-catch-all".to_owned(),
                    label: "All other native models (*)".to_owned(),
                    enabled: false,
                    kind: RuleKind::ModelPattern,
                    pattern: "*".to_owned(),
                    target: RouteTarget::Account,
                    target_model_id: None,
                },
            ],
        }
    }
}

impl BridgeConfig {
    /// Validate invariants before persisting or activating a configuration.
    ///
    /// # Errors
    /// Returns [`BridgeError::InvalidConfig`] when a URL, port, or reference is malformed.
    pub fn validate(&self) -> Result<()> {
        if self.server.port == 0 {
            return Err(BridgeError::InvalidConfig("server port must be >= 1".to_owned()));
        }
        if !matches!(self.server.host.as_str(), "127.0.0.1" | "localhost" | "::1") {
            return Err(BridgeError::InvalidConfig(
                "server host must bind to loopback (127.0.0.1, localhost, or ::1)".to_owned(),
            ));
        }

        let mut remote_ids = std::collections::HashSet::with_capacity(self.remotes.len());
        for remote in &self.remotes {
            if remote.id.trim().is_empty() {
                return Err(BridgeError::InvalidConfig("remote id cannot be empty".to_owned()));
            }
            if !remote_ids.insert(remote.id.as_str()) {
                return Err(BridgeError::InvalidConfig(format!(
                    "duplicate remote id: {}",
                    remote.id
                )));
            }
            let parsed = Url::parse(remote.base_url.trim())
                .map_err(|e| BridgeError::InvalidConfig(format!("invalid remote url '{}': {e}", remote.base_url)))?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote url '{}' must use http or https",
                    remote.base_url
                )));
            }
        }

        let mut model_ids = std::collections::HashSet::with_capacity(self.models.len());
        for model in &self.models {
            if model.id.trim().is_empty() || model.upstream_model.trim().is_empty() {
                return Err(BridgeError::InvalidConfig(
                    "model id and upstreamModel are required".to_owned(),
                ));
            }
            if !model_ids.insert(model.id.as_str()) {
                return Err(BridgeError::InvalidConfig(format!(
                    "duplicate model id: {}",
                    model.id
                )));
            }
            if !remote_ids.contains(model.remote_id.as_str()) {
                return Err(BridgeError::InvalidConfig(format!(
                    "model '{}' references unknown remote '{}'",
                    model.id, model.remote_id
                )));
            }
        }

        for rule in &self.rules {
            if rule.id.trim().is_empty() {
                return Err(BridgeError::InvalidConfig("rule id cannot be empty".to_owned()));
            }
            if rule.enabled
                && rule.target == RouteTarget::Remote
                && let Some(ref target_id) = rule.target_model_id
                && !target_id.trim().is_empty()
                && !model_ids.contains(target_id.as_str())
            {
                return Err(BridgeError::InvalidConfig(format!(
                    "rule '{}' targets unknown model '{}'",
                    rule.label, target_id
                )));
            }
        }

        if !(1..=80).contains(&self.wallpaper.opacity) {
            return Err(BridgeError::InvalidConfig(
                "wallpaper opacity must be between 1 and 80".to_owned(),
            ));
        }
        if self.wallpaper.blur_px > 32 {
            return Err(BridgeError::InvalidConfig(
                "wallpaper blurPx must be between 0 and 32".to_owned(),
            ));
        }
        if let Some(ref filename) = self.wallpaper.filename {
            let trimmed = filename.trim();
            if trimmed.is_empty()
                || trimmed.contains('/')
                || trimmed.contains('\\')
                || trimmed.contains("..")
            {
                return Err(BridgeError::InvalidConfig(
                    "invalid wallpaper filename".to_owned(),
                ));
            }
        }

        Ok(())
    }

    /// Return a copy suitable for Web UI display with API keys masked.
    #[must_use]
    pub fn redacted(&self) -> Self {
        let mut out = self.clone();
        for remote in &mut out.remotes {
            remote.api_key = Vault::mask(&remote.api_key);
        }
        out
    }

    /// Return a copy safe for sharing/export with all API keys stripped.
    #[must_use]
    pub fn export_safe(&self) -> Self {
        let mut out = self.clone();
        for remote in &mut out.remotes {
            remote.api_key.clear();
        }
        out.wallpaper.enabled = false;
        out.wallpaper.filename = None;
        out
    }
}

/// Manages loading, encrypting, and atomically saving [`BridgeConfig`].
#[derive(Debug, Clone)]
pub struct ConfigStore {
    data_dir: PathBuf,
    config_path: PathBuf,
    vault: Vault,
}

impl ConfigStore {
    /// Open or initialize the default per-user configuration directory.
    ///
    /// # Errors
    /// Returns [`BridgeError`] if directories or vault initialization fail.
    pub fn open_default() -> Result<Self> {
        let dir = default_data_dir()?;
        Self::open_in(dir)
    }

    /// Open or initialize storage inside a specific directory.
    ///
    /// # Errors
    /// Returns [`BridgeError`] if directory creation or vault setup fails.
    pub fn open_in(data_dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&data_dir)?;
        let vault = Vault::open(&data_dir)?;
        let config_path = data_dir.join("config.json");
        Ok(Self {
            data_dir,
            config_path,
            vault,
        })
    }

    /// Path to the active data directory.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    /// Path to `config.json`.
    #[must_use]
    pub fn config_path(&self) -> &Path {
        &self.config_path
    }

    /// Load and decrypt configuration, writing defaults if absent.
    ///
    /// # Errors
    /// Returns [`BridgeError`] on read, parse, or decryption failure.
    pub fn load(&self) -> Result<BridgeConfig> {
        if !self.config_path.exists() {
            let defaults = BridgeConfig::default();
            self.save(&defaults)?;
            return Ok(defaults);
        }
        let raw = fs::read_to_string(&self.config_path)?;
        let mut cfg: BridgeConfig = serde_json::from_str(&raw)?;
        for remote in &mut cfg.remotes {
            remote.api_key = self.vault.decrypt(&remote.api_key)?;
        }
        Ok(cfg)
    }

    /// Validate, encrypt secrets, and atomically write configuration to disk.
    ///
    /// # Errors
    /// Returns [`BridgeError`] on validation, encryption, or write failure.
    pub fn save(&self, cfg: &BridgeConfig) -> Result<()> {
        cfg.validate()?;
        let mut on_disk = cfg.clone();
        for remote in &mut on_disk.remotes {
            remote.api_key = self.vault.encrypt(&remote.api_key)?;
        }
        let json = serde_json::to_string_pretty(&on_disk)?;
        let tmp_path = self.data_dir.join(".config.json.tmp");
        fs::write(&tmp_path, format!("{json}\n"))?;
        fs::rename(&tmp_path, &self.config_path)?;
        Ok(())
    }

    /// Preserve existing decrypted API keys when the UI sends back a masked value.
    pub fn merge_preserved_secrets(incoming: &mut BridgeConfig, existing: &BridgeConfig) {
        for remote in &mut incoming.remotes {
            if remote.api_key.contains('•')
                && let Some(prev) = existing.remotes.iter().find(|r| r.id == remote.id)
            {
                remote.api_key.clone_from(&prev.api_key);
            }
        }
    }
}

/// Resolve the OS-appropriate config directory for `agy-bridge`.
///
/// # Errors
/// Returns [`BridgeError::InvalidConfig`] if no home/config directory can be resolved.
pub fn default_data_dir() -> Result<PathBuf> {
    if let Ok(override_dir) = std::env::var("AGY_BRIDGE_DATA_DIR") {
        let trimmed = override_dir.trim();
        if !trimmed.is_empty() {
            return Ok(PathBuf::from(trimmed));
        }
    }
    let dirs = ProjectDirs::from("dev", "h2yq2a2g", "agy-bridge")
        .ok_or_else(|| BridgeError::InvalidConfig("cannot determine user config directory".to_owned()))?;
    Ok(dirs.config_dir().to_path_buf())
}

const fn default_true() -> bool {
    true
}

const fn default_context_window() -> u32 {
    200_000
}

const fn default_max_output() -> u32 {
    65_536
}

const fn default_wallpaper_opacity() -> u8 {
    22
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_encrypts_keys_on_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("open");
        let mut cfg = BridgeConfig::default();
        cfg.remotes[0].api_key = "sk-test-secret-9999".to_owned();
        store.save(&cfg).expect("save");

        let raw = fs::read_to_string(store.config_path()).expect("read raw");
        assert!(!raw.contains("sk-test-secret-9999"));
        assert!(raw.contains("enc:v1:"));

        let loaded = store.load().expect("load");
        assert_eq!(loaded.remotes[0].api_key, "sk-test-secret-9999");

        let mut edited = loaded.redacted();
        assert!(edited.remotes[0].api_key.contains('•'));
        ConfigStore::merge_preserved_secrets(&mut edited, &loaded);
        assert_eq!(edited.remotes[0].api_key, "sk-test-secret-9999");
    }
}
