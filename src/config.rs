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

/// Why a saved custom model is currently disabled, allowing remote sync to recover
/// transient drops without overriding explicit user disables.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelDisableReason {
    /// Automatically disabled because a remote `/v1beta/models` sync omitted it.
    Sync,
    /// Explicitly disabled by the user in the Web UI or config API.
    User,
}

/// Maximum accepted upstream request timeout in seconds.
pub const MAX_UPSTREAM_TIMEOUT_SEC: u64 = 600;

/// Minimum accepted per-model context window size in tokens.
pub const MIN_CONTEXT_WINDOW: u32 = 4_096;
/// Maximum accepted per-model context window size in tokens.
pub const MAX_CONTEXT_WINDOW: u32 = 10_000_000;
/// Minimum accepted per-model max output token limit.
pub const MIN_MAX_OUTPUT_TOKENS: u32 = 256;
/// Maximum accepted per-model max output token limit.
pub const MAX_MAX_OUTPUT_TOKENS: u32 = 1_000_000;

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
    /// Reason this model is disabled (`sync` = auto-disabled when absent on remote; `user` = manually disabled).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled_reason: Option<ModelDisableReason>,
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
    /// When `true`, `context_window` and `max_output_tokens` were manually customized and are not overwritten by sync.
    #[serde(default, skip_serializing_if = "is_false")]
    pub custom_token_limits: bool,
    /// Discrete thinking levels advertised by the remote (e.g. `["low", "medium", "high", "xhigh"]`).
    /// When empty, no synthetic thinking-level submenu is generated for this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub thinking_levels: Vec<String>,
    #[serde(default = "default_true")]
    pub supports_images: bool,
    #[serde(default = "default_true")]
    pub supports_thinking: bool,
}

/// Canonical discrete thinking levels recognized by both Antigravity Desktop and CLIProxyAPI,
/// ordered from lowest to highest reasoning effort.
pub const CANONICAL_THINKING_LEVELS: &[&str] =
    &["minimal", "low", "medium", "high", "xhigh", "max"];

/// Filter, deduplicate, and canonically sort a raw thinking-level list.
#[must_use]
pub fn normalize_thinking_levels<S: AsRef<str>>(raw: &[S]) -> Vec<String> {
    let mut present = [false; 6];
    for item in raw {
        let lower = item.as_ref().trim().to_ascii_lowercase();
        let norm = lower
            .strip_prefix("thinking_level_")
            .unwrap_or(lower.as_str());
        let mapped = match norm {
            "minimal" => Some(0),
            "low" => Some(1),
            "medium" => Some(2),
            "high" => Some(3),
            "xhigh" | "extra_high" | "extra-high" | "extra high" => Some(4),
            "max" => Some(5),
            _ => None,
        };
        if let Some(idx) = mapped {
            present[idx] = true;
        }
    }
    CANONICAL_THINKING_LEVELS
        .iter()
        .enumerate()
        .filter(|(idx, _)| present[*idx])
        .map(|(_, &lvl)| lvl.to_owned())
        .collect()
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

/// Particle overlay preset displayed above Antigravity's chat composer box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChatParticlePreset {
    #[default]
    Native,
    Off,
    Sakura,
    Fireflies,
    Stars,
    Snow,
}

/// Mascot sprite/video overlay and top particle settings for Antigravity's chat composer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ChatEffectsConfig {
    pub particle_preset: ChatParticlePreset,
    pub particle_density: u8,
    pub particle_speed: u8,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub particle_color: String,
    pub mascot_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mascot_filename: Option<String>,
    pub mascot_size_px: u16,
    pub mascot_pos_x: u8,
    pub mascot_offset_y: i16,
    pub mascot_flip_x: bool,
    pub mascot_react_typing: bool,
}

impl Default for ChatEffectsConfig {
    fn default() -> Self {
        Self {
            particle_preset: ChatParticlePreset::Native,
            particle_density: default_particle_density(),
            particle_speed: default_particle_speed(),
            particle_color: String::new(),
            mascot_enabled: false,
            mascot_filename: None,
            mascot_size_px: default_mascot_size_px(),
            mascot_pos_x: default_mascot_pos_x(),
            mascot_offset_y: default_mascot_offset_y(),
            mascot_flip_x: false,
            mascot_react_typing: true,
        }
    }
}

/// How [`BridgeConfig::global_max_context_window`] constrains per-model context windows in Antigravity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContextCapMode {
    /// Cap both the default context window and the selectable Antigravity dropdown presets.
    #[default]
    HardCap,
    /// Cap the default context window for new chats while keeping larger model presets
    /// (e.g. `1M`) selectable on-demand in Antigravity's per-chat context dropdown.
    SoftDefault,
}

/// Root configuration stored in `config.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BridgeConfig {
    pub schema_version: u32,
    pub server: ServerConfig,
    pub master_mode: MasterMode,
    /// Automatically map any native Antigravity model ID 1:1 to a matching enabled remote model.
    pub auto_map_native: bool,
    /// Hide background/internal models (`*flash-lite*`, `tab_*`, `*-sonar`, etc.) from the native picker.
    pub hide_background_in_picker: bool,
    /// Hide remote models from the picker when they duplicate a native catalog model that auto-maps to them.
    pub hide_mapped_duplicates_in_picker: bool,
    /// Prefer the Remote catalog over Google's by hiding unmatched Google-only chat models in Remote mode.
    pub mirror_remote_catalog: bool,
    /// Group custom effort variants (`-low/-medium/-high/-xhigh/-max`) into native `groupedModels` submenus.
    pub group_thinking_levels: bool,
    /// Automatically re-launch an unhooked running Antigravity Desktop instance via agy-bridge.
    pub auto_hook_antigravity: bool,
    /// Override `AICODE_ENDPOINT_URL` when launching Antigravity (defaults to `false` so Voice Dictation / gRPC-TLS stays direct; enable only when forcing `USE_AICODE=1`).
    pub hook_aicode_endpoint: bool,
    /// Override `BAICODE_PREDICTION_ENDPOINT_URL` when launching Antigravity (enable for Business/PAYG custom model chat routing; disable if Business Voice Dictation / `bidiGenerateContent` gRPC-TLS fails).
    pub hook_baicode_prediction_endpoint: bool,
    /// Automatically download, verify, and silently install new releases in the background on installed Windows builds.
    pub auto_update: bool,
    /// Optional global maximum context window cap in tokens (`None` = unlimited / use each model's limit).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub global_max_context_window: Option<u32>,
    /// Whether `global_max_context_window` acts as a hard ceiling or a soft per-chat default.
    pub global_context_cap_mode: ContextCapMode,
    /// Optional explicit path to Antigravity Desktop installation or `resources` directory.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub antigravity_resources: Option<String>,
    pub wallpaper: WallpaperConfig,
    pub chat_effects: ChatEffectsConfig,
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
            mirror_remote_catalog: true,
            group_thinking_levels: true,
            auto_hook_antigravity: true,
            hook_aicode_endpoint: false,
            hook_baicode_prediction_endpoint: true,
            auto_update: true,
            global_max_context_window: None,
            global_context_cap_mode: ContextCapMode::HardCap,
            antigravity_resources: None,
            wallpaper: WallpaperConfig::default(),
            chat_effects: ChatEffectsConfig::default(),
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
        if !matches!(
            self.server.host.trim(),
            "127.0.0.1" | "localhost" | "::1" | "[::1]"
        ) {
            return Err(BridgeError::InvalidConfig(
                "server host must bind to loopback (127.0.0.1, localhost, or ::1)".to_owned(),
            ));
        }
        if self.server.upstream_timeout_sec > MAX_UPSTREAM_TIMEOUT_SEC {
            return Err(BridgeError::InvalidConfig(format!(
                "server upstreamTimeoutSec must be <= {MAX_UPSTREAM_TIMEOUT_SEC}"
            )));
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
            let raw_url = remote.base_url.trim();
            let parsed = Url::parse(raw_url)
                .map_err(|e| BridgeError::InvalidConfig(format!("invalid remote url '{}': {e}", remote.base_url)))?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote url '{}' must use http or https",
                    remote.base_url
                )));
            }
            if parsed.host_str().is_none() {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote url '{}' is missing a host",
                    remote.base_url
                )));
            }
            if !parsed.username().is_empty() || parsed.password().is_some() {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote '{}' baseUrl must not include embedded credentials",
                    remote.id
                )));
            }
            if parsed.query().is_some() || parsed.fragment().is_some() {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote '{}' baseUrl must not include query parameters or fragments",
                    remote.id
                )));
            }
            if crate::proxy::is_self_loop_url(raw_url, self.server.port) {
                return Err(BridgeError::InvalidConfig(format!(
                    "remote '{}' baseUrl cannot target agy-bridge's own listening port",
                    remote.id
                )));
            }
            let trimmed_key = remote.api_key.trim();
            if !trimmed_key.is_empty() {
                let auth_header_val = match remote.auth_style {
                    AuthStyle::GoogApiKey => trimmed_key.to_owned(),
                    AuthStyle::Bearer => format!("Bearer {trimmed_key}"),
                };
                if axum::http::header::HeaderValue::from_str(&auth_header_val).is_err() {
                    return Err(BridgeError::InvalidConfig(format!(
                        "remote '{}' has invalid characters in apiKey",
                        remote.id
                    )));
                }
            }
            for (hdr_name, hdr_val) in &remote.custom_headers {
                let k = hdr_name.trim();
                let v = hdr_val.trim();
                if k.is_empty()
                    || axum::http::header::HeaderName::from_bytes(k.as_bytes()).is_err()
                    || matches!(
                        k.to_ascii_lowercase().as_str(),
                        "host"
                            | "content-length"
                            | "transfer-encoding"
                            | "connection"
                            | "proxy-authorization"
                            | "te"
                            | "trailer"
                            | "upgrade"
                            | "keep-alive"
                    )
                {
                    return Err(BridgeError::InvalidConfig(format!(
                        "remote '{}' has invalid custom header name '{k}'",
                        remote.id
                    )));
                }
                if axum::http::header::HeaderValue::from_str(v).is_err() {
                    return Err(BridgeError::InvalidConfig(format!(
                        "remote '{}' has invalid value for custom header '{k}'",
                        remote.id
                    )));
                }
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
            if !(MIN_CONTEXT_WINDOW..=MAX_CONTEXT_WINDOW).contains(&model.context_window) {
                return Err(BridgeError::InvalidConfig(format!(
                    "model '{}' contextWindow must be between {MIN_CONTEXT_WINDOW} and {MAX_CONTEXT_WINDOW}",
                    model.id
                )));
            }
            if !(MIN_MAX_OUTPUT_TOKENS..=MAX_MAX_OUTPUT_TOKENS).contains(&model.max_output_tokens) {
                return Err(BridgeError::InvalidConfig(format!(
                    "model '{}' maxOutputTokens must be between {MIN_MAX_OUTPUT_TOKENS} and {MAX_MAX_OUTPUT_TOKENS}",
                    model.id
                )));
            }
            if model.context_window > 0
                && model.max_output_tokens > 0
                && model.max_output_tokens > model.context_window
            {
                return Err(BridgeError::InvalidConfig(format!(
                    "model '{}' maxOutputTokens ({}) cannot exceed contextWindow ({})",
                    model.id, model.max_output_tokens, model.context_window
                )));
            }
        }

        let mut rule_ids = std::collections::HashSet::with_capacity(self.rules.len());
        for rule in &self.rules {
            if rule.id.trim().is_empty() {
                return Err(BridgeError::InvalidConfig("rule id cannot be empty".to_owned()));
            }
            if !rule_ids.insert(rule.id.as_str()) {
                return Err(BridgeError::InvalidConfig(format!(
                    "duplicate rule id: {}",
                    rule.id
                )));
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

        if let Some(cap) = self.global_max_context_window
            && !(MIN_CONTEXT_WINDOW..=MAX_CONTEXT_WINDOW).contains(&cap)
        {
            return Err(BridgeError::InvalidConfig(format!(
                "globalMaxContextWindow must be between {MIN_CONTEXT_WINDOW} and {MAX_CONTEXT_WINDOW}"
            )));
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
            validate_asset_filename("wallpaper", filename, "invalid wallpaper filename")?;
        }
        if !(10..=100).contains(&self.chat_effects.particle_density) {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.particleDensity must be between 10 and 100".to_owned(),
            ));
        }
        if !(30..=200).contains(&self.chat_effects.particle_speed) {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.particleSpeed must be between 30 and 200".to_owned(),
            ));
        }
        let color = self.chat_effects.particle_color.trim();
        if !color.is_empty()
            && !(color.len() == 7
                && color.starts_with('#')
                && color[1..].bytes().all(|b| b.is_ascii_hexdigit()))
        {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.particleColor must be empty or #RRGGBB".to_owned(),
            ));
        }
        if !(36..=220).contains(&self.chat_effects.mascot_size_px) {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.mascotSizePx must be between 36 and 220".to_owned(),
            ));
        }
        if self.chat_effects.mascot_pos_x > 100 {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.mascotPosX must be between 0 and 100".to_owned(),
            ));
        }
        if !(-40..=60).contains(&self.chat_effects.mascot_offset_y) {
            return Err(BridgeError::InvalidConfig(
                "chatEffects.mascotOffsetY must be between -40 and 60".to_owned(),
            ));
        }
        if let Some(ref filename) = self.chat_effects.mascot_filename {
            validate_asset_filename("mascot", filename, "invalid mascot filename")?;
        }

        Ok(())
    }

    /// Return a copy suitable for Web UI display with API keys and sensitive headers masked.
    #[must_use]
    pub fn redacted(&self) -> Self {
        let mut out = self.clone();
        for remote in &mut out.remotes {
            remote.api_key = Vault::mask(&remote.api_key);
            for (k, v) in &mut remote.custom_headers {
                if is_sensitive_header_name(k) {
                    *v = Vault::mask(v);
                }
            }
        }
        out
    }

    /// Return a copy safe for sharing/export with all API keys and sensitive headers stripped.
    #[must_use]
    pub fn export_safe(&self) -> Self {
        let mut out = self.clone();
        for remote in &mut out.remotes {
            remote.api_key.clear();
            remote
                .custom_headers
                .retain(|k, _| !is_sensitive_header_name(k));
        }
        out.wallpaper.enabled = false;
        out.wallpaper.filename = None;
        out.chat_effects.mascot_enabled = false;
        out.chat_effects.mascot_filename = None;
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
            for (k, v) in &mut remote.custom_headers {
                if is_sensitive_header_name(k) {
                    *v = self.vault.decrypt(v)?;
                }
            }
        }
        sanitize_loaded_config(&mut cfg);
        Ok(cfg)
    }

    /// Validate, encrypt secrets, and atomically write configuration to disk.
    ///
    /// # Errors
    /// Returns [`BridgeError`] on validation, encryption, or write failure.
    pub fn save(&self, cfg: &BridgeConfig) -> Result<()> {
        cfg.validate()?;
        let mut on_disk = cfg.clone();
        for model in &mut on_disk.models {
            model.thinking_levels = normalize_thinking_levels(&model.thinking_levels);
            if model.thinking_levels.len() < 2 {
                model.thinking_levels.clear();
            }
        }
        for remote in &mut on_disk.remotes {
            remote.api_key = self.vault.encrypt(&remote.api_key)?;
            for (k, v) in &mut remote.custom_headers {
                if is_sensitive_header_name(k) {
                    *v = self.vault.encrypt(v)?;
                }
            }
        }
        let json = serde_json::to_string_pretty(&on_disk)?;
        let nonce: u32 = rand::random();
        let tmp_path = self
            .data_dir
            .join(format!(".config.json.{}.{nonce:08x}.tmp", std::process::id()));
        #[cfg(unix)]
        {
            use std::io::Write;
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            let _ = fs::set_permissions(&self.data_dir, fs::Permissions::from_mode(0o700));
            let mut file = fs::OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .mode(0o600)
                .open(&tmp_path)?;
            if let Err(err) = file
                .write_all(format!("{json}\n").as_bytes())
                .and_then(|()| file.sync_all())
            {
                drop(file);
                let _ = fs::remove_file(&tmp_path);
                return Err(err.into());
            }
        }
        #[cfg(not(unix))]
        {
            use std::io::Write;
            let mut file = fs::File::create(&tmp_path)?;
            if let Err(err) = file
                .write_all(format!("{json}\n").as_bytes())
                .and_then(|()| file.sync_all())
            {
                drop(file);
                let _ = fs::remove_file(&tmp_path);
                return Err(err.into());
            }
        }
        if let Err(err) = fs::rename(&tmp_path, &self.config_path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(err.into());
        }
        Ok(())
    }

    /// Preserve existing decrypted API keys and sensitive custom headers when the UI sends back the
    /// exact masked placeholder for the existing secret, unless the remote's `base_url` origin
    /// changed (preventing cross-host secret leaks while never clobbering real keys containing `•`).
    pub fn merge_preserved_secrets(incoming: &mut BridgeConfig, existing: &BridgeConfig) {
        for remote in &mut incoming.remotes {
            let prev = existing.remotes.iter().find(|r| r.id == remote.id);
            let same_host = prev.is_some_and(|p| same_remote_origin(&remote.base_url, &p.base_url));
            if let Some(prev) = prev
                && !prev.api_key.is_empty()
                && remote.api_key == Vault::mask(&prev.api_key)
            {
                if same_host {
                    remote.api_key.clone_from(&prev.api_key);
                } else {
                    remote.api_key.clear();
                }
            }
            for (k, v) in &mut remote.custom_headers {
                if !is_sensitive_header_name(k) {
                    continue;
                }
                if let Some(prev_val) = prev.and_then(|p| {
                    p.custom_headers
                        .iter()
                        .find(|(pk, _)| pk.eq_ignore_ascii_case(k))
                        .map(|(_, pv)| pv)
                }) && !prev_val.is_empty()
                    && *v == Vault::mask(prev_val)
                {
                    if same_host {
                        v.clone_from(prev_val);
                    } else {
                        v.clear();
                    }
                }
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

#[allow(clippy::trivially_copy_pass_by_ref)]
const fn is_false(value: &bool) -> bool {
    !*value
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

const fn default_particle_density() -> u8 {
    55
}

const fn default_particle_speed() -> u8 {
    100
}

const fn default_mascot_size_px() -> u16 {
    96
}

const fn default_mascot_pos_x() -> u8 {
    88
}

const fn default_mascot_offset_y() -> i16 {
    -6
}

/// Return `true` when an HTTP header name likely carries credentials or session secrets.
#[must_use]
pub fn is_sensitive_header_name(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    [
        "auth",
        "key",
        "token",
        "secret",
        "cookie",
        "pass",
        "credential",
        "bearer",
        "jwt",
        "session",
        "signature",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

fn same_remote_origin(a: &str, b: &str) -> bool {
    let Ok(ua) = Url::parse(a.trim()) else {
        return false;
    };
    let Ok(ub) = Url::parse(b.trim()) else {
        return false;
    };
    ua.scheme().eq_ignore_ascii_case(ub.scheme())
        && ua
            .host_str()
            .zip(ub.host_str())
            .is_some_and(|(ha, hb)| ha.eq_ignore_ascii_case(hb))
        && ua.port_or_known_default() == ub.port_or_known_default()
}

fn sanitize_loaded_config(cfg: &mut BridgeConfig) {
    let trimmed_host = cfg.server.host.trim();
    if trimmed_host != cfg.server.host {
        cfg.server.host = trimmed_host.to_owned();
    }
    for model in &mut cfg.models {
        model.thinking_levels = normalize_thinking_levels(&model.thinking_levels);
        if model.thinking_levels.len() < 2 {
            model.thinking_levels.clear();
        }
    }
    if let Err(err) = cfg.validate() {
        tracing::warn!(error = %err, "loaded config has validation warning (continuing without lockout)");
    }
}

fn validate_asset_filename(stem: &str, filename: &str, err_msg: &str) -> Result<()> {
    if !crate::wallpaper::is_valid_prefixed_asset_filename(stem, filename) {
        return Err(BridgeError::InvalidConfig(err_msg.to_owned()));
    }
    Ok(())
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

    #[test]
    fn wallpaper_and_mascot_filenames_reject_arbitrary_data_dir_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        for bad in [".vault.key", "config.json", "../secret.png", "wallpaper.txt", "mascot.png"] {
            let mut cfg = BridgeConfig::default();
            cfg.wallpaper.filename = Some(bad.to_owned());
            assert!(cfg.validate().is_err(), "wallpaper should reject '{bad}'");
            assert!(crate::wallpaper::wallpaper_asset_path(dir.path(), bad).is_none());
        }
        for bad in [".vault.key", "config.json", "wallpaper.png", "mascot.svg"] {
            let mut cfg = BridgeConfig::default();
            cfg.chat_effects.mascot_filename = Some(bad.to_owned());
            assert!(cfg.validate().is_err(), "mascot should reject '{bad}'");
            assert!(crate::wallpaper::mascot_asset_path(dir.path(), bad).is_none());
        }
        assert!(crate::wallpaper::wallpaper_path(dir.path(), ".vault.key").is_none());
        assert!(crate::wallpaper::wallpaper_path(dir.path(), "config.json").is_none());

        let mut ok_cfg = BridgeConfig::default();
        ok_cfg.wallpaper.filename = Some("wallpaper.png".to_owned());
        ok_cfg.chat_effects.mascot_filename = Some("mascot.apng".to_owned());
        assert!(ok_cfg.validate().is_ok());
    }

    #[test]
    fn custom_headers_are_encrypted_masked_stripped_and_host_scoped() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("open");
        let mut cfg = BridgeConfig::default();
        cfg.remotes[0].api_key = "sk-primary-secret-1234".to_owned();
        cfg.remotes[0]
            .custom_headers
            .insert("X-Custom-Token".to_owned(), "tok-super-secret-9999".to_owned());
        cfg.remotes[0]
            .custom_headers
            .insert("X-Tenant".to_owned(), "acme".to_owned());
        store.save(&cfg).expect("save");

        let raw = fs::read_to_string(store.config_path()).expect("read raw");
        assert!(!raw.contains("tok-super-secret-9999"));
        assert!(raw.contains("acme"));

        let loaded = store.load().expect("load");
        assert_eq!(
            loaded.remotes[0].custom_headers.get("X-Custom-Token").map(String::as_str),
            Some("tok-super-secret-9999")
        );

        let redacted = loaded.redacted();
        assert!(redacted.remotes[0].custom_headers["X-Custom-Token"].contains('•'));
        assert_eq!(redacted.remotes[0].custom_headers["X-Tenant"], "acme");

        let exported = loaded.export_safe();
        assert!(!exported.remotes[0].custom_headers.contains_key("X-Custom-Token"));
        assert_eq!(exported.remotes[0].custom_headers["X-Tenant"], "acme");

        // Changing remote host clears preserved secrets instead of leaking them to the new host.
        let mut moved = redacted.clone();
        moved.remotes[0].base_url = "https://other.example.com/v1beta".to_owned();
        ConfigStore::merge_preserved_secrets(&mut moved, &loaded);
        assert!(moved.remotes[0].api_key.is_empty());
        assert!(moved.remotes[0].custom_headers["X-Custom-Token"].is_empty());

        // Header injection rejected by validate().
        let mut bad = loaded;
        bad.remotes[0]
            .custom_headers
            .insert("X-Bad".to_owned(), "val\r\nEvil: 1".to_owned());
        assert!(bad.validate().is_err());
    }

    #[test]
    fn validate_checks_model_token_limit_bounds() {
        let make_cfg = |cw: u32, max_out: u32| BridgeConfig {
            models: vec![CustomModelConfig {
                id: "cpa/test".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "test".to_owned(),
                display_name: "Test".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: cw,
                max_output_tokens: max_out,
                custom_token_limits: true,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            }],
            ..BridgeConfig::default()
        };

        assert!(make_cfg(4_096, 256).validate().is_ok());
        assert!(make_cfg(2_097_152, 128_000).validate().is_ok());
        assert!(make_cfg(10_000_000, 1_000_000).validate().is_ok());

        assert!(make_cfg(0, 65_536).validate().is_err());
        assert!(make_cfg(4_095, 65_536).validate().is_err());
        assert!(make_cfg(10_000_001, 65_536).validate().is_err());
        assert!(make_cfg(200_000, 0).validate().is_err());
        assert!(make_cfg(200_000, 255).validate().is_err());
        assert!(make_cfg(200_000, 1_000_001).validate().is_err());

        let mut g_ok = make_cfg(1_000_000, 65_536);
        g_ok.global_max_context_window = Some(512_000);
        g_ok.global_context_cap_mode = ContextCapMode::SoftDefault;
        assert!(g_ok.validate().is_ok());

        let mut g_low = make_cfg(1_000_000, 65_536);
        g_low.global_max_context_window = Some(4_095);
        assert!(g_low.validate().is_err());

        let mut g_high = make_cfg(1_000_000, 65_536);
        g_high.global_max_context_window = Some(10_000_001);
        assert!(g_high.validate().is_err());
    }

    #[test]
    fn legacy_config_defaults_keep_aicode_endpoint_disabled() {
        let legacy = r#"{
            "schemaVersion": 1,
            "masterMode": "remote",
            "remotes": []
        }"#;
        let cfg: BridgeConfig = serde_json::from_str(legacy).expect("deserialize legacy config");
        assert!(!cfg.hook_aicode_endpoint);
        assert!(cfg.hook_baicode_prediction_endpoint);
        assert!(!BridgeConfig::default().hook_aicode_endpoint);
        assert!(BridgeConfig::default().hook_baicode_prediction_endpoint);
    }

    #[test]
    fn validate_tightens_host_timeout_urls_headers_rules_and_token_order() {
        let mut ok = BridgeConfig::default();
        ok.server.host = " [::1] ".to_owned();
        ok.server.upstream_timeout_sec = MAX_UPSTREAM_TIMEOUT_SEC;
        assert!(ok.validate().is_ok());

        let mut bad_timeout = BridgeConfig::default();
        bad_timeout.server.upstream_timeout_sec = MAX_UPSTREAM_TIMEOUT_SEC + 1;
        assert!(bad_timeout.validate().is_err());

        for bad_url in [
            "http://user:pass@127.0.0.1:8317/v1beta",
            "http://127.0.0.1:8317/v1beta?key=abc",
            "http://127.0.0.1:8317/v1beta#frag",
            "http://127.0.0.1:24190/v1beta",
        ] {
            let mut cfg = BridgeConfig::default();
            cfg.remotes[0].base_url = bad_url.to_owned();
            assert!(cfg.validate().is_err(), "expected url rejection for {bad_url}");
        }

        for bad_hdr in ["Proxy-Authorization", "TE", "Trailer", "Upgrade", "Keep-Alive"] {
            let mut cfg = BridgeConfig::default();
            cfg.remotes[0]
                .custom_headers
                .insert(bad_hdr.to_owned(), "value".to_owned());
            assert!(cfg.validate().is_err(), "expected header rejection for {bad_hdr}");
        }

        let mut dup_rule = BridgeConfig::default();
        let cloned = dup_rule.rules[0].clone();
        dup_rule.rules.push(cloned);
        assert!(dup_rule.validate().is_err());

        let mut bad_tokens = BridgeConfig::default();
        bad_tokens.models.push(CustomModelConfig {
            id: "cpa/tiny".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "tiny".to_owned(),
            display_name: "Tiny".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 4_096,
            max_output_tokens: 65_536,
            custom_token_limits: true,
            thinking_levels: vec![],
            supports_images: false,
            supports_thinking: false,
        });
        assert!(bad_tokens.validate().is_err());
    }

    #[test]
    fn merge_preserved_secrets_keeps_literal_bullet_in_real_key() {
        let mut existing = BridgeConfig::default();
        existing.remotes[0].api_key = "sk-old-secret-1234".to_owned();
        let mut incoming = existing.clone();
        incoming.remotes[0].api_key = "sk-real•key-5678".to_owned();
        ConfigStore::merge_preserved_secrets(&mut incoming, &existing);
        assert_eq!(incoming.remotes[0].api_key, "sk-real•key-5678");
    }
}
