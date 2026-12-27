//! Cloud Code model catalog injection, thinking-level grouping, and Orchestrator/Executor role merging.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::config::{
    BridgeConfig, ContextCapMode, CustomModelConfig, MasterMode, NativeRole, RouteTarget, RuleKind,
};
use crate::routing::rule_specificity;

// Antigravity v2.43.1 defines MODEL_PLACEHOLDER_M0..M1650 (highest model_profiles ref: M737, highest code ref: M669).
// Keep legacy M334..M365 first for backward compatibility, then spill into clean M800..M1650 (883 slots).
pub(crate) const PLACEHOLDER_RANGES: &[(u32, u32)] = &[(334, 365), (800, 1650)];

struct VariantEntry<'a> {
    model: &'a CustomModelConfig,
    group_and_effort: Option<(String, EffortMeta)>,
}

struct GroupedVariant<'a> {
    model: &'a CustomModelConfig,
    meta: EffortMeta,
}

/// Metadata for a recognized effort suffix (`-low`, `-medium`, `-high`, `-xhigh`, `-max`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EffortMeta {
    pub suffix: &'static str,
    pub display_name: &'static str,
    pub thinking_level: u8,
    pub order: u8,
}

// Matches google.cloud.aiplatform.master.GenerationConfig.ThinkingConfig.ThinkingLevel used by v1internal:
// 1=LOW, 2=MEDIUM, 3=HIGH, 4=MINIMAL, 5=EXTRA_HIGH, 6=MAX, 7=XHIGH.
// Note: Antigravity 2.43.1 main.js effort regex also matches `-none`, but aiplatform.master.ThinkingLevel
// defines no NONE enum (0 is UNSPECIFIED), so `none` is intentionally excluded here to avoid emitting 0.
const EFFORT_LEVELS: &[(&str, EffortMeta)] = &[
    (
        "minimal",
        EffortMeta {
            suffix: "minimal",
            display_name: "Minimal",
            thinking_level: 4,
            order: 0,
        },
    ),
    (
        "low",
        EffortMeta {
            suffix: "low",
            display_name: "Low",
            thinking_level: 1,
            order: 1,
        },
    ),
    (
        "medium",
        EffortMeta {
            suffix: "medium",
            display_name: "Medium",
            thinking_level: 2,
            order: 2,
        },
    ),
    (
        "high",
        EffortMeta {
            suffix: "high",
            display_name: "High",
            thinking_level: 3,
            order: 3,
        },
    ),
    (
        "xhigh",
        EffortMeta {
            suffix: "xhigh",
            display_name: "Extra High",
            thinking_level: 7,
            order: 4,
        },
    ),
    (
        "max",
        EffortMeta {
            suffix: "max",
            display_name: "Max",
            thinking_level: 6,
            order: 5,
        },
    ),
];

/// Separator used in persisted `catalog_slots.json` targets to encode a synthetic thinking level
/// alongside a base [`CustomModelConfig::id`] (e.g. `cpa/gpt-6-astra::xhigh`).
pub const THINKING_SLOT_SEP: &str = "::";

/// Look up effort metadata by canonical suffix (`minimal`, `low`, `medium`, `high`, `xhigh`, `max`).
#[must_use]
pub fn effort_meta_by_suffix(suffix: &str) -> Option<EffortMeta> {
    let lower = suffix.trim().to_ascii_lowercase();
    EFFORT_LEVELS
        .iter()
        .find(|(k, _)| *k == lower)
        .map(|(_, meta)| *meta)
}

/// Encode a placeholder slot target (`model_id` or `model_id::level`).
#[must_use]
pub fn encode_slot_target(model_id: &str, thinking_level: Option<&str>) -> String {
    match thinking_level.map(str::trim).filter(|s| !s.is_empty()) {
        Some(level) => format!("{model_id}{THINKING_SLOT_SEP}{level}"),
        None => model_id.to_owned(),
    }
}

/// Decode a placeholder slot target back into `(base_model_id, optional_thinking_level)`.
#[must_use]
pub fn decode_slot_target(raw: &str) -> (&str, Option<&str>) {
    if let Some((base, suffix)) = raw.rsplit_once(THINKING_SLOT_SEP)
        && !base.is_empty()
        && let Some(meta) = effort_meta_by_suffix(suffix)
    {
        return (base, Some(meta.suffix));
    }
    (raw, None)
}

fn resolve_thinking_level_metas(levels: &[String]) -> Vec<EffortMeta> {
    crate::config::normalize_thinking_levels(levels)
        .into_iter()
        .filter_map(|lvl| effort_meta_by_suffix(&lvl))
        .collect()
}

/// Resolve the `groupedModels` key for `model` (sanitizing an optional explicit `effort_group`
/// first so punctuation-only inputs never produce an empty `"custom-"` prefix).
#[must_use]
pub(crate) fn resolved_effort_group_slug(model: &CustomModelConfig, fallback_prefix: &str) -> String {
    model
        .effort_group
        .as_deref()
        .map(sanitize_part)
        .filter(|s| !s.is_empty())
        .map_or_else(|| fallback_prefix.to_owned(), |g| format!("custom-{g}"))
}

/// Compute a deterministic, URL-safe catalog slug for a custom model.
#[must_use]
pub fn catalog_slug(model: &CustomModelConfig) -> String {
    let raw = crate::routing::strip_models_prefix(&model.id);
    format!("custom-{}", sanitize_part(raw))
}

/// Split a slug like `custom-cpa-claude-opus-5-5-high` into `(group_slug, EffortMeta)`.
#[must_use]
pub fn parse_slug_effort(slug: &str) -> Option<(&str, EffortMeta)> {
    let (prefix, tail) = slug.rsplit_once('-')?;
    if prefix.is_empty() {
        return None;
    }
    effort_meta_by_suffix(tail).map(|meta| (prefix, meta))
}

/// Strip a trailing effort parenthetical like `(High)` or `(Extra High)` from a display label.
#[must_use]
pub fn strip_display_effort(label: &str) -> String {
    let trimmed = label.trim();
    let Some(open) = trimmed.rfind('(') else {
        return trimmed.to_owned();
    };
    if !trimmed.ends_with(')') {
        return trimmed.to_owned();
    }
    let inner = trimmed[open + 1..trimmed.len() - 1]
        .trim()
        .to_ascii_lowercase();
    let normalized = inner.split_whitespace().collect::<Vec<_>>().join(" ");
    let is_effort = matches!(
        normalized.as_str(),
        "minimal" | "low" | "medium" | "high" | "xhigh" | "extra high" | "extra" | "max"
    );
    if is_effort {
        trimmed[..open].trim().to_owned()
    } else {
        trimmed.to_owned()
    }
}

/// Return `true` for placeholder model IDs ending in `-disabled`.
#[must_use]
pub fn is_disabled_model_id(model_id: &str) -> bool {
    model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase()
        .ends_with("-disabled")
}

/// Return `true` for native Antigravity Orchestrator catalog IDs recognized by the desktop UI.
#[must_use]
pub fn is_native_orchestrator_id(model_id: &str) -> bool {
    let norm = model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase();
    norm == "gemini-pro-coordinator"
        || norm == "gemini-pro-orchestrator"
        || norm.starts_with("gemini-pro-orchestrator-")
}

/// Return `true` for the native Antigravity Worker/Executor catalog ID.
#[must_use]
pub fn is_native_worker_id(model_id: &str) -> bool {
    model_id
        .trim()
        .trim_start_matches("models/")
        .eq_ignore_ascii_case("gemini-flash-worker-agy")
}

fn preferred_native_slot(norm_id: &str) -> Option<&'static str> {
    match norm_id {
        "gemini-pro-coordinator" | "gemini-pro-orchestrator" => Some("MODEL_PLACEHOLDER_M667"),
        "gemini-pro-orchestrator-argon" => Some("MODEL_PLACEHOLDER_M668"),
        "gemini-flash-worker-agy" => Some("MODEL_PLACEHOLDER_M669"),
        "gemini-pro-orchestrator-neon" => Some("MODEL_PLACEHOLDER_M681"),
        _ => None,
    }
}

/// Extract the lowercase placeholder slot identifiers (`models[k].model`) present in a raw
/// upstream Google Cloud Code catalog before bridge injection.
#[must_use]
pub fn extract_native_upstream_slots(doc: &Value) -> HashSet<String> {
    let mut slots = HashSet::new();
    let Some(models) = doc.get("models").and_then(Value::as_object) else {
        return slots;
    };
    for (key, entry) in models {
        if key.trim().to_ascii_lowercase().starts_with("custom-") {
            continue;
        }
        if let Some(slot) = entry.get("model").and_then(Value::as_str) {
            let clean = slot.trim().trim_start_matches("models/").to_ascii_lowercase();
            if !clean.is_empty() {
                slots.insert(clean);
            }
        }
    }
    slots
}

fn is_entry_disabled(entry: &Value) -> bool {
    entry
        .get("disabled")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

fn parse_allocatable_placeholder(slot: &str) -> Option<(u32, String)> {
    let upper = slot.trim().to_ascii_uppercase();
    let num: u32 = upper.strip_prefix("MODEL_PLACEHOLDER_M")?.parse().ok()?;
    if PLACEHOLDER_RANGES
        .iter()
        .any(|&(lo, hi)| (lo..=hi).contains(&num))
    {
        Some((num, upper))
    } else {
        None
    }
}

fn next_free_placeholder(used_slots: &mut HashSet<String>) -> Option<String> {
    for &(start, end) in PLACEHOLDER_RANGES {
        for n in start..=end {
            let candidate = format!("MODEL_PLACEHOLDER_M{n}");
            if used_slots.insert(candidate.clone()) {
                return Some(candidate);
            }
        }
    }
    None
}

fn has_matching_remote_rule(cfg: &BridgeConfig, model_id: &str) -> bool {
    cfg.master_mode == MasterMode::Remote
        && cfg.rules.iter().any(|r| {
            r.enabled
                && r.kind == RuleKind::ModelPattern
                && r.target == RouteTarget::Remote
                && rule_specificity(model_id, &r.pattern) >= 2
        })
}

fn has_enabled_role(cfg: &BridgeConfig, role: NativeRole) -> bool {
    cfg.master_mode == MasterMode::Remote
        && cfg.models.iter().any(|m| {
            m.enabled
                && m.native_roles.contains(&role)
                && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
        })
}

const CHECKPOINTER_EXPERIMENT_KEY: &str = "CASCADE_USE_EXPERIMENT_CHECKPOINTER";
const CHECKPOINTER_VARIANT_PREFIX: &str = "CASCADE_USE_EXPERIMENT_CHECKPOINTER/";
const CONTEXT_WINDOW_OPTIONS_KEY: &str = "context-window-options";
const CHECKPOINT_VARIANT_KEY: &str = "checkpoint-variant";

/// Compute the safe usable context window (`CheckpointConfig.maxTokenLimit`) by subtracting an
/// output headroom reserve so Antigravity triggers compaction before hitting the upstream limit.
///
/// Reserve is `min(max_output_tokens, 32_768, context_window / 4)`, floored so usable context is
/// at least `min(context_window, 4_096)`.
#[must_use]
pub fn compute_usable_context_limit(context_window: u32, max_output_tokens: u32) -> u32 {
    let cw = context_window.max(1);
    let reserve = max_output_tokens.min(32_768).min(cw / 4);
    cw.saturating_sub(reserve).max(cw.min(4_096))
}

fn effective_model_max_tokens(context_window: u32, max_output_tokens: u32) -> u32 {
    let clamped_out = max_output_tokens.min(context_window.max(1));
    let usable = compute_usable_context_limit(context_window, clamped_out);
    context_window.max(usable.saturating_add(clamped_out))
}

fn format_context_tier_label(tokens: u32) -> String {
    if tokens >= 999_500 {
        if tokens.is_multiple_of(1_000_000) {
            return format!("{}M", tokens / 1_000_000);
        }
        if tokens.is_multiple_of(1_048_576) {
            return format!("{}Mi", tokens / 1_048_576);
        }
        let tenths = (u64::from(tokens) + 50_000) / 100_000;
        if tenths.is_multiple_of(10) {
            format!("{}M", tenths / 10)
        } else {
            format!("{}.{}M", tenths / 10, tenths % 10)
        }
    } else {
        format!("{}K", (u64::from(tokens) + 500) / 1_000)
    }
}

/// Resolve `(default_context_window, max_preset_context_window)` for a model under the optional
/// global context window cap and cap mode.
///
/// Never inflates a model beyond its own `model_context_window`.
#[must_use]
pub fn resolve_effective_context_windows(
    model_context_window: u32,
    global_cap: Option<u32>,
    cap_mode: ContextCapMode,
) -> (u32, u32) {
    let Some(cap) = global_cap.filter(|&c| c > 0) else {
        return (model_context_window, model_context_window);
    };
    let capped = model_context_window.min(cap);
    match cap_mode {
        ContextCapMode::HardCap => (capped, capped),
        ContextCapMode::SoftDefault => (capped, model_context_window),
    }
}

/// Build Antigravity `context-window-options` presets for `(default_cw, max_preset_cw)`,
/// returning `(name, tier_tokens, description, expensive)` tuples.
///
/// Antigravity's `model_config.ContextWindowOptions` skips `"Default"` and keeps only non-empty
/// options that have a matching `CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_<name>` key.
fn build_context_window_presets_for(
    default_cw: u32,
    max_preset_cw: u32,
) -> Vec<(String, u32, String, bool)> {
    const STEP_DOWN_TIERS: &[(u32, &str, &str, bool)] = &[
        (200_000, "200K", "Up to 200K context window", false),
        (500_000, "500K", "Up to 500K context window", false),
        (1_000_000, "1M", "Up to 1M context window", true),
    ];

    let soft_default_active = default_cw < max_preset_cw;
    let mut presets: Vec<(String, u32, String, bool)> = Vec::new();
    for &(tier_tokens, label, desc, expensive) in STEP_DOWN_TIERS {
        if tier_tokens.saturating_add(96_000) <= max_preset_cw {
            if soft_default_active && tier_tokens.abs_diff(default_cw) < 64_000 {
                continue;
            }
            presets.push((label.to_owned(), tier_tokens, desc.to_owned(), expensive));
        }
    }

    if soft_default_active {
        let def_label = format_context_tier_label(default_cw);
        if !presets
            .iter()
            .any(|(name, _, _, _)| name.eq_ignore_ascii_case(&def_label))
        {
            presets.push((
                def_label.clone(),
                default_cw,
                format!("Default cap ({def_label} context window)"),
                default_cw >= 1_000_000,
            ));
        }
    }

    if presets.is_empty() {
        return presets;
    }

    let full_label = {
        let candidate = format_context_tier_label(max_preset_cw);
        if presets.iter().any(|(name, tokens, _, _)| {
            name.eq_ignore_ascii_case(&candidate) && *tokens != max_preset_cw
        }) {
            format!("{}K", (u64::from(max_preset_cw) + 500) / 1_000)
        } else {
            candidate
        }
    };
    if !presets
        .iter()
        .any(|(name, _, _, _)| name.eq_ignore_ascii_case(&full_label))
    {
        presets.push((
            full_label.clone(),
            max_preset_cw,
            format!("Up to {full_label} context window"),
            max_preset_cw >= 1_000_000,
        ));
    }

    presets.sort_by_key(|(_, tokens, _, _)| *tokens);
    if presets.len() < 2 {
        presets.clear();
    }
    presets
}

fn build_checkpoint_config_json(usable_limit: u32, max_output_tokens: u32) -> String {
    let summary_max_out = max_output_tokens.clamp(1, 16_384).min(usable_limit.max(1));
    let token_threshold = 50_000u32
        .min(usable_limit / 2)
        .max(usable_limit.min(1_000));
    let max_user_requests: u32 = if usable_limit > 256_000 { 80 } else { 20 };
    json!({
        "strategy": "CHECKPOINT_STRATEGY_SAME_MODEL",
        "enabled": true,
        "maxTokenLimit": usable_limit,
        "tokenThreshold": token_threshold,
        "maxOverheadRatio": 0.15,
        "maxOutputTokens": summary_max_out,
        "maxUserRequests": max_user_requests,
        "includeConversationLog": false,
        "includeRunningTaskSnapshots": true,
        "includeSubagentSnapshots": true,
        "includeArtifactSnapshots": true,
        "useLastPlannerModel": true,
        "isSync": true,
        "useModelReportedTokenCount": true
    })
    .to_string()
}

fn apply_context_window_override(
    obj: &mut Map<String, Value>,
    model_context_window: u32,
    max_output_tokens: u32,
    global_cap: Option<u32>,
    cap_mode: ContextCapMode,
) {
    let (default_cw, max_preset_cw) =
        resolve_effective_context_windows(model_context_window, global_cap, cap_mode);
    let effective_out = max_output_tokens.min(default_cw.max(1)).max(1);
    let usable = compute_usable_context_limit(default_cw, effective_out);
    let effective_max = effective_model_max_tokens(max_preset_cw, effective_out);
    obj.insert("maxTokens".to_owned(), json!(effective_max));
    obj.insert("maxOutputTokens".to_owned(), json!(effective_out));

    let presets = build_context_window_presets_for(default_cw, max_preset_cw);
    let has_presets = !presets.is_empty();

    let exp_root = obj
        .entry("modelExperiments")
        .or_insert_with(|| json!({ "experiments": {} }));
    if !exp_root.is_object() {
        *exp_root = json!({ "experiments": {} });
    }
    if let Some(exp_root_obj) = exp_root.as_object_mut() {
        let exp_map = exp_root_obj
            .entry("experiments")
            .or_insert_with(|| Value::Object(Map::new()));
        if !exp_map.is_object() {
            *exp_map = Value::Object(Map::new());
        }
        if let Some(experiments) = exp_map.as_object_mut() {
            experiments.retain(|k, _| {
                k != CONTEXT_WINDOW_OPTIONS_KEY
                    && k != CHECKPOINT_VARIANT_KEY
                    && !k.starts_with(CHECKPOINTER_VARIANT_PREFIX)
            });
            experiments.insert(
                CHECKPOINTER_EXPERIMENT_KEY.to_owned(),
                json!({ "stringValue": build_checkpoint_config_json(usable, effective_out) }),
            );
            if has_presets {
                let mut opts = Vec::with_capacity(presets.len());
                for (name, tier_tokens, desc, expensive) in &presets {
                    let tier_usable = compute_usable_context_limit(*tier_tokens, effective_out);
                    experiments.insert(
                        format!("{CHECKPOINTER_VARIANT_PREFIX}context-window_{name}"),
                        json!({ "stringValue": build_checkpoint_config_json(tier_usable, effective_out) }),
                    );
                    let mut opt = json!({
                        "name": name,
                        "description": desc,
                    });
                    if *expensive
                        && let Some(opt_obj) = opt.as_object_mut()
                    {
                        opt_obj.insert("expensive".to_owned(), Value::Bool(true));
                    }
                    opts.push(opt);
                }
                if let Ok(opts_json) = serde_json::to_string(&json!({ "options": opts })) {
                    experiments.insert(
                        CONTEXT_WINDOW_OPTIONS_KEY.to_owned(),
                        json!({ "stringValue": opts_json }),
                    );
                }
            }
        }
    }

    // Ignore global/shared `checkpoint-variant` so Antigravity always resolves our checkpointer
    // config, and suppress inherited Google `context-window-options` when presets are absent.
    let ignore_val = obj
        .entry("ignoreExperimentNames")
        .or_insert_with(|| Value::Array(Vec::new()));
    if !ignore_val.is_array() {
        *ignore_val = Value::Array(Vec::new());
    }
    if let Some(ignore_arr) = ignore_val.as_array_mut() {
        ignore_arr.retain(|v| {
            v.as_str().is_none_or(|s| {
                s != CHECKPOINTER_EXPERIMENT_KEY
                    && !(has_presets && s == CONTEXT_WINDOW_OPTIONS_KEY)
                    && !s.starts_with(CHECKPOINTER_VARIANT_PREFIX)
            })
        });
        let push_if_missing = |arr: &mut Vec<Value>, name: &str| {
            if !arr.iter().any(|v| v.as_str() == Some(name)) {
                arr.push(Value::String(name.to_owned()));
            }
        };
        push_if_missing(ignore_arr, CHECKPOINT_VARIANT_KEY);
        if !has_presets {
            push_if_missing(ignore_arr, CONTEXT_WINDOW_OPTIONS_KEY);
        }
    }
}

fn resolve_target_token_limits(cfg: &BridgeConfig, model_id: &str) -> (u32, u32) {
    if let crate::routing::RouteDecision::Remote { chain, .. } =
        crate::routing::resolve_route(cfg, model_id, false)
        && let Some(primary) = chain.first()
    {
        return (primary.model.context_window, primary.model.max_output_tokens);
    }
    (200_000, 65_536)
}

#[allow(clippy::too_many_arguments)]
fn build_synthetic_model_entry(
    slot: &str,
    display_name: &str,
    recommended: bool,
    context_window: u32,
    max_output_tokens: u32,
    supports_images: bool,
    supports_thinking: bool,
    global_cap: Option<u32>,
    cap_mode: ContextCapMode,
) -> Value {
    let mut mime_types = Map::new();
    mime_types.insert("text/plain".to_owned(), Value::Bool(true));
    if supports_images {
        for mime in ["image/png", "image/jpeg", "image/webp", "image/gif"] {
            mime_types.insert(mime.to_owned(), Value::Bool(true));
        }
    }

    let mut entry = json!({
        "model": slot,
        "displayName": display_name,
        "recommended": recommended,
        "supportsImages": supports_images,
        "supportsThinking": supports_thinking,
        "supportsThoughtCirculation": supports_thinking,
        "supportsVideo": false,
        "supportedMimeTypes": mime_types,
        "apiProvider": "API_PROVIDER_GOOGLE_GEMINI",
        "modelProvider": "MODEL_PROVIDER_GOOGLE",
        "tokenizerType": "LLAMA_WITH_SPECIAL",
        "quotaInfo": { "remainingFraction": 1.0 }
    });
    if let Some(obj) = entry.as_object_mut() {
        apply_context_window_override(obj, context_window, max_output_tokens, global_cap, cap_mode);
    }
    entry
}

fn attach_provider_and_icon(entry: &mut Value, model_provider: &str, icon_details: Option<&Value>) {
    let Some(obj) = entry.as_object_mut() else {
        return;
    };
    obj.insert("modelProvider".to_owned(), Value::String(model_provider.to_owned()));
    if let Some(icon) = icon_details {
        obj.insert("iconDetails".to_owned(), icon.clone());
    }
}

/// Return `true` for internal/background helper models that should not clutter the main chat picker.
#[must_use]
pub fn is_background_model(model_id: &str) -> bool {
    let raw = model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase();
    let leaf = raw.rsplit('/').next().unwrap_or(&raw);
    leaf.contains("flash-lite")
        || leaf.contains("-tiered")
        || leaf.starts_with("tab_")
        || leaf.ends_with("-sonar")
        || leaf.contains("embedding")
        || leaf == "gemini-2.5-flash"
        || leaf == "gemini-2.5-flash-thinking"
        || leaf == "gemini-3-flash"
        || leaf == "gemini-flash-worker-agy"
}

/// Extract native model entries `(id, display_name, is_in_picker_sorts)` from an upstream catalog response.
#[must_use]
pub fn extract_native_catalog_models(doc: &Value) -> Vec<(String, String, bool)> {
    let mut sort_ids = HashSet::new();
    if let Some(sorts) = doc.get("agentModelSorts").and_then(Value::as_array) {
        for sort in sorts {
            if let Some(groups) = sort.get("groups").and_then(Value::as_array) {
                for g in groups {
                    if let Some(ids) = g.get("modelIds").and_then(Value::as_array) {
                        for id in ids.iter().filter_map(Value::as_str) {
                            sort_ids.insert(id.to_ascii_lowercase());
                        }
                    }
                }
            }
        }
    }

    let mut out = Vec::new();
    if let Some(models_obj) = doc.get("models").and_then(Value::as_object) {
        for (id, entry) in models_obj {
            if id.starts_with("custom-") || is_disabled_model_id(id) || is_entry_disabled(entry) {
                continue;
            }
            let display = entry
                .get("displayName")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_owned();
            let in_picker = sort_ids.contains(&id.to_ascii_lowercase()) && !is_background_model(id);
            out.push((id.clone(), display, in_picker));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn is_valid_thinking_level(val: &Value) -> bool {
    if let Some(n) = val.as_u64() {
        return n > 0;
    }
    if let Some(s) = val.as_str() {
        let trimmed = s.trim();
        return !trimmed.is_empty()
            && !trimmed.eq_ignore_ascii_case("UNSPECIFIED")
            && !trimmed.eq_ignore_ascii_case("THINKING_LEVEL_UNSPECIFIED");
    }
    false
}

fn learn_google_thinking_levels(models_obj: &Map<String, Value>) -> HashMap<&'static str, Value> {
    let mut learned: HashMap<&'static str, Value> = HashMap::new();
    for pass_disabled in [false, true] {
        for (key, entry) in models_obj {
            if is_entry_disabled(entry) != pass_disabled {
                continue;
            }
            let clean_key = key.trim().trim_start_matches("models/");
            if clean_key.to_ascii_lowercase().starts_with("custom-") {
                continue;
            }
            let Some((_, meta)) = parse_slug_effort(clean_key) else {
                continue;
            };
            let Some(level) = entry.get("thinkingLevel").filter(|v| is_valid_thinking_level(v)) else {
                continue;
            };
            learned.entry(meta.suffix).or_insert_with(|| level.clone());
        }
    }
    learned
}

fn infer_model_provider(model_id: &str) -> &'static str {
    let norm = model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase();
    if norm.contains("claude") {
        "MODEL_PROVIDER_ANTHROPIC"
    } else if norm.starts_with("gpt")
        || norm.starts_with("o1")
        || norm.starts_with("o3")
        || norm.starts_with("o4")
        || norm.contains("openai")
        || norm.contains("chatgpt")
    {
        "MODEL_PROVIDER_OPENAI"
    } else if norm.contains("grok") || norm.contains("xai") {
        "MODEL_PROVIDER_XAI"
    } else if norm.contains("deepseek") {
        "MODEL_PROVIDER_DEEPSEEK"
    } else if norm.contains("glm") {
        "MODEL_PROVIDER_GLM"
    } else if norm.contains("kimi") {
        "MODEL_PROVIDER_KIMI"
    } else {
        "MODEL_PROVIDER_GOOGLE"
    }
}

fn is_valid_icon_details(val: &Value) -> bool {
    let Some(obj) = val.as_object() else {
        return false;
    };
    let has_non_empty = |k: &str| {
        obj.get(k)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };
    has_non_empty("uri") || has_non_empty("darkUri")
}

fn canonical_icon_base(clean_lower: &str) -> String {
    let stripped = clean_lower.strip_suffix("-disabled").unwrap_or(clean_lower);
    parse_slug_effort(stripped).map_or_else(|| stripped.to_owned(), |(prefix, _)| prefix.to_owned())
}

fn svg_data_uri(svg: &str) -> String {
    let mut out = String::with_capacity(svg.len() + 32);
    out.push_str("data:image/svg+xml;utf8,");
    for byte in svg.as_bytes() {
        match *byte {
            b'<' => out.push_str("%3C"),
            b'>' => out.push_str("%3E"),
            b'"' => out.push_str("%22"),
            b'#' => out.push_str("%23"),
            b' ' => out.push_str("%20"),
            b'%' => out.push_str("%25"),
            b => out.push(char::from(b)),
        }
    }
    out
}

fn make_svg_icon(light_svg: &str, dark_svg: Option<&str>) -> Value {
    let uri = svg_data_uri(light_svg);
    let dark_uri = dark_svg.map_or_else(|| uri.clone(), svg_data_uri);
    json!({
        "uri": uri,
        "darkUri": dark_uri
    })
}

fn dual_tone_svg_icon(svg_with_stroke_placeholder: &str) -> Value {
    let light = svg_with_stroke_placeholder.replace("{COLOR}", "#111827");
    let dark = svg_with_stroke_placeholder.replace("{COLOR}", "#F3F4F6");
    make_svg_icon(&light, Some(&dark))
}

fn default_provider_icon(provider: &str) -> Option<Value> {
    match provider {
        "MODEL_PROVIDER_ANTHROPIC" => Some(make_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><g stroke="#D97757" stroke-width="2.2" stroke-linecap="round"><line x1="12" y1="3" x2="12" y2="21"/><line x1="3" y1="12" x2="21" y2="12"/><line x1="5.6" y1="5.6" x2="18.4" y2="18.4"/><line x1="18.4" y1="5.6" x2="5.6" y2="18.4"/><line x1="8.5" y1="3.7" x2="15.5" y2="20.3"/><line x1="20.3" y1="8.5" x2="3.7" y2="15.5"/></g></svg>"##,
            None,
        )),
        "MODEL_PROVIDER_OPENAI" => Some(dual_tone_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{COLOR}" stroke-width="1.8" stroke-linejoin="round"><polygon points="12,3 19.8,7.5 19.8,16.5 12,21 4.2,16.5 4.2,7.5"/><circle cx="12" cy="12" r="3.4"/><path d="M12 3v5.6M19.8 7.5l-4.8 2.8M19.8 16.5L15 13.7M12 21v-5.6M4.2 16.5l4.8-2.8M4.2 7.5L9 10.3"/></svg>"##,
        )),
        "MODEL_PROVIDER_XAI" => Some(dual_tone_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="{COLOR}" stroke-width="2.4" stroke-linecap="round"><path d="M4.5 19.5L19.5 4.5M5 5l5.5 6.5M19 19l-5.5-6.5"/></svg>"##,
        )),
        "MODEL_PROVIDER_DEEPSEEK" => Some(make_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none"><path d="M12 3c2 4.5 4.5 7 9 9-4.5 2-7 4.5-9 9-2-4.5-4.5-7-9-9 4.5-2 7-4.5 9-9z" fill="#4D6BFE"/></svg>"##,
            None,
        )),
        "MODEL_PROVIDER_GLM" => Some(make_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#3B82F6" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><polygon points="12,3.5 19.5,7.8 19.5,16.2 12,20.5 4.5,16.2 4.5,7.8"/><path d="M12 12h7.5M12 12v8.5"/></svg>"##,
            None,
        )),
        "MODEL_PROVIDER_KIMI" => Some(make_svg_icon(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#6366F1"><path d="M15.5 3.8a8.6 8.6 0 1 0 4.7 13.7A7.2 7.2 0 0 1 15.5 3.8z"/><circle cx="17.8" cy="7.2" r="1.8"/></svg>"##,
            None,
        )),
        _ => None,
    }
}

fn merge_icon_map(dst: &mut HashMap<String, Value>, src: &HashMap<String, Value>) -> bool {
    let mut changed = false;
    for (key, value) in src {
        if is_valid_icon_details(value) && dst.get(key) != Some(value) {
            dst.insert(key.clone(), value.clone());
            changed = true;
        }
    }
    changed
}

/// Persisted `iconDetails` lookup tables learned from Google Cloud Code catalog responses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LearnedIcons {
    pub by_exact: HashMap<String, Value>,
    pub by_base: HashMap<String, Value>,
    pub by_provider: HashMap<String, Value>,
}

impl LearnedIcons {
    /// Overlay valid icon entries from `newer`, returning `true` when any mapping changed.
    pub fn merge_from(&mut self, newer: &Self) -> bool {
        let c1 = merge_icon_map(&mut self.by_exact, &newer.by_exact);
        let c2 = merge_icon_map(&mut self.by_base, &newer.by_base);
        let c3 = merge_icon_map(&mut self.by_provider, &newer.by_provider);
        c1 || c2 || c3
    }

    fn resolve(&self, norm_id: &str, provider: &str) -> Option<Value> {
        self.by_exact
            .get(norm_id)
            .filter(|v| is_valid_icon_details(v))
            .or_else(|| {
                self.by_base
                    .get(&canonical_icon_base(norm_id))
                    .filter(|v| is_valid_icon_details(v))
            })
            .or_else(|| {
                self.by_provider
                    .get(provider)
                    .filter(|v| is_valid_icon_details(v))
            })
            .cloned()
            .or_else(|| default_provider_icon(provider))
    }
}

fn learn_google_icons(models_obj: &Map<String, Value>) -> LearnedIcons {
    let mut learned = LearnedIcons::default();
    for pass_disabled in [false, true] {
        for (key, entry) in models_obj {
            if is_entry_disabled(entry) != pass_disabled {
                continue;
            }
            let clean = key.trim().trim_start_matches("models/").to_ascii_lowercase();
            if clean.starts_with("custom-") {
                continue;
            }
            let Some(icon) = entry.get("iconDetails").filter(|v| is_valid_icon_details(v)) else {
                continue;
            };
            let stripped = clean.strip_suffix("-disabled").unwrap_or(&clean);
            learned
                .by_exact
                .entry(stripped.to_owned())
                .or_insert_with(|| icon.clone());
            learned
                .by_base
                .entry(canonical_icon_base(stripped))
                .or_insert_with(|| icon.clone());

            let inferred = infer_model_provider(stripped);
            let provider = if inferred != "MODEL_PROVIDER_GOOGLE" {
                inferred
            } else {
                entry
                    .get("modelProvider")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && *s != "MODEL_PROVIDER_UNSPECIFIED")
                    .unwrap_or("MODEL_PROVIDER_GOOGLE")
            };
            learned
                .by_provider
                .entry(provider.to_owned())
                .or_insert_with(|| icon.clone());
        }
    }
    learned
}

/// Inject enabled picker models and optional `groupedModels` submenus into `/v1internal:fetchAvailableModels`.
#[cfg(test)]
pub fn merge_catalog(doc: &mut Value, cfg: &BridgeConfig) -> HashMap<String, String> {
    merge_catalog_with_icons(doc, cfg, None, None).0
}

/// Inject enabled picker models and optional `groupedModels` submenus while applying cached
/// Google-learned `iconDetails` (plus built-in SVG fallbacks), reusing persisted sticky slots
/// when still free, and returning newly learned icons.
pub fn merge_catalog_with_icons(
    doc: &mut Value,
    cfg: &BridgeConfig,
    cached_icons: Option<&LearnedIcons>,
    existing_slots: Option<&HashMap<String, String>>,
) -> (HashMap<String, String>, LearnedIcons) {
    let Some(root) = doc.as_object_mut() else {
        return (HashMap::new(), LearnedIcons::default());
    };

    let models_snapshot = root.get("models").and_then(Value::as_object);
    let learned_thinking_levels = models_snapshot
        .map(learn_google_thinking_levels)
        .unwrap_or_default();
    let live_icons = models_snapshot.map(learn_google_icons).unwrap_or_default();
    let mut effective_icons = cached_icons.cloned().unwrap_or_default();
    effective_icons.merge_from(&live_icons);

    strip_disabled_catalog_entries(root);
    prune_unmatched_remote_catalog_entries(root, cfg);

    let models_map = root
        .entry("models")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(models_obj) = models_map.as_object_mut() else {
        return (HashMap::new(), live_icons);
    };

    let mut used_slots = HashSet::new();
    let mut used_labels = HashSet::new();
    let mut native_model_keys: HashMap<String, String> = HashMap::new();
    for (key, entry) in models_obj.iter() {
        if !is_entry_disabled(entry) {
            native_model_keys.insert(
                key.trim().trim_start_matches("models/").to_ascii_lowercase(),
                key.clone(),
            );
        }
        if let Some(slot) = entry.get("model").and_then(Value::as_str) {
            used_slots.insert(slot.trim().to_ascii_uppercase());
        }
        if !is_entry_disabled(entry)
            && let Some(name) = entry.get("displayName").and_then(Value::as_str)
        {
            used_labels.insert(name.trim().to_ascii_lowercase());
        }
    }

    let enabled_remotes: HashSet<&str> = cfg
        .remotes
        .iter()
        .filter(|r| r.enabled)
        .map(|r| r.id.as_str())
        .collect();
    let mut promoted_native_keys: Vec<String> = Vec::new();
    let mut picker_models: Vec<&CustomModelConfig> = Vec::new();

    for m in &cfg.models {
        if !m.enabled || !enabled_remotes.contains(m.remote_id.as_str()) {
            continue;
        }
        let has_native_role = !m.native_roles.is_empty();
        let norm = m
            .upstream_model
            .trim()
            .trim_start_matches("models/")
            .to_ascii_lowercase();
        if is_disabled_model_id(&norm) || is_disabled_model_id(&m.id) {
            continue;
        }
        let is_worker = is_native_worker_id(&norm);
        if !m.show_in_picker && !has_native_role && !is_worker {
            continue;
        }
        if cfg.master_mode == MasterMode::Remote
            && cfg.hide_mapped_duplicates_in_picker
            && cfg.auto_map_native
            && let Some(native_key) = native_model_keys.get(&norm)
            && matches!(
                crate::routing::resolve_route(cfg, &norm, false),
                crate::routing::RouteDecision::Remote { .. }
            )
        {
            // Keep the native entry deduplicated, but promote it into agentModelSorts when opted into
            // Orchestrator/Executor so Antigravity's role dropdowns actually list it.
            if has_native_role {
                promoted_native_keys.push(native_key.clone());
            }
            continue;
        }
        if !has_native_role && !is_worker && cfg.hide_background_in_picker && is_background_model(&m.upstream_model) {
            continue;
        }
        picker_models.push(m);
    }

    for native_key in &promoted_native_keys {
        if let Some(obj) = models_obj.get_mut(native_key).and_then(Value::as_object_mut) {
            obj.insert("recommended".to_owned(), Value::Bool(true));
        }
    }

    let mut sticky_by_model: HashMap<&str, (u32, String)> = HashMap::new();
    if let Some(saved) = existing_slots {
        for (slot_key, model_id) in saved {
            if let Some((num, upper)) = parse_allocatable_placeholder(slot_key)
                && !used_slots.contains(&upper)
            {
                sticky_by_model
                    .entry(model_id.as_str())
                    .and_modify(|cur| {
                        if num < cur.0 {
                            *cur = (num, upper.clone());
                        }
                    })
                    .or_insert((num, upper));
            }
        }
    }

    // Scan ALL enabled models (not just `picker_models`) so explicit effort variants deduplicated
    // into native entries by `hide_mapped_duplicates_in_picker` still suppress conflicting virtual
    // thinking-level slots on a bare base model (matching `opted_in_role_ids` & `routing.rs`).
    let mut explicit_effort_groups: HashSet<String> = HashSet::new();
    for model in &cfg.models {
        if !model.enabled
            || !enabled_remotes.contains(model.remote_id.as_str())
            || is_disabled_model_id(&model.id)
            || is_disabled_model_id(&model.upstream_model)
        {
            continue;
        }
        let norm = crate::routing::strip_models_prefix(&model.upstream_model).to_ascii_lowercase();
        if is_native_orchestrator_id(&norm) || is_native_worker_id(&norm) {
            continue;
        }
        let slug = catalog_slug(model);
        if let Some((prefix, _)) = parse_slug_effort(&slug) {
            explicit_effort_groups.insert(resolved_effort_group_slug(model, prefix));
        }
    }

    struct PlannedPickerEntry<'a> {
        model: &'a CustomModelConfig,
        norm: String,
        is_worker: bool,
        is_agent_native: bool,
        slug: String,
        slot_target: String,
        virtual_effort: Option<(String, EffortMeta)>,
    }

    let mut planned: Vec<PlannedPickerEntry<'_>> = Vec::with_capacity(picker_models.len());
    let mut seen_planned_slugs: HashSet<String> = HashSet::with_capacity(picker_models.len());
    for model in &picker_models {
        let norm = crate::routing::strip_models_prefix(&model.upstream_model).to_ascii_lowercase();
        let is_orch = is_native_orchestrator_id(&norm);
        let is_worker = is_native_worker_id(&norm);
        let is_agent_native = is_orch || is_worker;
        let base_slug = if is_agent_native {
            norm.clone()
        } else {
            catalog_slug(model)
        };

        let virtual_group_key = resolved_effort_group_slug(model, &base_slug);
        let virtual_metas = if cfg.group_thinking_levels
            && model.supports_thinking
            && !is_agent_native
            && parse_slug_effort(&base_slug).is_none()
            && !explicit_effort_groups.contains(&virtual_group_key)
        {
            resolve_thinking_level_metas(&model.thinking_levels)
        } else {
            Vec::new()
        };

        if virtual_metas.len() >= 2 {
            for meta in virtual_metas {
                let slug = format!("{virtual_group_key}-{}", meta.suffix);
                if !seen_planned_slugs.insert(slug.clone()) {
                    tracing::warn!(
                        model_id = %model.id,
                        slug = %slug,
                        "skipping duplicate virtual catalog slug collision"
                    );
                    continue;
                }
                planned.push(PlannedPickerEntry {
                    model,
                    norm: norm.clone(),
                    is_worker: false,
                    is_agent_native: false,
                    slug,
                    slot_target: encode_slot_target(&model.id, Some(meta.suffix)),
                    virtual_effort: Some((virtual_group_key.clone(), meta)),
                });
            }
        } else {
            // When an explicit effort variant sets `effort_group`, align the published `models`
            // key with `{group_key}-{suffix}` so Antigravity's `groupedModels` lookup finds it.
            let final_slug = if !is_agent_native
                && let Some((prefix, meta)) = parse_slug_effort(&base_slug)
            {
                let group_key = resolved_effort_group_slug(model, prefix);
                format!("{group_key}-{}", meta.suffix)
            } else {
                base_slug
            };
            if !seen_planned_slugs.insert(final_slug.clone()) {
                tracing::warn!(
                    model_id = %model.id,
                    slug = %final_slug,
                    "skipping duplicate catalog slug collision"
                );
                continue;
            }
            planned.push(PlannedPickerEntry {
                model,
                norm,
                is_worker,
                is_agent_native,
                slug: final_slug,
                slot_target: model.id.clone(),
                virtual_effort: None,
            });
        }
    }

    // Two-pass allocation keeps existing sticky/preferred slots from being stolen by newly added models.
    let mut resolved_slots: Vec<Option<String>> = vec![None; planned.len()];
    for (idx, item) in planned.iter().enumerate() {
        if item.is_agent_native
            && let Some(pref) = preferred_native_slot(&item.norm)
            && used_slots.insert(pref.to_owned())
        {
            resolved_slots[idx] = Some(pref.to_owned());
        } else if let Some((_, sticky)) = sticky_by_model.get(item.slot_target.as_str())
            && used_slots.insert(sticky.clone())
        {
            resolved_slots[idx] = Some(sticky.clone());
        }
    }
    for slot_opt in &mut resolved_slots {
        if slot_opt.is_none() {
            *slot_opt = next_free_placeholder(&mut used_slots);
        }
    }

    let mut assigned_slots: HashMap<String, String> = HashMap::with_capacity(planned.len());
    let mut injected_keys: HashSet<String> = HashSet::new();
    let mut added_slugs = Vec::with_capacity(planned.len() + promoted_native_keys.len() + 2);
    added_slugs.extend(promoted_native_keys);
    let mut variant_meta: Vec<VariantEntry<'_>> = Vec::with_capacity(planned.len());

    for (item, slot_opt) in planned.into_iter().zip(resolved_slots) {
        let model = item.model;
        let Some(slot) = slot_opt else {
            tracing::warn!(
                model_id = %model.id,
                slug = %item.slug,
                "placeholder slot pool exhausted; dropping model from Cloud Code catalog"
            );
            continue;
        };
        if !item.is_agent_native {
            assigned_slots.insert(slot.to_ascii_lowercase(), item.slot_target);
        }

        let is_virtual = item.virtual_effort.is_some();
        let parsed = if let Some(virt) = item.virtual_effort {
            Some(virt)
        } else if item.is_agent_native {
            None
        } else {
            parse_slug_effort(&item.slug)
                .map(|(prefix, meta)| (resolved_effort_group_slug(model, prefix), meta))
        };

        let mut display = model.display_name.trim().to_owned();
        if display.is_empty() {
            display.clone_from(&model.upstream_model);
        }
        if is_virtual
            && let Some((_, meta)) = &parsed
        {
            let clean_base = strip_display_effort(&display);
            let base = if clean_base.is_empty() {
                model.upstream_model.trim()
            } else {
                clean_base.as_str()
            };
            display = format!("{base} ({})", meta.display_name);
        }
        if !item.is_agent_native && used_labels.contains(&display.to_ascii_lowercase()) {
            let base_disp = display.clone();
            display = format!("{base_disp} (Remote)");
            let mut dup_idx = 2u32;
            while used_labels.contains(&display.to_ascii_lowercase()) {
                display = format!("{base_disp} (Remote #{dup_idx})");
                dup_idx += 1;
            }
        }
        used_labels.insert(display.to_ascii_lowercase());

        let provider = infer_model_provider(&item.norm);
        let icon_details = effective_icons.resolve(&item.norm, provider);
        let mut entry = build_synthetic_model_entry(
            &slot,
            &display,
            !item.is_worker,
            model.context_window,
            model.max_output_tokens,
            model.supports_images,
            model.supports_thinking,
            cfg.global_max_context_window,
            cfg.global_context_cap_mode,
        );
        attach_provider_and_icon(&mut entry, provider, icon_details.as_ref());
        if model.supports_thinking
            && let Some((_, meta)) = &parsed
            && let Some(obj) = entry.as_object_mut()
        {
            let level = learned_thinking_levels
                .get(meta.suffix)
                .cloned()
                .unwrap_or_else(|| json!(meta.thinking_level));
            obj.insert("thinkingLevel".to_owned(), level);
            obj.insert("supportsThinking".to_owned(), Value::Bool(true));
            obj.insert("supportsThoughtCirculation".to_owned(), Value::Bool(true));
        }

        if item.is_agent_native {
            injected_keys.insert(item.slug.to_ascii_lowercase());
        }
        models_obj.insert(item.slug.clone(), entry);
        if !item.is_worker || !model.native_roles.is_empty() {
            added_slugs.push(item.slug);
        }
        variant_meta.push(VariantEntry {
            model,
            group_and_effort: if model.supports_thinking { parsed } else { None },
        });
    }

    // Ensure native Orchestrator & Worker catalog entries exist when upstream omits them
    // and the user configured Orchestrator/Worker rules or opted-in native roles.
    let has_active_orch = models_obj
        .iter()
        .any(|(k, v)| is_native_orchestrator_id(k) && !is_entry_disabled(v));
    let has_exact_orch = models_obj
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("gemini-pro-orchestrator") && !is_entry_disabled(v));
    let orch_rule_active = has_matching_remote_rule(cfg, "gemini-pro-orchestrator");
    let orch_role_active = has_enabled_role(cfg, NativeRole::Orchestrator);
    let wants_orch = orch_rule_active || orch_role_active;

    if (wants_orch && !has_active_orch) || (orch_rule_active && !has_exact_orch) {
        if let Some(slot) = preferred_native_slot("gemini-pro-orchestrator")
            .filter(|s| used_slots.insert((*s).to_owned()))
            .map(ToOwned::to_owned)
            .or_else(|| next_free_placeholder(&mut used_slots))
        {
            let (orch_cw, orch_out) = resolve_target_token_limits(cfg, "gemini-pro-orchestrator");
            let mut entry = build_synthetic_model_entry(
                &slot,
                "Orchestrator (Carbon)",
                true,
                orch_cw,
                orch_out,
                true,
                true,
                cfg.global_max_context_window,
                cfg.global_context_cap_mode,
            );
            attach_provider_and_icon(
                &mut entry,
                "MODEL_PROVIDER_GOOGLE",
                effective_icons
                    .resolve("gemini-pro-orchestrator", "MODEL_PROVIDER_GOOGLE")
                    .as_ref(),
            );
            models_obj.insert("gemini-pro-orchestrator".to_owned(), entry);
            injected_keys.insert("gemini-pro-orchestrator".to_owned());
            added_slugs.insert(0, "gemini-pro-orchestrator".to_owned());
        } else {
            tracing::warn!(
                slug = "gemini-pro-orchestrator",
                "placeholder slot pool exhausted; dropping fallback orchestrator entry"
            );
        }
    }

    let has_active_worker = models_obj
        .iter()
        .any(|(k, v)| is_native_worker_id(k) && !is_entry_disabled(v));
    let wants_worker = wants_orch
        || has_matching_remote_rule(cfg, "gemini-flash-worker-agy")
        || has_enabled_role(cfg, NativeRole::Executor);
    if wants_worker && !has_active_worker {
        if let Some(slot) = preferred_native_slot("gemini-flash-worker-agy")
            .filter(|s| used_slots.insert((*s).to_owned()))
            .map(ToOwned::to_owned)
            .or_else(|| next_free_placeholder(&mut used_slots))
        {
            let (worker_cw, worker_out) = resolve_target_token_limits(cfg, "gemini-flash-worker-agy");
            let mut entry = build_synthetic_model_entry(
                &slot,
                "Gemini 4 Hydrogen (Orchestrator)",
                false,
                worker_cw,
                worker_out,
                true,
                true,
                cfg.global_max_context_window,
                cfg.global_context_cap_mode,
            );
            attach_provider_and_icon(
                &mut entry,
                "MODEL_PROVIDER_GOOGLE",
                effective_icons
                    .resolve("gemini-flash-worker-agy", "MODEL_PROVIDER_GOOGLE")
                    .as_ref(),
            );
            models_obj.insert("gemini-flash-worker-agy".to_owned(), entry);
            injected_keys.insert("gemini-flash-worker-agy".to_owned());
        } else {
            tracing::warn!(
                slug = "gemini-flash-worker-agy",
                "placeholder slot pool exhausted; dropping fallback worker entry"
            );
        }
    }

    normalize_remote_routed_quota(models_obj, cfg, &injected_keys);

    if !added_slugs.is_empty() {
        append_to_agent_model_sorts(root, &added_slugs);

        if cfg.group_thinking_levels {
            inject_grouped_models(root, &variant_meta);
        }
    }

    repair_default_model_ids(root);

    (assigned_slots, live_icons)
}

fn has_enabled_remote_picker_model(cfg: &BridgeConfig) -> bool {
    let enabled_remotes: HashSet<&str> = cfg
        .remotes
        .iter()
        .filter(|r| r.enabled)
        .map(|r| r.id.as_str())
        .collect();
    cfg.models.iter().any(|m| {
        if !m.enabled || !enabled_remotes.contains(m.remote_id.as_str()) {
            return false;
        }
        let norm = m
            .upstream_model
            .trim()
            .trim_start_matches("models/")
            .to_ascii_lowercase();
        !is_disabled_model_id(&norm)
            && !is_disabled_model_id(&m.id)
            && !is_background_model(&norm)
            && !crate::routing::is_non_text_model(&norm)
    })
}

/// Pre-checked helper avoiding repeated `has_enabled_remote_picker_model` scans inside tight loops.
#[must_use]
pub fn is_hidden_by_remote_mirror_prechecked(
    cfg: &BridgeConfig,
    model_id: &str,
    mirror_active: bool,
) -> bool {
    if !mirror_active {
        return false;
    }
    let norm = crate::routing::strip_models_prefix(model_id).to_ascii_lowercase();
    if norm.is_empty()
        || norm.starts_with("custom-")
        || is_disabled_model_id(&norm)
        || is_background_model(&norm)
        || crate::routing::is_non_text_model(&norm)
        || is_native_orchestrator_id(&norm)
        || is_native_worker_id(&norm)
    {
        return false;
    }
    let decision = crate::routing::resolve_route(cfg, &norm, false);
    matches!(decision, crate::routing::RouteDecision::Remote { .. })
        && crate::routing::classify_native_match(cfg, &norm, &decision) == "fallback"
}

/// Return `true` when remote catalog mirroring is currently active (Remote mode + toggle + >=1 remote picker model).
#[must_use]
pub fn is_remote_mirror_active(cfg: &BridgeConfig) -> bool {
    cfg.master_mode == MasterMode::Remote
        && cfg.mirror_remote_catalog
        && has_enabled_remote_picker_model(cfg)
}

/// Return `true` when `mirror_remote_catalog` hides a Google-only chat model from Antigravity's
/// picker because no enabled remote provides an exact 1:1 match and no manual/Account override applies.
#[cfg(test)]
#[must_use]
pub fn is_hidden_by_remote_mirror(cfg: &BridgeConfig, model_id: &str) -> bool {
    is_hidden_by_remote_mirror_prechecked(cfg, model_id, is_remote_mirror_active(cfg))
}

fn prune_unmatched_remote_catalog_entries(root: &mut Map<String, Value>, cfg: &BridgeConfig) {
    if !is_remote_mirror_active(cfg) {
        return;
    }
    let pruned_ids: HashSet<String> = root
        .get("models")
        .and_then(Value::as_object)
        .map(|models_obj| {
            models_obj
                .iter()
                .filter(|(id, entry)| {
                    !is_entry_disabled(entry) && is_hidden_by_remote_mirror_prechecked(cfg, id, true)
                })
                .map(|(id, _)| id.to_ascii_lowercase())
                .collect()
        })
        .unwrap_or_default();
    if pruned_ids.is_empty() {
        return;
    }

    if let Some(models_obj) = root.get_mut("models").and_then(Value::as_object_mut) {
        models_obj.retain(|id, _| !pruned_ids.contains(&id.to_ascii_lowercase()));
    }
    if let Some(sorts) = root.get_mut("agentModelSorts").and_then(Value::as_array_mut) {
        for sort in sorts {
            let Some(groups) = sort.get_mut("groups").and_then(Value::as_array_mut) else {
                continue;
            };
            for group in groups {
                if let Some(ids) = group.get_mut("modelIds").and_then(Value::as_array_mut) {
                    ids.retain(|id| {
                        id.as_str()
                            .is_none_or(|s| !pruned_ids.contains(&s.to_ascii_lowercase()))
                    });
                }
            }
        }
    }
    if let Some(grouped) = root.get_mut("groupedModels").and_then(Value::as_object_mut) {
        let mut drop_groups: Vec<String> = Vec::new();
        for (group_key, group_val) in grouped.iter_mut() {
            let group_lower = group_key.to_ascii_lowercase();
            if pruned_ids.contains(&group_lower) {
                drop_groups.push(group_key.clone());
                continue;
            }
            let Some(group_obj) = group_val.as_object_mut() else {
                continue;
            };
            let Some(levels) = group_obj
                .get_mut("supportedThinkingLevels")
                .and_then(Value::as_array_mut)
            else {
                continue;
            };
            let before = levels.len();
            levels.retain(|lvl| {
                lvl.get("thinkingSuffix")
                    .and_then(Value::as_str)
                    .is_none_or(|suffix| {
                        let member = format!("{group_lower}-{}", suffix.trim().to_ascii_lowercase());
                        !pruned_ids.contains(&member)
                    })
            });
            if levels.len() == before {
                continue;
            }
            if levels.len() < 2 {
                drop_groups.push(group_key.clone());
                continue;
            }
            let remaining: Vec<String> = levels
                .iter()
                .filter_map(|lvl| lvl.get("thinkingSuffix").and_then(Value::as_str))
                .map(ToOwned::to_owned)
                .collect();
            let current_default = group_obj
                .get("defaultThinkingSuffix")
                .and_then(Value::as_str)
                .unwrap_or("");
            if !remaining
                .iter()
                .any(|s| s.eq_ignore_ascii_case(current_default))
            {
                let next_default = remaining
                    .iter()
                    .find(|s| s.eq_ignore_ascii_case("high"))
                    .or_else(|| remaining.iter().find(|s| s.eq_ignore_ascii_case("medium")))
                    .or_else(|| remaining.first())
                    .cloned();
                if let Some(def) = next_default {
                    group_obj.insert("defaultThinkingSuffix".to_owned(), Value::String(def));
                }
            }
        }
        for key in drop_groups {
            grouped.remove(&key);
        }
    }
}

fn repair_default_model_ids(root: &mut Map<String, Value>) {
    let surviving_keys: HashSet<String> = root
        .get("models")
        .and_then(Value::as_object)
        .map(|m| m.keys().map(|k| k.to_ascii_lowercase()).collect())
        .unwrap_or_default();
    if surviving_keys.is_empty() {
        return;
    }
    let first_picker = root
        .get("agentModelSorts")
        .and_then(Value::as_array)
        .and_then(|sorts| {
            sorts.iter().find_map(|sort| {
                sort.get("groups")
                    .and_then(Value::as_array)
                    .and_then(|groups| {
                        groups.iter().find_map(|g| {
                            g.get("modelIds").and_then(Value::as_array).and_then(|ids| {
                                ids.iter()
                                    .filter_map(Value::as_str)
                                    .find(|id| surviving_keys.contains(&id.to_ascii_lowercase()))
                                    .map(ToOwned::to_owned)
                            })
                        })
                    })
            })
        });
    let Some(replacement) = first_picker else {
        return;
    };
    for field in ["defaultAgentModelId", "defaultModelId"] {
        if let Some(cur) = root.get(field).and_then(Value::as_str)
            && !surviving_keys.contains(&cur.to_ascii_lowercase())
        {
            root.insert(field.to_owned(), Value::String(replacement.clone()));
        }
    }
}

fn normalize_remote_routed_quota(
    models_obj: &mut Map<String, Value>,
    cfg: &BridgeConfig,
    injected_keys: &HashSet<String>,
) {
    for (key, entry) in models_obj.iter_mut() {
        let key_lower = key.trim().to_ascii_lowercase();
        if is_entry_disabled(entry)
            || key_lower.starts_with("custom-")
            || injected_keys.contains(&key_lower)
        {
            continue;
        }
        let Some(obj) = entry.as_object_mut() else {
            continue;
        };
        if let crate::routing::RouteDecision::Remote { chain, .. } =
            crate::routing::resolve_route(cfg, key, false)
        {
            obj.insert("quotaInfo".to_owned(), json!({ "remainingFraction": 1.0 }));
            obj.remove("isExhausted");
            obj.remove("disabledReason");
            if let Some(primary) = chain.first() {
                apply_context_window_override(
                    obj,
                    primary.model.context_window,
                    primary.model.max_output_tokens,
                    cfg.global_max_context_window,
                    cfg.global_context_cap_mode,
                );
            }
        } else if let Some(cap) = cfg.global_max_context_window.filter(|&c| c > 0) {
            // When the user explicitly sets a global context ceiling, also constrain native
            // Google Account models whose advertised context exceeds `cap`.
            let native_cw = obj
                .get("maxTokens")
                .and_then(Value::as_u64)
                .and_then(|v| u32::try_from(v).ok())
                .unwrap_or(0);
            if native_cw > cap {
                let native_out = obj
                    .get("maxOutputTokens")
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .filter(|&v| v > 0)
                    .unwrap_or_else(|| 65_536u32.min(native_cw / 2).max(1_024));
                apply_context_window_override(
                    obj,
                    native_cw,
                    native_out,
                    Some(cap),
                    cfg.global_context_cap_mode,
                );
            }
        }
    }
}

fn inject_grouped_models(root: &mut Map<String, Value>, variants: &[VariantEntry<'_>]) {
    let mut buckets: BTreeMap<String, Vec<GroupedVariant<'_>>> = BTreeMap::new();
    for entry in variants {
        if let Some((group_slug, meta)) = &entry.group_and_effort {
            buckets
                .entry(group_slug.clone())
                .or_default()
                .push(GroupedVariant {
                    model: entry.model,
                    meta: *meta,
                });
        }
    }

    let valid: Vec<(String, Vec<GroupedVariant<'_>>)> = buckets
        .into_iter()
        .filter(|(_, items)| {
            let unique_suffixes: HashSet<&str> = items.iter().map(|v| v.meta.suffix).collect();
            unique_suffixes.len() >= 2 && unique_suffixes.len() == items.len()
        })
        .collect();
    if valid.is_empty() {
        return;
    }

    let grouped_val = root
        .entry("groupedModels")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(grouped_obj) = grouped_val.as_object_mut() else {
        return;
    };

    let mut used_group_labels: HashSet<String> = grouped_obj
        .values()
        .filter_map(|v| v.get("displayName").and_then(Value::as_str))
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();

    for (group_slug, mut items) in valid {
        items.sort_by_key(|v| v.meta.order);
        let base_label = items
            .iter()
            .map(|v| strip_display_effort(&v.model.display_name))
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| group_slug.clone());

        let mut display_name = base_label.clone();
        if used_group_labels.contains(&display_name.to_ascii_lowercase()) {
            display_name = format!("{base_label} (Remote)");
        }
        let mut idx = 2u32;
        while used_group_labels.contains(&display_name.to_ascii_lowercase()) {
            display_name = format!("{base_label} (Remote #{idx})");
            idx += 1;
        }
        used_group_labels.insert(display_name.to_ascii_lowercase());

        let default_suffix = items
            .iter()
            .find(|v| v.meta.suffix == "high")
            .or_else(|| items.iter().find(|v| v.meta.suffix == "medium"))
            .or_else(|| items.first())
            .map(|v| v.meta.suffix)
            .unwrap_or("high");

        let levels: Vec<Value> = items
            .iter()
            .map(|v| {
                json!({
                    "thinkingSuffix": v.meta.suffix,
                    "thinkingDisplayName": v.meta.display_name
                })
            })
            .collect();

        grouped_obj.insert(
            group_slug,
            json!({
                "displayName": display_name,
                "defaultThinkingSuffix": default_suffix,
                "supportedThinkingLevels": levels
            }),
        );
    }
}

fn strip_disabled_catalog_entries(root: &mut Map<String, Value>) {
    let mut disabled_ids: HashSet<String> = HashSet::new();
    if let Some(models_obj) = root.get_mut("models").and_then(Value::as_object_mut) {
        models_obj.retain(|id, entry| {
            let drop_entry = is_disabled_model_id(id) || is_entry_disabled(entry);
            if drop_entry {
                disabled_ids.insert(id.to_ascii_lowercase());
            }
            !drop_entry
        });
    }
    if let Some(sorts) = root.get_mut("agentModelSorts").and_then(Value::as_array_mut) {
        for sort in sorts {
            let Some(groups) = sort.get_mut("groups").and_then(Value::as_array_mut) else {
                continue;
            };
            for group in groups {
                if let Some(ids) = group.get_mut("modelIds").and_then(Value::as_array_mut) {
                    ids.retain(|id| {
                        id.as_str().is_none_or(|s| {
                            !is_disabled_model_id(s)
                                && !disabled_ids.contains(&s.to_ascii_lowercase())
                        })
                    });
                }
            }
        }
    }
    if let Some(grouped) = root.get_mut("groupedModels").and_then(Value::as_object_mut) {
        grouped.retain(|id, entry| {
            !is_disabled_model_id(id)
                && !disabled_ids.contains(&id.to_ascii_lowercase())
                && !is_entry_disabled(entry)
        });
    }
}

fn append_to_agent_model_sorts(root: &mut Map<String, Value>, slugs: &[String]) {
    let sorts = root
        .entry("agentModelSorts")
        .or_insert_with(|| json!([{ "displayName": "Recommended", "groups": [{ "displayName": "Models", "modelIds": [] }] }]));

    let Some(sorts_arr) = sorts.as_array_mut() else {
        return;
    };
    if sorts_arr.is_empty() {
        sorts_arr.push(json!({ "displayName": "Recommended", "groups": [{ "displayName": "Models", "modelIds": slugs }] }));
        return;
    }

    let mut attached = false;
    for sort in sorts_arr.iter_mut() {
        let Some(groups) = sort.get_mut("groups").and_then(Value::as_array_mut) else {
            continue;
        };
        if let Some(first_group) = groups.first_mut()
            && let Some(ids) = first_group.get_mut("modelIds").and_then(Value::as_array_mut)
        {
            let mut seen: HashSet<String> = ids
                .iter()
                .filter_map(Value::as_str)
                .map(ToOwned::to_owned)
                .collect();
            for slug in slugs {
                if seen.insert(slug.clone()) {
                    ids.push(Value::String(slug.clone()));
                }
            }
            attached = true;
            break;
        }
    }
    if !attached {
        sorts_arr.push(json!({ "displayName": "Remote Models", "groups": [{ "modelIds": slugs }] }));
    }
}

/// Collect opted-in Orchestrator and Executor catalog IDs (both full and effort-stripped base IDs).
#[must_use]
pub fn opted_in_role_ids(cfg: &BridgeConfig) -> (Vec<String>, Vec<String>) {
    if cfg.master_mode != MasterMode::Remote {
        return (Vec::new(), Vec::new());
    }
    let enabled_remotes: HashSet<&str> = cfg
        .remotes
        .iter()
        .filter(|r| r.enabled)
        .map(|r| r.id.as_str())
        .collect();

    let mut orch = Vec::new();
    let mut exec = Vec::new();
    let mut seen_orch = HashSet::new();
    let mut seen_exec = HashSet::new();

    let push_ids = |target: &mut Vec<String>, seen: &mut HashSet<String>, slug: &str| {
        if seen.insert(slug.to_owned()) {
            target.push(slug.to_owned());
        }
        if let Some((base, _)) = parse_slug_effort(slug)
            && seen.insert(base.to_owned())
        {
            target.push(base.to_owned());
        }
    };

    let explicit_effort_groups: HashSet<String> = cfg
        .models
        .iter()
        .filter(|m| {
            m.enabled
                && enabled_remotes.contains(m.remote_id.as_str())
                && !is_disabled_model_id(&m.id)
                && !is_disabled_model_id(&m.upstream_model)
        })
        .filter_map(|m| {
            let norm = crate::routing::strip_models_prefix(&m.upstream_model).to_ascii_lowercase();
            if is_native_orchestrator_id(&norm) || is_native_worker_id(&norm) {
                return None;
            }
            let slug = catalog_slug(m);
            parse_slug_effort(&slug).map(|(prefix, _)| resolved_effort_group_slug(m, prefix))
        })
        .collect();

    let push_model_role_ids =
        |target: &mut Vec<String>, seen: &mut HashSet<String>, model: &CustomModelConfig| {
            if is_disabled_model_id(&model.id) || is_disabled_model_id(&model.upstream_model) {
                return;
            }
            let slug = catalog_slug(model);
            let native_id = crate::routing::strip_models_prefix(&model.upstream_model);
            let is_agent_native =
                is_native_orchestrator_id(native_id) || is_native_worker_id(native_id);
            push_ids(target, seen, &slug);
            if !native_id.is_empty() {
                push_ids(target, seen, native_id);
            }
            if cfg.group_thinking_levels
                && model.supports_thinking
                && !is_agent_native
                && parse_slug_effort(&slug).is_none()
            {
                let group_key = resolved_effort_group_slug(model, &slug);
                if !explicit_effort_groups.contains(&group_key) {
                    let virtual_metas = resolve_thinking_level_metas(&model.thinking_levels);
                    if virtual_metas.len() >= 2 {
                        push_ids(target, seen, &group_key);
                        for meta in virtual_metas {
                            push_ids(target, seen, &format!("{group_key}-{}", meta.suffix));
                        }
                    }
                }
            }
        };

    for model in &cfg.models {
        if !model.enabled || !enabled_remotes.contains(model.remote_id.as_str()) {
            continue;
        }
        if model.native_roles.is_empty() {
            continue;
        }
        if model.native_roles.contains(&NativeRole::Orchestrator) {
            push_model_role_ids(&mut orch, &mut seen_orch, model);
        }
        if model.native_roles.contains(&NativeRole::Executor) {
            push_model_role_ids(&mut exec, &mut seen_exec, model);
        }
    }

    if cfg.master_mode == MasterMode::Remote {
        for rule in &cfg.rules {
            if !rule.enabled || rule.kind != RuleKind::ModelPattern || rule.target != RouteTarget::Remote {
                continue;
            }
            let Some(target_id) = rule.target_model_id.as_deref() else {
                continue;
            };
            let Some(target_model) = cfg
                .models
                .iter()
                .find(|m| m.enabled && m.id == target_id && enabled_remotes.contains(m.remote_id.as_str()))
            else {
                continue;
            };
            if rule_specificity("gemini-pro-orchestrator", &rule.pattern) >= 2 {
                push_model_role_ids(&mut orch, &mut seen_orch, target_model);
            }
            if rule_specificity("gemini-flash-worker-agy", &rule.pattern) >= 2 {
                push_model_role_ids(&mut exec, &mut seen_exec, target_model);
            }
        }
    }

    (orch, exec)
}

/// Experiment flags that route Antigravity off Cloud Code `/v1internal:*` onto AICode paths
/// where local bridge role injection or catalog overrides can be bypassed or overwritten.
const AICODE_ROUTING_FLAGS: &[&str] = &[
    "use-aicode-mendel",
    "shadow-call-aicode-mendel",
    "use-aicode-jetski-endpoint",
    "use-aicode-preprod-endpoint",
    "enable-inference-traffic-migration",
    "shadow-call-aicode-models",
    "use-aicode-fetch-licenses",
    "shadow-call-aicode-fetch-licenses",
    "shadow-call-aicode-user-settings",
];

/// Extract lowercase `MODEL_PLACEHOLDER_*` slot names from a raw BAIC `:fetchConfig` /
/// `:fetchDefaultConfig` response prior to bridge injection.
#[must_use]
pub fn extract_baic_native_slots(doc: &Value) -> HashSet<String> {
    let mut slots = HashSet::new();
    let Some(experiences) = doc
        .get("availableExperiences")
        .or_else(|| doc.get("available_experiences"))
        .and_then(Value::as_array)
    else {
        return slots;
    };
    for exp in experiences {
        let name = exp.get("name").and_then(Value::as_str).unwrap_or("");
        if name.trim().to_ascii_lowercase().starts_with("custom-") {
            continue;
        }
        if let Some(slot) = exp
            .get("surfaceConfig")
            .or_else(|| exp.get("surface_config"))
            .and_then(|s| {
                s.get("clientModelEnumName")
                    .or_else(|| s.get("client_model_enum_name"))
            })
            .and_then(Value::as_str)
        {
            let clean = slot.trim().trim_start_matches("models/").to_ascii_lowercase();
            if !clean.is_empty() {
                slots.insert(clean);
            }
        }
    }
    slots
}

/// Merge opted-in remote models and `agySurfaceConfig.agentExperiences` entries into a Business
/// AI Code (BAIC) `:fetchConfig` or `:fetchDefaultConfig` response so custom/external models
/// appear in Antigravity's native picker and Orchestrator Planner/Executor dropdowns on Business
/// and PAYG accounts as well as personal Cloud Code accounts.
///
/// Returns `(assigned_slots, newly_learned_icons, modified)`.
pub fn merge_baic_config_catalog(
    doc: &mut Value,
    cfg: &BridgeConfig,
    cached_icons: Option<&LearnedIcons>,
    existing_slots: Option<&HashMap<String, String>>,
) -> (HashMap<String, String>, LearnedIcons, bool) {
    let Some(root) = doc.as_object_mut() else {
        return (HashMap::new(), LearnedIcons::default(), false);
    };
    let exp_list_key = if root.contains_key("available_experiences") {
        "available_experiences"
    } else if root.contains_key("availableExperiences") {
        "availableExperiences"
    } else {
        return (HashMap::new(), LearnedIcons::default(), false);
    };
    let is_snake = exp_list_key == "available_experiences";
    let surface_key = if root.contains_key("agy_surface_config") {
        "agy_surface_config"
    } else if root.contains_key("agySurfaceConfig") {
        "agySurfaceConfig"
    } else if is_snake {
        "agy_surface_config"
    } else {
        "agySurfaceConfig"
    };
    let surface_is_snake = surface_key == "agy_surface_config";
    let agent_key = if surface_is_snake {
        "agent_experiences"
    } else {
        "agentExperiences"
    };
    let names_key = if surface_is_snake {
        "experience_names"
    } else {
        "experienceNames"
    };

    let Some(experiences) = root.get(exp_list_key).and_then(Value::as_array) else {
        return (HashMap::new(), LearnedIcons::default(), false);
    };
    if experiences.is_empty() {
        return (HashMap::new(), LearnedIcons::default(), false);
    }

    let mut live_icons = LearnedIcons::default();
    let mut used_slots = HashSet::new();
    let mut used_labels = HashSet::new();
    let mut existing_names: HashSet<String> = HashSet::new();
    let mut existing_base_models: HashMap<String, String> = HashMap::new();
    let mut has_active_orch = false;
    let mut has_exact_orch = false;
    let mut has_active_worker = false;

    for exp in experiences {
        let Some(exp_name) = exp.get("name").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if exp_name.is_empty() {
            continue;
        }
        let exp_lower = exp_name.to_ascii_lowercase();
        existing_names.insert(exp_lower.clone());
        let sc = exp
            .get("surfaceConfig")
            .or_else(|| exp.get("surface_config"));
        let disabled = sc
            .and_then(|s| s.get("disabled"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        if !disabled {
            if is_native_orchestrator_id(&exp_lower) {
                has_active_orch = true;
            }
            if exp_lower == "gemini-pro-orchestrator" {
                has_exact_orch = true;
            }
            if is_native_worker_id(&exp_lower) {
                has_active_worker = true;
            }
            existing_base_models.insert(exp_lower.clone(), exp_name.to_owned());
        }
        if let Some(slot) = sc
            .and_then(|s| {
                s.get("clientModelEnumName")
                    .or_else(|| s.get("client_model_enum_name"))
            })
            .and_then(Value::as_str)
        {
            used_slots.insert(slot.trim().to_ascii_uppercase());
        }
        if let Some(model_obj) = exp.get("model").and_then(Value::as_object) {
            if !disabled
                && let Some(disp) = model_obj
                    .get("displayName")
                    .or_else(|| model_obj.get("display_name"))
                    .and_then(Value::as_str)
            {
                used_labels.insert(disp.trim().to_ascii_lowercase());
            }
            if !exp_lower.starts_with("custom-")
                && let Some(icon) = model_obj
                    .get("iconDetails")
                    .or_else(|| model_obj.get("icon_details"))
                    .filter(|v| is_valid_icon_details(v))
            {
                let stripped = exp_lower.strip_suffix("-disabled").unwrap_or(&exp_lower);
                live_icons
                    .by_exact
                    .entry(stripped.to_owned())
                    .or_insert_with(|| icon.clone());
                live_icons
                    .by_base
                    .entry(canonical_icon_base(stripped))
                    .or_insert_with(|| icon.clone());
                let inferred = infer_model_provider(stripped);
                let provider = if inferred != "MODEL_PROVIDER_GOOGLE" {
                    inferred
                } else {
                    model_obj
                        .get("modelProvider")
                        .or_else(|| model_obj.get("model_provider"))
                        .and_then(Value::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty() && *s != "MODEL_PROVIDER_UNSPECIFIED")
                        .map(|s| match s {
                            "GOOGLE" => "MODEL_PROVIDER_GOOGLE",
                            "ANTHROPIC" => "MODEL_PROVIDER_ANTHROPIC",
                            "OPENAI" => "MODEL_PROVIDER_OPENAI",
                            other => other,
                        })
                        .unwrap_or("MODEL_PROVIDER_GOOGLE")
                };
                live_icons
                    .by_provider
                    .entry(provider.to_owned())
                    .or_insert_with(|| icon.clone());
            }
        }
    }

    let mut effective_icons = cached_icons.cloned().unwrap_or_default();
    effective_icons.merge_from(&live_icons);

    let enabled_remotes: HashSet<&str> = cfg
        .remotes
        .iter()
        .filter(|r| r.enabled)
        .map(|r| r.id.as_str())
        .collect();
    let mut promoted_native_keys: Vec<String> = Vec::new();
    let mut picker_models: Vec<&CustomModelConfig> = Vec::new();
    for m in &cfg.models {
        if !m.enabled || !enabled_remotes.contains(m.remote_id.as_str()) {
            continue;
        }
        let has_native_role = !m.native_roles.is_empty();
        let norm = m
            .upstream_model
            .trim()
            .trim_start_matches("models/")
            .to_ascii_lowercase();
        if is_disabled_model_id(&norm) || is_disabled_model_id(&m.id) {
            continue;
        }
        let is_worker = is_native_worker_id(&norm);
        if !m.show_in_picker && !has_native_role && !is_worker {
            continue;
        }
        if cfg.master_mode == MasterMode::Remote
            && cfg.hide_mapped_duplicates_in_picker
            && cfg.auto_map_native
            && let Some(native_name) = existing_base_models.get(&norm)
            && matches!(
                crate::routing::resolve_route(cfg, &norm, false),
                crate::routing::RouteDecision::Remote { .. }
            )
        {
            if has_native_role {
                promoted_native_keys.push(native_name.clone());
            }
            continue;
        }
        if !has_native_role
            && !is_worker
            && cfg.hide_background_in_picker
            && is_background_model(&m.upstream_model)
        {
            continue;
        }
        picker_models.push(m);
    }

    let mut sticky_by_model: HashMap<&str, (u32, String)> = HashMap::new();
    if let Some(slots) = existing_slots {
        for (slot_key, model_id) in slots {
            if let Some((num, upper)) = parse_allocatable_placeholder(slot_key)
                && !used_slots.contains(&upper)
            {
                sticky_by_model
                    .entry(model_id.as_str())
                    .and_modify(|cur| {
                        if num < cur.0 {
                            *cur = (num, upper.clone());
                        }
                    })
                    .or_insert((num, upper));
            }
        }
    }

    let mut explicit_effort_groups: HashSet<String> = HashSet::new();
    for model in &cfg.models {
        if !model.enabled
            || !enabled_remotes.contains(model.remote_id.as_str())
            || is_disabled_model_id(&model.id)
            || is_disabled_model_id(&model.upstream_model)
        {
            continue;
        }
        let norm = crate::routing::strip_models_prefix(&model.upstream_model).to_ascii_lowercase();
        if is_native_orchestrator_id(&norm) || is_native_worker_id(&norm) {
            continue;
        }
        let slug = catalog_slug(model);
        if let Some((prefix, _)) = parse_slug_effort(&slug) {
            explicit_effort_groups.insert(resolved_effort_group_slug(model, prefix));
        }
    }

    struct PlannedBaicEntry<'a> {
        model: &'a CustomModelConfig,
        norm: String,
        is_worker: bool,
        is_agent_native: bool,
        slug: String,
        slot_target: String,
        virtual_effort: Option<EffortMeta>,
    }

    let mut planned: Vec<PlannedBaicEntry<'_>> = Vec::with_capacity(picker_models.len());
    let mut seen_slugs: HashSet<String> = HashSet::new();
    for model in &picker_models {
        let norm = crate::routing::strip_models_prefix(&model.upstream_model).to_ascii_lowercase();
        let is_orch = is_native_orchestrator_id(&norm);
        let is_worker = is_native_worker_id(&norm);
        let is_agent_native = is_orch || is_worker;
        let base_slug = if is_agent_native {
            norm.clone()
        } else {
            catalog_slug(model)
        };
        let virtual_group_key = resolved_effort_group_slug(model, &base_slug);
        let virtual_metas = if cfg.group_thinking_levels
            && model.supports_thinking
            && !is_agent_native
            && parse_slug_effort(&base_slug).is_none()
            && !explicit_effort_groups.contains(&virtual_group_key)
        {
            resolve_thinking_level_metas(&model.thinking_levels)
        } else {
            Vec::new()
        };

        if virtual_metas.len() >= 2 {
            for meta in virtual_metas {
                let slug = format!("{virtual_group_key}-{}", meta.suffix);
                if !seen_slugs.insert(slug.clone()) {
                    tracing::warn!(
                        model_id = %model.id,
                        slug = %slug,
                        "skipping duplicate virtual BAIC catalog slug collision"
                    );
                    continue;
                }
                planned.push(PlannedBaicEntry {
                    model,
                    norm: norm.clone(),
                    is_worker: false,
                    is_agent_native: false,
                    slug,
                    slot_target: encode_slot_target(&model.id, Some(meta.suffix)),
                    virtual_effort: Some(meta),
                });
            }
        } else {
            let final_slug = if !is_agent_native
                && let Some((prefix, meta)) = parse_slug_effort(&base_slug)
            {
                let group_key = resolved_effort_group_slug(model, prefix);
                format!("{group_key}-{}", meta.suffix)
            } else {
                base_slug
            };
            if !seen_slugs.insert(final_slug.clone()) {
                tracing::warn!(
                    model_id = %model.id,
                    slug = %final_slug,
                    "skipping duplicate BAIC catalog slug collision"
                );
                continue;
            }
            planned.push(PlannedBaicEntry {
                model,
                norm,
                is_worker,
                is_agent_native,
                slug: final_slug,
                slot_target: model.id.clone(),
                virtual_effort: None,
            });
        }
    }

    // Skip entries already present before allocating placeholder slots so existing names
    // never consume slots from the pool.
    planned.retain(|item| !existing_names.contains(&item.slug.to_ascii_lowercase()));

    let mut resolved_slots: Vec<Option<String>> = vec![None; planned.len()];
    for (idx, item) in planned.iter().enumerate() {
        if item.is_agent_native
            && let Some(pref) = preferred_native_slot(&item.norm)
            && used_slots.insert(pref.to_owned())
        {
            resolved_slots[idx] = Some(pref.to_owned());
        } else if let Some((_, sticky)) = sticky_by_model.get(item.slot_target.as_str())
            && used_slots.insert(sticky.clone())
        {
            resolved_slots[idx] = Some(sticky.clone());
        }
    }
    for slot_opt in &mut resolved_slots {
        if slot_opt.is_none() {
            *slot_opt = next_free_placeholder(&mut used_slots);
        }
    }

    let mut assigned_slots: HashMap<String, String> = HashMap::new();
    let mut added_experiences: Vec<Value> = Vec::new();
    let mut added_agent_names: Vec<String> = promoted_native_keys;
    let mut modified = false;

    for (item, slot_opt) in planned.into_iter().zip(resolved_slots) {
        let Some(slot) = slot_opt else {
            tracing::warn!(
                model_id = %item.model.id,
                slug = %item.slug,
                "placeholder slot pool exhausted; dropping model from BAIC catalog"
            );
            continue;
        };
        // Only persist custom/remote synthetic mappings into `catalog_slots.json`.
        // Re-injecting a bare native orchestrator/worker identity must not steal its slot key
        // away from custom models when `set_catalog_slots` replaces the slot index.
        if !item.is_agent_native {
            assigned_slots.insert(slot.to_ascii_lowercase(), item.slot_target);
        }

        let mut display = item.model.display_name.trim().to_owned();
        if display.is_empty() {
            display.clone_from(&item.model.upstream_model);
        }
        if let Some(meta) = item.virtual_effort {
            let clean_base = strip_display_effort(&display);
            let base = if clean_base.is_empty() {
                item.model.upstream_model.trim()
            } else {
                clean_base.as_str()
            };
            display = format!("{base} ({})", meta.display_name);
        }
        if !item.is_agent_native && used_labels.contains(&display.to_ascii_lowercase()) {
            let base_disp = display.clone();
            display = format!("{base_disp} (Remote)");
            let mut dup_idx = 2u32;
            while used_labels.contains(&display.to_ascii_lowercase()) {
                display = format!("{base_disp} (Remote #{dup_idx})");
                dup_idx += 1;
            }
        }
        used_labels.insert(display.to_ascii_lowercase());

        let provider = infer_model_provider(&item.norm);
        let icon_details = effective_icons.resolve(&item.norm, provider);
        let exp = build_baic_experience_entry(
            &item.slug,
            &slot,
            &display,
            item.model.context_window,
            item.model.max_output_tokens,
            item.model.supports_images,
            item.model.supports_thinking,
            provider,
            icon_details.as_ref(),
            cfg.global_max_context_window,
            cfg.global_context_cap_mode,
            is_snake,
        );
        let slug_lower = item.slug.to_ascii_lowercase();
        if is_native_orchestrator_id(&slug_lower) {
            has_active_orch = true;
        }
        if slug_lower == "gemini-pro-orchestrator" {
            has_exact_orch = true;
        }
        if is_native_worker_id(&slug_lower) {
            has_active_worker = true;
        }
        existing_names.insert(slug_lower);
        added_experiences.push(exp);
        if !item.is_worker || !item.model.native_roles.is_empty() {
            added_agent_names.push(item.slug);
        }
    }

    // Apply context window overrides & checkpointer/preset experiments to existing BAIC native
    // experiences that are remote-routed or exceed `global_max_context_window`.
    if let Some(exp_arr) = root.get_mut(exp_list_key).and_then(Value::as_array_mut) {
        for exp in exp_arr.iter_mut() {
            let exp_name = exp
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_owned();
            if exp_name.is_empty() || exp_name.to_ascii_lowercase().starts_with("custom-") {
                continue;
            }
            let in_key = if is_snake { "input_token_limit" } else { "inputTokenLimit" };
            let out_key = if is_snake { "output_token_limit" } else { "outputTokenLimit" };
            let in_alt_key = if is_snake { "inputTokenLimit" } else { "input_token_limit" };
            let out_alt_key = if is_snake { "outputTokenLimit" } else { "output_token_limit" };
            let (native_cw, native_out) = {
                let Some(model_obj) = exp.get("model").and_then(Value::as_object) else {
                    continue;
                };
                let cw = model_obj
                    .get(in_key)
                    .or_else(|| model_obj.get(in_alt_key))
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .unwrap_or(0);
                let out_tok = model_obj
                    .get(out_key)
                    .or_else(|| model_obj.get(out_alt_key))
                    .and_then(Value::as_u64)
                    .and_then(|v| u32::try_from(v).ok())
                    .filter(|&v| v > 0)
                    .unwrap_or_else(|| 65_536u32.min(cw / 2).max(1_024));
                (cw, out_tok)
            };
            let target_limits = if let crate::routing::RouteDecision::Remote { chain, .. } =
                crate::routing::resolve_route(cfg, &exp_name, false)
            {
                chain
                    .first()
                    .map(|p| (p.model.context_window, p.model.max_output_tokens))
            } else if let Some(cap) = cfg.global_max_context_window.filter(|&c| c > 0)
                && native_cw > cap
            {
                Some((native_cw, native_out))
            } else {
                None
            };
            if let Some((cw, out_tok)) = target_limits {
                let (_default_cw, max_preset_cw) = resolve_effective_context_windows(
                    cw,
                    cfg.global_max_context_window,
                    cfg.global_context_cap_mode,
                );
                let mut temp = Map::new();
                apply_context_window_override(
                    &mut temp,
                    cw,
                    out_tok,
                    cfg.global_max_context_window,
                    cfg.global_context_cap_mode,
                );
                if let Some(model_obj) = exp.get_mut("model").and_then(Value::as_object_mut) {
                    let new_in = u64::from(max_preset_cw);
                    if model_obj.get(in_key).and_then(Value::as_u64) != Some(new_in) {
                        model_obj.insert(in_key.to_owned(), json!(new_in));
                        modified = true;
                    }
                    if let Some(new_out) = temp.get("maxOutputTokens").and_then(Value::as_u64)
                        && model_obj.get(out_key).and_then(Value::as_u64) != Some(new_out)
                    {
                        model_obj.insert(out_key.to_owned(), json!(new_out));
                        modified = true;
                    }
                }
                if let Some(ccpa_exps) = temp
                    .get("modelExperiments")
                    .and_then(|m| m.get("experiments"))
                    .and_then(Value::as_object)
                {
                    let has_presets = ccpa_exps.contains_key(CONTEXT_WINDOW_OPTIONS_KEY);
                    let ignore_key = if is_snake {
                        "ignore_experiment_names"
                    } else {
                        "ignoreExperimentNames"
                    };
                    let sync_ignore_list =
                        |target_obj: &mut Map<String, Value>, modified: &mut bool| {
                            let ignore_val = target_obj
                                .entry(ignore_key.to_owned())
                                .or_insert_with(|| Value::Array(Vec::new()));
                            if !ignore_val.is_array() {
                                *ignore_val = Value::Array(Vec::new());
                                *modified = true;
                            }
                            if let Some(ignore_arr) = ignore_val.as_array_mut() {
                                let before = ignore_arr.len();
                                ignore_arr.retain(|v| {
                                    v.as_str().is_none_or(|s| {
                                        s != CHECKPOINTER_EXPERIMENT_KEY
                                            && !(has_presets && s == CONTEXT_WINDOW_OPTIONS_KEY)
                                            && !s.starts_with(CHECKPOINTER_VARIANT_PREFIX)
                                    })
                                });
                                if ignore_arr.len() != before {
                                    *modified = true;
                                }
                                for name in [CHECKPOINT_VARIANT_KEY]
                                    .into_iter()
                                    .chain((!has_presets).then_some(CONTEXT_WINDOW_OPTIONS_KEY))
                                {
                                    if !ignore_arr.iter().any(|v| v.as_str() == Some(name)) {
                                        ignore_arr.push(Value::String(name.to_owned()));
                                        *modified = true;
                                    }
                                }
                            }
                        };
                    if let Some(exp_obj) = exp.as_object_mut() {
                        let surface_key_local = if exp_obj.contains_key("surface_config") {
                            "surface_config"
                        } else if exp_obj.contains_key("surfaceConfig") {
                            "surfaceConfig"
                        } else if is_snake {
                            "surface_config"
                        } else {
                            "surfaceConfig"
                        };
                        let mexp_key = if surface_key_local == "surface_config" {
                            "model_experiments"
                        } else {
                            "modelExperiments"
                        };
                        let str_val_key = if surface_key_local == "surface_config" {
                            "string_value"
                        } else {
                            "stringValue"
                        };
                        {
                            let sc_val = exp_obj
                                .entry(surface_key_local.to_owned())
                                .or_insert_with(|| Value::Object(Map::new()));
                            if !sc_val.is_object() {
                                *sc_val = Value::Object(Map::new());
                                modified = true;
                            }
                            if let Some(sc_obj) = sc_val.as_object_mut() {
                                {
                                    let mexp_val = sc_obj
                                        .entry(mexp_key.to_owned())
                                        .or_insert_with(|| Value::Object(Map::new()));
                                    if !mexp_val.is_object() {
                                        *mexp_val = Value::Object(Map::new());
                                        modified = true;
                                    }
                                    if let Some(mexp_obj) = mexp_val.as_object_mut() {
                                        let stale_keys: Vec<String> = mexp_obj
                                            .keys()
                                            .filter(|k| {
                                                (k.as_str() == CONTEXT_WINDOW_OPTIONS_KEY
                                                    || k.as_str() == CHECKPOINT_VARIANT_KEY
                                                    || k.starts_with(CHECKPOINTER_VARIANT_PREFIX))
                                                    && !ccpa_exps.contains_key(k.as_str())
                                            })
                                            .cloned()
                                            .collect();
                                        for stale_k in stale_keys {
                                            mexp_obj.remove(&stale_k);
                                            modified = true;
                                        }
                                        for (k, v) in ccpa_exps {
                                            if let Some(s) =
                                                v.get("stringValue").and_then(Value::as_str)
                                            {
                                                let desired = json!({ str_val_key: s });
                                                if mexp_obj.get(k) != Some(&desired) {
                                                    mexp_obj.insert(k.clone(), desired);
                                                    modified = true;
                                                }
                                            }
                                        }
                                    }
                                }
                                sync_ignore_list(sc_obj, &mut modified);
                            }
                        }
                        if exp_obj.contains_key(ignore_key) {
                            sync_ignore_list(exp_obj, &mut modified);
                        }
                    }
                }
            }
        }
    }

    let orch_rule_active = has_matching_remote_rule(cfg, "gemini-pro-orchestrator");
    let orch_role_active = has_enabled_role(cfg, NativeRole::Orchestrator);
    let wants_orch = orch_rule_active || orch_role_active;
    if ((wants_orch && !has_active_orch) || (orch_rule_active && !has_exact_orch))
        && !has_exact_orch
    {
        if existing_names.contains("gemini-pro-orchestrator")
            && let Some(exp_arr) = root.get_mut(exp_list_key).and_then(Value::as_array_mut)
        {
            exp_arr.retain(|exp| {
                !exp.get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|n| n.trim().eq_ignore_ascii_case("gemini-pro-orchestrator"))
            });
            modified = true;
        }
        if let Some(slot) = preferred_native_slot("gemini-pro-orchestrator")
            .filter(|s| used_slots.insert((*s).to_owned()))
            .map(ToOwned::to_owned)
            .or_else(|| next_free_placeholder(&mut used_slots))
        {
            let (orch_cw, orch_out) = resolve_target_token_limits(cfg, "gemini-pro-orchestrator");
            let icon = effective_icons.resolve("gemini-pro-orchestrator", "MODEL_PROVIDER_GOOGLE");
            added_experiences.push(build_baic_experience_entry(
                "gemini-pro-orchestrator",
                &slot,
                "Orchestrator (Carbon)",
                orch_cw,
                orch_out,
                true,
                true,
                "MODEL_PROVIDER_GOOGLE",
                icon.as_ref(),
                cfg.global_max_context_window,
                cfg.global_context_cap_mode,
                is_snake,
            ));
            added_agent_names.insert(0, "gemini-pro-orchestrator".to_owned());
        } else {
            tracing::warn!(
                slug = "gemini-pro-orchestrator",
                "placeholder slot pool exhausted; dropping fallback BAIC orchestrator entry"
            );
        }
    }

    let wants_worker = wants_orch
        || has_matching_remote_rule(cfg, "gemini-flash-worker-agy")
        || has_enabled_role(cfg, NativeRole::Executor);
    if wants_worker && !has_active_worker {
        if existing_names.contains("gemini-flash-worker-agy")
            && let Some(exp_arr) = root.get_mut(exp_list_key).and_then(Value::as_array_mut)
        {
            exp_arr.retain(|exp| {
                !exp.get("name")
                    .and_then(Value::as_str)
                    .is_some_and(|n| n.trim().eq_ignore_ascii_case("gemini-flash-worker-agy"))
            });
            modified = true;
        }
        if let Some(slot) = preferred_native_slot("gemini-flash-worker-agy")
            .filter(|s| used_slots.insert((*s).to_owned()))
            .map(ToOwned::to_owned)
            .or_else(|| next_free_placeholder(&mut used_slots))
        {
            let (worker_cw, worker_out) = resolve_target_token_limits(cfg, "gemini-flash-worker-agy");
            let icon = effective_icons.resolve("gemini-flash-worker-agy", "MODEL_PROVIDER_GOOGLE");
            added_experiences.push(build_baic_experience_entry(
                "gemini-flash-worker-agy",
                &slot,
                "Gemini 4 Hydrogen (Orchestrator)",
                worker_cw,
                worker_out,
                true,
                true,
                "MODEL_PROVIDER_GOOGLE",
                icon.as_ref(),
                cfg.global_max_context_window,
                cfg.global_context_cap_mode,
                is_snake,
            ));
        } else {
            tracing::warn!(
                slug = "gemini-flash-worker-agy",
                "placeholder slot pool exhausted; dropping fallback BAIC worker entry"
            );
        }
    }

    if !added_experiences.is_empty()
        && let Some(exp_arr) = root.get_mut(exp_list_key).and_then(Value::as_array_mut)
    {
        exp_arr.extend(added_experiences);
        modified = true;
    }

    if !added_agent_names.is_empty() {
        let surface_obj = root
            .entry(surface_key.to_owned())
            .or_insert_with(|| Value::Object(Map::new()));
        if let Some(surface_map) = surface_obj.as_object_mut() {
            let group_obj = surface_map
                .entry(agent_key.to_owned())
                .or_insert_with(|| Value::Object(Map::new()));
            if let Some(group_map) = group_obj.as_object_mut() {
                let names_arr = group_map
                    .entry(names_key.to_owned())
                    .or_insert_with(|| Value::Array(Vec::new()));
                modified |= append_unique_strings(Some(names_arr), &added_agent_names);
            }
        }
    }

    (assigned_slots, live_icons, modified)
}

#[allow(clippy::too_many_arguments)]
fn build_baic_experience_entry(
    name: &str,
    slot: &str,
    display_name: &str,
    context_window: u32,
    max_output_tokens: u32,
    supports_images: bool,
    supports_thinking: bool,
    provider: &str,
    icon_details: Option<&Value>,
    global_cap: Option<u32>,
    cap_mode: ContextCapMode,
    is_snake: bool,
) -> Value {
    let (_default_cw, max_preset_cw) =
        resolve_effective_context_windows(context_window, global_cap, cap_mode);
    let mut temp = Map::new();
    apply_context_window_override(&mut temp, context_window, max_output_tokens, global_cap, cap_mode);
    let input_limit = u64::from(max_preset_cw.max(1));
    let output_limit = temp
        .get("maxOutputTokens")
        .and_then(Value::as_u64)
        .unwrap_or(u64::from(max_output_tokens.min(max_preset_cw.max(1)).max(1)));

    let mut features = vec!["FUNCTION_CALLING", "JSON_SCHEMA_OUTPUT"];
    let mut mime_types = vec!["text/plain"];
    if supports_images {
        features.push("IMAGE_INPUT");
        mime_types.extend(["image/png", "image/jpeg", "image/webp", "image/gif"]);
    }
    if supports_thinking {
        features.push("THINKING");
    }
    let baic_provider = match provider {
        "MODEL_PROVIDER_GOOGLE" => "GOOGLE",
        "MODEL_PROVIDER_ANTHROPIC" => "ANTHROPIC",
        "MODEL_PROVIDER_OPENAI" => "OPENAI",
        _ => "OTHER",
    };

    let mut model_obj = Map::new();
    if is_snake {
        model_obj.insert("model_id".to_owned(), Value::String(name.to_owned()));
        model_obj.insert("display_name".to_owned(), Value::String(display_name.to_owned()));
        model_obj.insert("input_token_limit".to_owned(), json!(input_limit));
        model_obj.insert("output_token_limit".to_owned(), json!(output_limit));
        model_obj.insert("supported_features".to_owned(), json!(features));
        model_obj.insert("model_provider".to_owned(), Value::String(baic_provider.to_owned()));
        model_obj.insert("supported_mime_types".to_owned(), json!(mime_types));
        if let Some(icon) = icon_details {
            let mut baic_icon = Map::new();
            if let Some(u) = icon.get("uri").and_then(Value::as_str) {
                baic_icon.insert("uri".to_owned(), Value::String(u.to_owned()));
            }
            if let Some(du) = icon.get("darkUri").and_then(Value::as_str) {
                baic_icon.insert("dark_uri".to_owned(), Value::String(du.to_owned()));
            }
            if !baic_icon.is_empty() {
                model_obj.insert("icon_details".to_owned(), Value::Object(baic_icon));
            }
        }
    } else {
        model_obj.insert("modelId".to_owned(), Value::String(name.to_owned()));
        model_obj.insert("displayName".to_owned(), Value::String(display_name.to_owned()));
        model_obj.insert("inputTokenLimit".to_owned(), json!(input_limit));
        model_obj.insert("outputTokenLimit".to_owned(), json!(output_limit));
        model_obj.insert("supportedFeatures".to_owned(), json!(features));
        model_obj.insert("modelProvider".to_owned(), Value::String(baic_provider.to_owned()));
        model_obj.insert("supportedMimeTypes".to_owned(), json!(mime_types));
        if let Some(icon) = icon_details {
            model_obj.insert("iconDetails".to_owned(), icon.clone());
        }
    }

    let mut exp_map = Map::new();
    let bool_val_key = if is_snake { "bool_value" } else { "boolValue" };
    let str_val_key = if is_snake { "string_value" } else { "stringValue" };
    exp_map.insert(
        "supports_thought_circulation".to_owned(),
        json!({ bool_val_key: supports_thinking }),
    );
    if let Some(ccpa_exps) = temp
        .get("modelExperiments")
        .and_then(|m| m.get("experiments"))
        .and_then(Value::as_object)
    {
        for (k, v) in ccpa_exps {
            if let Some(s) = v.get("stringValue").and_then(Value::as_str) {
                exp_map.insert(k.clone(), json!({ str_val_key: s }));
            }
        }
    }
    let has_presets = temp
        .get("modelExperiments")
        .and_then(|m| m.get("experiments"))
        .and_then(Value::as_object)
        .is_some_and(|e| e.contains_key(CONTEXT_WINDOW_OPTIONS_KEY));
    let ignore_key = if is_snake {
        "ignore_experiment_names"
    } else {
        "ignoreExperimentNames"
    };
    let ignore_names = if has_presets {
        json!([CHECKPOINT_VARIANT_KEY])
    } else {
        json!([CHECKPOINT_VARIANT_KEY, CONTEXT_WINDOW_OPTIONS_KEY])
    };
    let mut surface_obj = Map::new();
    if is_snake {
        surface_obj.insert("client_model_enum_name".to_owned(), Value::String(slot.to_owned()));
        surface_obj.insert("model_experiments".to_owned(), Value::Object(exp_map));
        surface_obj.insert(ignore_key.to_owned(), ignore_names);
        json!({
            "name": name,
            "model": Value::Object(model_obj),
            "surface_config": Value::Object(surface_obj)
        })
    } else {
        surface_obj.insert("clientModelEnumName".to_owned(), Value::String(slot.to_owned()));
        surface_obj.insert("modelExperiments".to_owned(), Value::Object(exp_map));
        surface_obj.insert(ignore_key.to_owned(), ignore_names);
        json!({
            "name": name,
            "model": Value::Object(model_obj),
            "surfaceConfig": Value::Object(surface_obj)
        })
    }
}

/// Merge opted-in Orchestrator/Executor IDs, disable AICode routing handoff flags, and enable
/// orchestrator model selection in Cloud Code `/v1internal:listExperiments` (`flags`) or
/// AICode/BAIC `:fetchConfig` / `:fetchDefaultConfig` (`experimentConfig.experimentFlags`).
///
/// Returns `true` if `doc` was modified.
pub fn merge_orchestrator_roles(doc: &mut Value, cfg: &BridgeConfig) -> bool {
    let (orch, exec) = opted_in_role_ids(cfg);
    let has_agent_models = cfg.master_mode == MasterMode::Remote
        && cfg.models.iter().any(|m| {
            m.enabled
                && (is_native_orchestrator_id(&m.upstream_model)
                    || is_native_worker_id(&m.upstream_model))
                && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
        });
    let inject_roles = !orch.is_empty() || !exec.is_empty() || has_agent_models;
    let Some(root) = doc.as_object_mut() else {
        return false;
    };

    if let Some(flags) = root.get_mut("flags").and_then(Value::as_array_mut) {
        return patch_flags_array(flags, cfg, &orch, &exec, inject_roles, false);
    }

    for (cfg_key, flags_key, is_snake) in [
        ("experimentConfig", "experimentFlags", false),
        ("experiment_config", "experiment_flags", true),
    ] {
        if let Some(exp_obj) = root.get_mut(cfg_key).and_then(Value::as_object_mut) {
            let flags = if inject_roles {
                exp_obj
                    .entry(flags_key)
                    .or_insert_with(|| Value::Array(Vec::new()))
                    .as_array_mut()
            } else {
                exp_obj.get_mut(flags_key).and_then(Value::as_array_mut)
            };
            if let Some(flags) = flags {
                return patch_flags_array(flags, cfg, &orch, &exec, inject_roles, is_snake);
            }
        }
    }

    false
}

fn is_truthy_int_value(val: &Value) -> bool {
    val.as_i64().is_some_and(|n| n != 0)
        || val.as_u64().is_some_and(|n| n != 0)
        || val
            .as_str()
            .and_then(|s| s.trim().parse::<i64>().ok())
            .is_some_and(|n| n != 0)
}

fn is_truthy_string_value(val: &Value) -> bool {
    val.as_str().is_some_and(|s| {
        matches!(
            s.trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes" | "on"
        )
    })
}

fn patch_flags_array(
    flags: &mut Vec<Value>,
    cfg: &BridgeConfig,
    orch: &[String],
    exec: &[String],
    inject_roles: bool,
    default_snake: bool,
) -> bool {
    let mut changed = false;
    let mut found_selection = false;
    let mut found_roles = false;
    let mut seen_aicode_flags = [false; AICODE_ROUTING_FLAGS.len()];
    let use_snake = default_snake
        || flags.iter().any(|f| {
            f.get("bool_value").is_some()
                || f.get("string_value").is_some()
                || f.get("int_value").is_some()
                || f.get("float_value").is_some()
                || f.get("double_value").is_some()
        });
    let bool_key = if use_snake { "bool_value" } else { "boolValue" };
    let str_key = if use_snake { "string_value" } else { "stringValue" };

    for flag in flags.iter_mut() {
        let Some(obj) = flag.as_object_mut() else {
            continue;
        };
        let Some(name) = obj.get("name").and_then(Value::as_str) else {
            continue;
        };
        if let Some(flag_idx) = AICODE_ROUTING_FLAGS.iter().position(|&f| f == name) {
            seen_aicode_flags[flag_idx] = true;
            let mut force_bool_key: Option<&'static str> = None;
            let mut has_falsy_value = false;
            if let Some(k) = ["bool_value", "boolValue"]
                .into_iter()
                .find(|k| obj.contains_key(*k))
            {
                if obj.get(k).and_then(Value::as_bool) == Some(false) {
                    has_falsy_value = true;
                } else {
                    force_bool_key = Some(k);
                }
            }
            for (k, bkey) in [("int_value", "bool_value"), ("intValue", "boolValue")] {
                match obj.get(k).map(is_truthy_int_value) {
                    Some(true) => {
                        obj.remove(k);
                        force_bool_key = Some(bkey);
                    }
                    Some(false) => {
                        has_falsy_value = true;
                    }
                    None => {}
                }
            }
            for (k, bkey) in [("string_value", "bool_value"), ("stringValue", "boolValue")] {
                match obj.get(k).map(is_truthy_string_value) {
                    Some(true) => {
                        obj.remove(k);
                        force_bool_key = Some(bkey);
                    }
                    Some(false) => {
                        has_falsy_value = true;
                    }
                    None => {}
                }
            }
            if let Some(target_key) = force_bool_key {
                obj.insert(target_key.to_owned(), Value::Bool(false));
                changed = true;
            } else if !has_falsy_value {
                obj.insert(bool_key.to_owned(), Value::Bool(false));
                changed = true;
            }
            continue;
        }
        if !inject_roles {
            continue;
        }
        match name {
            "enable-orchestrator-model-selection" => {
                found_selection = true;
                let key = if obj.contains_key("bool_value") {
                    "bool_value"
                } else if obj.contains_key("boolValue") {
                    "boolValue"
                } else {
                    bool_key
                };
                if obj.get(key).and_then(Value::as_bool) != Some(true) {
                    obj.insert(key.to_owned(), Value::Bool(true));
                    changed = true;
                }
            }
            "orchestrator-model-roles" => {
                found_roles = true;
                let value_key = if obj.contains_key("stringValue") {
                    "stringValue"
                } else if obj.contains_key("string_value") {
                    "string_value"
                } else {
                    str_key
                };
                let mut decoded = match obj.get(value_key).and_then(Value::as_str) {
                    Some(raw) if !raw.trim().is_empty() => match serde_json::from_str::<Value>(raw) {
                        Ok(v) if v.is_object() => v,
                        Ok(_) => {
                            tracing::warn!(
                                "orchestrator-model-roles flag payload is not a JSON object; skipping patch"
                            );
                            continue;
                        }
                        Err(err) => {
                            tracing::warn!(
                                error = %err,
                                "malformed JSON in orchestrator-model-roles flag; skipping patch"
                            );
                            continue;
                        }
                    },
                    _ => json!({ "orchestrators": [], "executors": [] }),
                };
                let Some(role_map) = decoded.as_object_mut() else {
                    continue;
                };
                if !role_map.contains_key("orchestrators") {
                    role_map.insert("orchestrators".to_owned(), json!([]));
                }
                if !role_map.contains_key("executors") {
                    role_map.insert("executors".to_owned(), json!([]));
                }
                let changed_orch = append_unique_strings(role_map.get_mut("orchestrators"), orch)
                    | expand_role_list_with_remotes(role_map.get_mut("orchestrators"), cfg, true);
                let changed_exec = append_unique_strings(role_map.get_mut("executors"), exec)
                    | expand_role_list_with_remotes(role_map.get_mut("executors"), cfg, false);
                if (changed_orch || changed_exec)
                    && let Ok(serialized) = serde_json::to_string(&decoded)
                {
                    obj.insert(value_key.to_owned(), Value::String(serialized));
                    changed = true;
                }
            }
            _ => {}
        }
    }

    for (idx, &flag_name) in AICODE_ROUTING_FLAGS.iter().enumerate() {
        if !seen_aicode_flags[idx] {
            flags.push(json!({
                "name": flag_name,
                bool_key: false
            }));
            changed = true;
        }
    }

    if inject_roles && !found_selection {
        flags.push(json!({
            "name": "enable-orchestrator-model-selection",
            bool_key: true
        }));
        changed = true;
    }

    if inject_roles && !found_roles {
        let mut decoded = json!({
            "orchestrators": ["gemini-4-neon", "gemini-4-carbon", "gemini-4-argon", "claude-opus-5-5"],
            "executors": ["gemini-helium", "gemini-4-hydrogen", "gemini-4-neon", "claude-sonnet-5-5"]
        });
        if let Some(role_map) = decoded.as_object_mut() {
            append_unique_strings(role_map.get_mut("orchestrators"), orch);
            expand_role_list_with_remotes(role_map.get_mut("orchestrators"), cfg, true);
            append_unique_strings(role_map.get_mut("executors"), exec);
            expand_role_list_with_remotes(role_map.get_mut("executors"), cfg, false);
        }
        if let Ok(serialized) = serde_json::to_string(&decoded) {
            flags.push(json!({
                "name": "orchestrator-model-roles",
                str_key: serialized
            }));
            changed = true;
        }
    }

    changed
}

fn expand_role_list_with_remotes(
    target: Option<&mut Value>,
    cfg: &BridgeConfig,
    is_orchestrator: bool,
) -> bool {
    let Some(arr) = target.and_then(Value::as_array_mut) else {
        return false;
    };
    let existing_lower: HashSet<String> = arr
        .iter()
        .filter_map(Value::as_str)
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    let enabled_remotes: HashSet<&str> = cfg
        .remotes
        .iter()
        .filter(|r| r.enabled)
        .map(|r| r.id.as_str())
        .collect();

    let mut additions = Vec::new();
    let mut non_agent_picker_slugs = Vec::new();
    let mut matched_remote_count = 0usize;

    for model in &cfg.models {
        if !model.enabled
            || !model.show_in_picker
            || !enabled_remotes.contains(model.remote_id.as_str())
        {
            continue;
        }
        let native = model.upstream_model.trim().trim_start_matches("models/");
        if native.is_empty()
            || is_disabled_model_id(native)
            || is_disabled_model_id(&model.id)
            || is_native_orchestrator_id(native)
            || is_native_worker_id(native)
            || is_background_model(native)
        {
            continue;
        }
        let slug = catalog_slug(model);
        let slug_base = parse_slug_effort(&slug).map_or(slug.as_str(), |(b, _)| b).to_owned();
        if !non_agent_picker_slugs.contains(&slug_base) {
            non_agent_picker_slugs.push(slug_base.clone());
        }

        let native_lower = native.to_ascii_lowercase();
        let native_base = parse_slug_effort(&native_lower)
            .map_or(native_lower.as_str(), |(b, _)| b)
            .to_owned();
        if existing_lower.contains(&native_lower) || existing_lower.contains(&native_base) {
            matched_remote_count += 1;
            additions.push(slug);
            additions.push(slug_base);
        }
    }

    // Ensure Antigravity UI ZW() always sees at least one selectable non-WW planner/executor model
    // when upstream removed defaults (e.g. rule targets a gemini-pro-orchestrator* variant).
    if matched_remote_count == 0 {
        let has_non_ww_role = existing_lower.iter().any(|id| !is_native_orchestrator_id(id));
        if is_orchestrator || !has_non_ww_role {
            additions.extend(non_agent_picker_slugs.into_iter().take(4));
            if is_orchestrator && !existing_lower.contains("gemini-4-hydrogen") {
                additions.push("gemini-4-hydrogen".to_owned());
            }
        }
    }

    append_unique_strings_to_vec(arr, &additions)
}

fn append_unique_strings(target: Option<&mut Value>, additions: &[String]) -> bool {
    let Some(arr) = target.and_then(Value::as_array_mut) else {
        return false;
    };
    append_unique_strings_to_vec(arr, additions)
}

fn append_unique_strings_to_vec(arr: &mut Vec<Value>, additions: &[String]) -> bool {
    let mut seen: HashSet<String> = arr
        .iter()
        .filter_map(Value::as_str)
        .map(ToOwned::to_owned)
        .collect();
    let mut changed = false;
    for item in additions {
        if !item.is_empty() && seen.insert(item.clone()) {
            arr.push(Value::String(item.clone()));
            changed = true;
        }
    }
    changed
}

fn sanitize_part(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut prev_dash = true;
    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            out.push('-');
            prev_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AuthStyle, RemoteConfig};

    fn sample_cfg() -> BridgeConfig {
        BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: "http://127.0.0.1:8317/v1beta".to_owned(),
                auth_style: AuthStyle::GoogApiKey,
                api_key: String::new(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![
                CustomModelConfig {
                    id: "cpa/claude-opus-5-5-low".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-low".to_owned(),
                    display_name: "Claude Opus 5.5 (Low)".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
                    id: "cpa/claude-opus-5-5-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-high".to_owned(),
                    display_name: "Claude Opus 5.5 (High)".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![NativeRole::Orchestrator, NativeRole::Executor],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
            ],
            ..BridgeConfig::default()
        }
    }

    #[test]
    fn merges_catalog_and_groups_thinking_levels() {
        let mut cfg = sample_cfg();
        cfg.hide_mapped_duplicates_in_picker = false;
        let mut upstream = json!({
            "models": {
                "claude-opus-5-5-high": { "model": "MODEL_PLACEHOLDER_M1", "displayName": "Claude Opus 5.5 (High)" }
            },
            "groupedModels": {
                "claude-opus-5-5": {
                    "displayName": "Claude Opus 5.5",
                    "defaultThinkingSuffix": "medium",
                    "supportedThinkingLevels": []
                }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["claude-opus-5-5-high"] }] }]
        });

        merge_catalog(&mut upstream, &cfg);

        let grouped = &upstream["groupedModels"]["custom-cpa-claude-opus-5-5"];
        assert_eq!(grouped["displayName"], "Claude Opus 5.5 (Remote)");
        assert_eq!(grouped["defaultThinkingSuffix"], "high");
        assert_eq!(grouped["supportedThinkingLevels"].as_array().expect("arr").len(), 2);
        assert_eq!(
            upstream["models"]["custom-cpa-claude-opus-5-5-low"]["thinkingLevel"],
            1
        );
        assert_eq!(
            upstream["models"]["custom-cpa-claude-opus-5-5-high"]["thinkingLevel"],
            3
        );
    }

    #[test]
    fn maps_all_effort_suffixes_to_v1internal_thinking_level_enums() {
        let mut cfg = sample_cfg();
        cfg.hide_mapped_duplicates_in_picker = false;
        cfg.models.clear();
        for suffix in ["minimal", "low", "medium", "high", "xhigh", "max"] {
            cfg.models.push(CustomModelConfig {
                id: format!("cpa/gemini-4-neon-{suffix}"),
                remote_id: "cpa".to_owned(),
                upstream_model: format!("gemini-4-neon-{suffix}"),
                display_name: "Gemini 4 Neon".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            });
        }

        let mut upstream = json!({ "models": {} });
        merge_catalog(&mut upstream, &cfg);

        for (suffix, expected) in [
            ("minimal", 4),
            ("low", 1),
            ("medium", 2),
            ("high", 3),
            ("xhigh", 7),
            ("max", 6),
        ] {
            let slug = format!("custom-cpa-gemini-4-neon-{suffix}");
            assert_eq!(
                upstream["models"][&slug]["thinkingLevel"], expected,
                "unexpected thinkingLevel for {slug}"
            );
        }
    }

    #[test]
    fn merges_orchestrator_roles_in_aicode_and_cloud_code() {
        let cfg = sample_cfg();
        let mut aicode = json!({
            "experimentConfig": {
                "experimentFlags": [{
                    "name": "orchestrator-model-roles",
                    "stringValue": "{\"orchestrators\":[\"gemini-4-neon\"],\"executors\":[\"gemini-4-hydrogen\"]}"
                }]
            }
        });
        assert!(merge_orchestrator_roles(&mut aicode, &cfg));
        let raw = aicode["experimentConfig"]["experimentFlags"][0]["stringValue"]
            .as_str()
            .expect("str");
        let parsed: Value = serde_json::from_str(raw).expect("json");
        let orch = parsed["orchestrators"].as_array().expect("orch");
        assert!(orch.contains(&json!("custom-cpa-claude-opus-5-5-high")));
        assert!(orch.contains(&json!("custom-cpa-claude-opus-5-5")));
    }

    #[test]
    fn disables_aicode_routing_flags_in_cloud_code_and_baic_responses() {
        let cfg = sample_cfg();
        let mut cc = json!({
            "flags": [
                { "name": "use-aicode-mendel", "boolValue": true },
                { "name": "shadow-call-aicode-mendel", "boolValue": true },
                { "name": "use-aicode-jetski-endpoint", "boolValue": true },
                { "name": "use-aicode-preprod-endpoint", "boolValue": true },
                { "name": "enable-inference-traffic-migration", "boolValue": true },
                { "name": "shadow-call-aicode-models", "boolValue": true },
                { "name": "unrelated-flag", "boolValue": true },
                {
                    "name": "orchestrator-model-roles",
                    "stringValue": "{\"orchestrators\":[\"gemini-4-neon\"],\"executors\":[\"gemini-4-hydrogen\"]}"
                }
            ]
        });
        assert!(merge_orchestrator_roles(&mut cc, &cfg));
        let flags = cc["flags"].as_array().expect("flags");
        for name in AICODE_ROUTING_FLAGS {
            let entry = flags.iter().find(|f| f["name"] == *name).expect("flag");
            assert_eq!(entry["boolValue"], false, "expected {name} forced false");
        }
        assert_eq!(
            flags.iter().find(|f| f["name"] == "unrelated-flag").expect("unrelated")["boolValue"],
            true
        );

        // Even with zero opted-in orchestrator/executor roles, AICode routing flags are still
        // disabled so Antigravity stays on Cloud Code transport without synthesizing roles.
        let mut empty_cfg = sample_cfg();
        for m in &mut empty_cfg.models {
            m.native_roles.clear();
        }
        let mut baic_snake = json!({
            "experiment_config": {
                "experiment_flags": [
                    { "name": "use-aicode-mendel", "bool_value": true },
                    { "name": "shadow-call-aicode-models", "int_value": 1 },
                    { "name": "use-aicode-jetski-endpoint", "string_value": "true" }
                ]
            }
        });
        assert!(merge_orchestrator_roles(&mut baic_snake, &empty_cfg));
        let snake_flags = baic_snake["experiment_config"]["experiment_flags"]
            .as_array()
            .expect("snake_flags");
        assert_eq!(snake_flags.len(), AICODE_ROUTING_FLAGS.len());
        for name in AICODE_ROUTING_FLAGS {
            let entry = snake_flags
                .iter()
                .find(|f| f["name"] == *name)
                .expect("snake flag");
            assert_eq!(entry["bool_value"], false, "expected {name} forced false");
            assert!(entry.get("int_value").is_none());
            assert!(entry.get("string_value").is_none());
        }
        assert!(!merge_orchestrator_roles(&mut baic_snake, &empty_cfg));

        let mut truthy_camel = json!({
            "flags": [
                { "name": "use-aicode-fetch-licenses", "intValue": 1 },
                { "name": "shadow-call-aicode-fetch-licenses", "stringValue": "true" }
            ]
        });
        assert!(merge_orchestrator_roles(&mut truthy_camel, &empty_cfg));
        let camel_flags = truthy_camel["flags"].as_array().expect("camel_flags");
        assert_eq!(camel_flags.len(), AICODE_ROUTING_FLAGS.len());
        for name in AICODE_ROUTING_FLAGS {
            let entry = camel_flags
                .iter()
                .find(|f| f["name"] == *name)
                .expect("camel flag");
            assert_eq!(entry["boolValue"], false, "expected {name} forced false");
            assert!(entry.get("intValue").is_none());
            assert!(entry.get("stringValue").is_none());
        }
    }

    #[test]
    fn merges_custom_models_and_roles_into_baic_fetch_config() {
        let mut cfg = sample_cfg();
        cfg.global_max_context_window = Some(512_000);
        let mut baic = json!({
            "availableExperiences": [{
                "name": "gemini-4-neon-high",
                "model": {
                    "modelId": "gemini-4-neon-high",
                    "displayName": "Gemini 4 Neon (High)",
                    "inputTokenLimit": 1000000,
                    "outputTokenLimit": 65536,
                    "modelProvider": "GOOGLE"
                },
                "surfaceConfig": {
                    "clientModelEnumName": "MODEL_PLACEHOLDER_M100",
                    "modelExperiments": {}
                }
            }],
            "agySurfaceConfig": {
                "agentExperiences": {
                    "experienceNames": ["gemini-4-neon-high"],
                    "defaultExperience": "gemini-4-neon-high"
                }
            },
            "experimentConfig": {
                "experimentFlags": [
                    { "name": "use-aicode-mendel", "boolValue": true },
                    {
                        "name": "orchestrator-model-roles",
                        "stringValue": "{\"orchestrators\":[\"gemini-4-neon\"],\"executors\":[\"gemini-4-hydrogen\"]}"
                    }
                ]
            }
        });

        let (slots, _, modified) = merge_baic_config_catalog(&mut baic, &cfg, None, None);
        assert!(modified);
        assert!(!slots.is_empty());

        let exps = baic["availableExperiences"].as_array().expect("exps");
        assert!(exps.iter().any(|e| e["name"] == "custom-cpa-claude-opus-5-5-high"));
        assert!(exps.iter().any(|e| e["name"] == "gemini-pro-orchestrator"));
        assert!(exps.iter().any(|e| e["name"] == "gemini-flash-worker-agy"));
        assert_eq!(exps[0]["model"]["inputTokenLimit"], 512_000);
        assert!(
            exps[0]["surfaceConfig"]["modelExperiments"]
                .get(CHECKPOINTER_EXPERIMENT_KEY)
                .is_some()
        );

        let agent_names = baic["agySurfaceConfig"]["agentExperiences"]["experienceNames"]
            .as_array()
            .expect("agent_names");
        assert!(agent_names.contains(&json!("custom-cpa-claude-opus-5-5-high")));
        assert!(agent_names.contains(&json!("gemini-pro-orchestrator")));
        assert!(!agent_names.contains(&json!("gemini-flash-worker-agy")));

        assert!(merge_orchestrator_roles(&mut baic, &cfg));
        let flags = baic["experimentConfig"]["experimentFlags"].as_array().expect("flags");
        assert_eq!(
            flags.iter().find(|f| f["name"] == "use-aicode-mendel").expect("mendel")["boolValue"],
            false
        );
    }

    #[test]
    fn hides_background_and_auto_mapped_duplicates_from_picker() {
        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash-lite".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash-lite".to_owned(),
            display_name: "Gemini 3.5 Flash Lite".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        let mut upstream = json!({
            "models": {
                "claude-opus-5-5-high": { "model": "MODEL_PLACEHOLDER_M1", "displayName": "Claude Opus 5.5 (High)" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["claude-opus-5-5-high"] }] }]
        });
        merge_catalog(&mut upstream, &cfg);
        assert!(upstream["models"].get("custom-cpa-gemini-3-5-flash-lite").is_none());
        assert!(upstream["models"].get("custom-cpa-claude-opus-5-5-high").is_none());
        assert!(upstream["models"].get("custom-cpa-claude-opus-5-5-low").is_some());
    }

    #[test]
    fn promotes_opted_in_background_native_model_into_sorts_and_roles() {
        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.8-flash-tiered".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.8-flash-tiered".to_owned(),
            display_name: "Gemini 3.8 Flash (Tiered)".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![NativeRole::Executor],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        let mut upstream = json!({
            "models": {
                "gemini-3.8-flash-tiered": { "model": "MODEL_PLACEHOLDER_M20", "displayName": "Gemini 3.8 Flash (Tiered)" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["gemini-4-neon-high"] }] }]
        });
        merge_catalog(&mut upstream, &cfg);

        // Deduplicated native entry is promoted into agentModelSorts and recommended=true
        let sort_ids = upstream["agentModelSorts"][0]["groups"][0]["modelIds"]
            .as_array()
            .expect("modelIds");
        assert!(sort_ids.contains(&json!("gemini-3.8-flash-tiered")));
        assert_eq!(upstream["models"]["gemini-3.8-flash-tiered"]["recommended"], true);

        // Both native ID and custom slug are included in opted_in_role_ids for executors
        let (_, exec) = opted_in_role_ids(&cfg);
        assert!(exec.contains(&"gemini-3.8-flash-tiered".to_owned()));
        assert!(exec.contains(&"custom-cpa-gemini-3-8-flash-tiered".to_owned()));
    }

    #[test]
    fn injects_orchestrator_and_worker_models_and_selection_flags_when_upstream_omits_them() {
        use crate::config::InterceptRule;

        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-pro-orchestrator-neon".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-pro-orchestrator-neon".to_owned(),
            display_name: "Orchestrator (Neon)".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        cfg.rules.push(InterceptRule {
            id: "orch".to_owned(),
            label: "Native: gemini-pro-orchestrator".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-pro-orchestrator".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/claude-opus-5-5-high".to_owned()),
        });
        cfg.rules.push(InterceptRule {
            id: "worker".to_owned(),
            label: "Native: gemini-flash-worker-agy".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-flash-worker-agy".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/claude-opus-5-5-low".to_owned()),
        });

        let mut upstream = json!({
            "models": {
                "gemini-4-hydrogen-xhigh": { "model": "MODEL_PLACEHOLDER_M531", "displayName": "Gemini 4 Hydrogen (XHigh)" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["gemini-4-hydrogen-xhigh"] }] }]
        });
        merge_catalog(&mut upstream, &cfg);

        // Native keys (no custom- prefix) are injected for Antigravity VW(modelId) matching.
        assert_eq!(upstream["models"]["gemini-pro-orchestrator"]["model"], "MODEL_PLACEHOLDER_M667");
        assert_eq!(upstream["models"]["gemini-pro-orchestrator-neon"]["model"], "MODEL_PLACEHOLDER_M681");
        assert_eq!(upstream["models"]["gemini-flash-worker-agy"]["model"], "MODEL_PLACEHOLDER_M669");
        assert!(upstream["models"].get("custom-cpa-gemini-pro-orchestrator-neon").is_none());

        let sort_ids = upstream["agentModelSorts"][0]["groups"][0]["modelIds"]
            .as_array()
            .expect("modelIds");
        assert!(sort_ids.contains(&json!("gemini-pro-orchestrator")));
        assert!(sort_ids.contains(&json!("gemini-pro-orchestrator-neon")));
        // Worker model stays hidden from the main chat picker.
        assert!(!sort_ids.contains(&json!("gemini-flash-worker-agy")));

        // Missing flags in AICode FetchConfig are synthesized with enable-orchestrator-model-selection=true
        // and rule target IDs merged into orchestrators/executors.
        let mut aicode = json!({ "experimentConfig": {} });
        assert!(merge_orchestrator_roles(&mut aicode, &cfg));
        let flags = aicode["experimentConfig"]["experimentFlags"]
            .as_array()
            .expect("experimentFlags");
        let sel = flags
            .iter()
            .find(|f| f["name"] == "enable-orchestrator-model-selection")
            .expect("selection flag");
        assert_eq!(sel["boolValue"], true);
        let roles_raw = flags
            .iter()
            .find(|f| f["name"] == "orchestrator-model-roles")
            .and_then(|f| f["stringValue"].as_str())
            .expect("roles flag");
        let roles: Value = serde_json::from_str(roles_raw).expect("json");
        let exec_roles = roles["executors"].as_array().expect("exec");
        assert!(exec_roles.contains(&json!("custom-cpa-claude-opus-5-5-low")));
        assert!(exec_roles.contains(&json!("gemini-4-hydrogen")));
    }

    #[test]
    fn expands_upstream_orchestrator_roles_to_custom_remote_slugs_without_native_roles() {
        use crate::config::InterceptRule;

        let mut cfg = sample_cfg();
        for m in &mut cfg.models {
            m.native_roles.clear();
        }
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-4-neon-high".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-4-neon-high".to_owned(),
            display_name: "Gemini 4 Neon (High)".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-pro-orchestrator-neon".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-pro-orchestrator-neon".to_owned(),
            display_name: "Orchestrator (Neon)".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        cfg.rules.push(InterceptRule {
            id: "orch".to_owned(),
            label: "Native: gemini-pro-orchestrator".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-pro-orchestrator".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/gemini-pro-orchestrator-neon".to_owned()),
        });

        let mut aicode = json!({
            "experimentConfig": {
                "experimentFlags": [{
                    "name": "orchestrator-model-roles",
                    "stringValue": "{\"orchestrators\":[\"gemini-4-neon\",\"claude-opus-5-5\"],\"executors\":[\"gemini-4-hydrogen\",\"gemini-4-neon\"]}"
                }]
            }
        });
        assert!(merge_orchestrator_roles(&mut aicode, &cfg));
        let flags = aicode["experimentConfig"]["experimentFlags"].as_array().expect("arr");
        assert_eq!(
            flags
                .iter()
                .find(|f| f["name"] == "enable-orchestrator-model-selection")
                .and_then(|f| f["boolValue"].as_bool()),
            Some(true)
        );
        let raw = flags
            .iter()
            .find(|f| f["name"] == "orchestrator-model-roles")
            .and_then(|f| f["stringValue"].as_str())
            .expect("roles");
        let roles: Value = serde_json::from_str(raw).expect("json");
        let orch = roles["orchestrators"].as_array().expect("orch");
        assert!(orch.contains(&json!("custom-cpa-gemini-4-neon")));
        assert!(orch.contains(&json!("custom-cpa-claude-opus-5-5")));
    }

    #[test]
    fn hides_disabled_suffix_models_from_catalog_and_native_extraction() {
        let mut upstream = json!({
            "models": {
                "claude-opus-5-5-disabled": { "model": "MODEL_PLACEHOLDER_M1", "displayName": "Claude Opus 5.5", "disabled": true },
                "gemini-4-neon-disabled": { "model": "MODEL_PLACEHOLDER_M2", "displayName": "Gemini 4 Neon", "disabled": true },
                "gemini-4-hydrogen-xhigh": { "model": "MODEL_PLACEHOLDER_M3", "displayName": "Gemini 4 Hydrogen (XHigh)" }
            },
            "groupedModels": {
                "claude-opus-5-5-disabled": { "displayName": "Claude Opus 5.5" }
            },
            "agentModelSorts": [{
                "displayName": "Recommended",
                "groups": [{
                    "modelIds": ["claude-opus-5-5-disabled", "gemini-4-neon-disabled", "gemini-4-hydrogen-xhigh"]
                }]
            }]
        });

        let extracted = extract_native_catalog_models(&upstream);
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].0, "gemini-4-hydrogen-xhigh");

        merge_catalog(&mut upstream, &BridgeConfig::default());
        assert!(upstream["models"].get("claude-opus-5-5-disabled").is_none());
        assert!(upstream["models"].get("gemini-4-neon-disabled").is_none());
        assert!(upstream["models"].get("gemini-4-hydrogen-xhigh").is_some());
        assert!(upstream["groupedModels"].get("claude-opus-5-5-disabled").is_none());
        let sort_ids = upstream["agentModelSorts"][0]["groups"][0]["modelIds"]
            .as_array()
            .expect("modelIds");
        assert_eq!(sort_ids, &vec![json!("gemini-4-hydrogen-xhigh")]);
    }

    #[test]
    fn learns_thinking_levels_from_google_catalog_with_fallback() {
        let mut upstream = json!({
            "models": {
                "gemini-4-hydrogen-xhigh": { "model": "MODEL_PLACEHOLDER_M1", "thinkingLevel": 9 },
                "gemini-4-hydrogen-high": { "model": "MODEL_PLACEHOLDER_M2", "thinkingLevel": "HIGH" },
                "gemini-4-hydrogen-max": { "model": "MODEL_PLACEHOLDER_M3", "thinkingLevel": 11, "disabled": true }
            }
        });
        let mut cfg = sample_cfg();
        cfg.models = ["minimal", "high", "xhigh", "max"]
            .into_iter()
            .map(|suffix| CustomModelConfig {
                id: format!("cpa/gemini-4-neon-{suffix}"),
                remote_id: "cpa".to_owned(),
                upstream_model: format!("gemini-4-neon-{suffix}"),
                display_name: format!("Gemini 4 Neon ({suffix})"),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_048_576,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            })
            .collect();

        merge_catalog(&mut upstream, &cfg);

        assert_eq!(upstream["models"]["custom-cpa-gemini-4-neon-xhigh"]["thinkingLevel"], json!(9));
        assert_eq!(upstream["models"]["custom-cpa-gemini-4-neon-high"]["thinkingLevel"], json!("HIGH"));
        assert_eq!(upstream["models"]["custom-cpa-gemini-4-neon-max"]["thinkingLevel"], json!(11));
        assert_eq!(upstream["models"]["custom-cpa-gemini-4-neon-minimal"]["thinkingLevel"], json!(4));
    }

    #[test]
    fn inherits_icon_details_and_provider_from_google_catalog_including_disabled_entries() {
        let gemini_icon = json!({ "uri": "https://example.com/gemini.svg", "darkUri": "https://example.com/gemini-dark.svg" });
        let claude_icon = json!({ "uri": "https://example.com/claude.svg", "darkUri": "https://example.com/claude-dark.svg" });
        let mut upstream = json!({
            "models": {
                "gemini-4-hydrogen-xhigh": {
                    "model": "MODEL_PLACEHOLDER_M1",
                    "modelProvider": "MODEL_PROVIDER_GOOGLE",
                    "iconDetails": gemini_icon
                },
                "claude-opus-5-5-disabled": {
                    "model": "MODEL_PLACEHOLDER_M2",
                    "modelProvider": "MODEL_PROVIDER_GOOGLE",
                    "disabled": true,
                    "iconDetails": claude_icon
                }
            }
        });
        let mut cfg = sample_cfg();
        cfg.hide_background_in_picker = true;
        cfg.models = vec![
            ("gemini-4-neon-high", "Gemini 4 Neon (High)"),
            ("claude-opus-5-5-high", "Claude Opus 5.5 (High)"),
            ("claude-sonnet-5-5-high", "Claude Sonnet 5.5 (High)"),
            ("gemini-4-hydrogen-tiered-high", "Gemini 4 Hydrogen (Tiered High)"),
        ]
        .into_iter()
        .map(|(id, name)| CustomModelConfig {
            id: format!("cpa/{id}"),
            remote_id: "cpa".to_owned(),
            upstream_model: id.to_owned(),
            display_name: name.to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 1_048_576,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        })
        .collect();

        merge_catalog(&mut upstream, &cfg);

        assert_eq!(
            upstream["models"]["custom-cpa-gemini-4-neon-high"]["modelProvider"],
            json!("MODEL_PROVIDER_GOOGLE")
        );
        assert_eq!(
            upstream["models"]["custom-cpa-gemini-4-neon-high"]["iconDetails"],
            gemini_icon
        );
        assert_eq!(
            upstream["models"]["custom-cpa-claude-opus-5-5-high"]["modelProvider"],
            json!("MODEL_PROVIDER_ANTHROPIC")
        );
        assert_eq!(
            upstream["models"]["custom-cpa-claude-opus-5-5-high"]["iconDetails"],
            claude_icon
        );
        assert_eq!(
            upstream["models"]["custom-cpa-claude-sonnet-5-5-high"]["modelProvider"],
            json!("MODEL_PROVIDER_ANTHROPIC")
        );
        assert_eq!(
            upstream["models"]["custom-cpa-claude-sonnet-5-5-high"]["iconDetails"],
            claude_icon
        );
        assert!(upstream["models"].get("custom-cpa-gemini-4-hydrogen-tiered-high").is_none());
    }

    #[test]
    fn picker_models_past_32_skipped_native_models_receive_slots_and_slot_map() {
        use crate::routing::{RouteDecision, resolve_route};

        let mut cfg = sample_cfg();
        cfg.models.clear();
        let mut upstream_models = Map::new();
        for i in 0..35 {
            let native_id = format!("native-dup-{i:02}");
            upstream_models.insert(
                native_id.clone(),
                json!({
                    "model": format!("MODEL_PLACEHOLDER_M{}", 10 + i),
                    "displayName": format!("Native Dup {i:02}")
                }),
            );
            cfg.models.push(CustomModelConfig {
                id: format!("cpa/{native_id}"),
                remote_id: "cpa".to_owned(),
                upstream_model: native_id,
                display_name: format!("Native Dup {i:02}"),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            });
        }
        for (id, name) in [("gpt-5.6-terra", "GPT 5.6 Terra"), ("gpt-6-luna", "GPT 6.0 Luna")] {
            cfg.models.push(CustomModelConfig {
                id: format!("cpa/{id}"),
                remote_id: "cpa".to_owned(),
                upstream_model: id.to_owned(),
                display_name: name.to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            });
        }

        let mut upstream = json!({
            "models": upstream_models,
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }]
        });
        let slots = merge_catalog(&mut upstream, &cfg);

        assert!(upstream["models"].get("custom-cpa-gpt-5-6-terra").is_some());
        assert!(upstream["models"].get("custom-cpa-gpt-6-luna").is_some());
        let sort_ids = upstream["agentModelSorts"][0]["groups"][0]["modelIds"]
            .as_array()
            .expect("modelIds");
        assert!(sort_ids.contains(&json!("custom-cpa-gpt-5-6-terra")));
        assert!(sort_ids.contains(&json!("custom-cpa-gpt-6-luna")));

        let terra_slot = upstream["models"]["custom-cpa-gpt-5-6-terra"]["model"]
            .as_str()
            .expect("terra slot")
            .to_ascii_lowercase();
        let luna_slot = upstream["models"]["custom-cpa-gpt-6-luna"]["model"]
            .as_str()
            .expect("luna slot")
            .to_ascii_lowercase();
        assert_eq!(slots.get(&terra_slot).map(String::as_str), Some("cpa/gpt-5.6-terra"));
        assert_eq!(slots.get(&luna_slot).map(String::as_str), Some("cpa/gpt-6-luna"));

        for (slot_key, expected_id) in [(&terra_slot, "cpa/gpt-5.6-terra"), (&luna_slot, "cpa/gpt-6-luna")] {
            let mapped_id = slots.get(slot_key).expect("mapped model id");
            match resolve_route(&cfg, mapped_id, false) {
                RouteDecision::Remote { chain, .. } => {
                    assert_eq!(chain[0].model.id, *expected_id);
                }
                RouteDecision::Account { .. } => panic!("expected remote route for {mapped_id}"),
            }
        }
    }

    #[test]
    fn overrides_quota_info_for_native_models_routed_to_remote_only() {
        use crate::config::InterceptRule;

        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash".to_owned(),
            display_name: "Gemini 3.5 Flash".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: false,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        // Wildcard Account rule overrides auto-map for *flash*.
        cfg.rules.push(InterceptRule {
            id: "flash-account".to_owned(),
            label: "Flash to Account".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "*flash*".to_owned(),
            target: RouteTarget::Account,
            target_model_id: None,
        });

        let mut upstream = json!({
            "models": {
                "claude-opus-5-5-high": {
                    "model": "MODEL_PLACEHOLDER_M1",
                    "displayName": "Claude Opus 5.5 (High)",
                    "quotaInfo": { "remainingFraction": 0.0, "resetTime": "2026-12-11T00:00:00Z" },
                    "isExhausted": true,
                    "disabledReason": "quota"
                },
                "gemini-3.5-flash": {
                    "model": "MODEL_PLACEHOLDER_M2",
                    "displayName": "Gemini 3.5 Flash",
                    "quotaInfo": { "remainingFraction": 0.0, "resetTime": "2026-12-11T00:00:00Z" },
                    "isExhausted": true
                }
            }
        });

        merge_catalog(&mut upstream, &cfg);

        // Auto-mapped Remote model gets fresh unlimited quota metadata.
        let opus = &upstream["models"]["claude-opus-5-5-high"];
        assert_eq!(opus["quotaInfo"], json!({ "remainingFraction": 1.0 }));
        assert!(opus.get("isExhausted").is_none());
        assert!(opus.get("disabledReason").is_none());

        // Account-routed model preserves Google's original quota metadata untouched.
        let flash = &upstream["models"]["gemini-3.5-flash"];
        assert_eq!(flash["quotaInfo"]["remainingFraction"], json!(0.0));
        assert_eq!(flash["quotaInfo"]["resetTime"], json!("2026-12-11T00:00:00Z"));
        assert_eq!(flash["isExhausted"], json!(true));
    }

    #[test]
    fn reuses_cached_google_icons_and_falls_back_to_builtin_svg_for_remote_providers() {
        let pro_claude_icon = json!({
            "uri": "https://example.com/pro-claude.svg",
            "darkUri": "https://example.com/pro-claude-dark.svg"
        });
        let mut pro_catalog = json!({
            "models": {
                "claude-opus-5-5-high": {
                    "model": "MODEL_PLACEHOLDER_M1",
                    "modelProvider": "MODEL_PROVIDER_ANTHROPIC",
                    "iconDetails": pro_claude_icon
                }
            }
        });
        let (_, learned_from_pro) = merge_catalog_with_icons(&mut pro_catalog, &sample_cfg(), None, None);

        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gpt-6-luna".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gpt-6-luna".to_owned(),
            display_name: "GPT 6.0 Luna".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });

        // Free catalog has only Gemini; cached Pro Claude icon applies to Claude while GPT gets SVG fallback.
        let mut free_catalog = json!({
            "models": {
                "gemini-4-hydrogen-high": {
                    "model": "MODEL_PLACEHOLDER_M2",
                    "modelProvider": "MODEL_PROVIDER_GOOGLE"
                }
            }
        });
        merge_catalog_with_icons(&mut free_catalog, &cfg, Some(&learned_from_pro), None);
        assert_eq!(
            free_catalog["models"]["custom-cpa-claude-opus-5-5-high"]["iconDetails"],
            pro_claude_icon
        );
        let gpt_uri = free_catalog["models"]["custom-cpa-gpt-6-luna"]["iconDetails"]["uri"]
            .as_str()
            .expect("gpt uri");
        assert!(gpt_uri.starts_with("data:image/svg+xml;utf8,%3Csvg"));
        assert!(!gpt_uri.contains('#'));

        // Cold start with empty cache gives both Claude and GPT valid SVG fallback icons.
        let mut cold_free = json!({ "models": {} });
        let (_, live_cold) = merge_catalog_with_icons(&mut cold_free, &cfg, None, None);
        assert!(live_cold.by_provider.is_empty());
        let claude_uri = cold_free["models"]["custom-cpa-claude-opus-5-5-high"]["iconDetails"]["uri"]
            .as_str()
            .expect("claude fallback uri");
        assert!(claude_uri.starts_with("data:image/svg+xml;utf8,%3Csvg"));
        assert!(!claude_uri.contains('#'));
    }

    #[test]
    fn allocates_dynamic_placeholders_past_32_and_preserves_sticky_slots() {
        let mut cfg = sample_cfg();
        cfg.models.clear();
        for i in 0..45 {
            cfg.models.push(CustomModelConfig {
                id: format!("cpa/model-{i:02}"),
                remote_id: "cpa".to_owned(),
                upstream_model: format!("model-{i:02}"),
                display_name: format!("Model {i:02}"),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            });
        }

        // Upstream occupies M334 and M800; allocator must skip both and still fit all 45 models.
        let mut upstream = json!({
            "models": {
                "google-occupied-a": { "model": "MODEL_PLACEHOLDER_M334", "displayName": "Occupied A" },
                "google-occupied-b": { "model": "MODEL_PLACEHOLDER_M800", "displayName": "Occupied B" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }]
        });
        let (first_slots, _) = merge_catalog_with_icons(&mut upstream, &cfg, None, None);
        assert_eq!(first_slots.len(), 45);
        assert!(!first_slots.contains_key("model_placeholder_m334"));
        assert!(!first_slots.contains_key("model_placeholder_m800"));
        // First 31 fit in M335..M365, remaining 14 spill dynamically into M801..M814.
        assert_eq!(
            upstream["models"]["custom-cpa-model-00"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M335")
        );
        assert_eq!(
            upstream["models"]["custom-cpa-model-31"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M801")
        );
        assert_eq!(
            upstream["models"]["custom-cpa-model-44"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M814")
        );

        // Prepending a new model must not shift any existing model's persisted sticky slot.
        cfg.models.insert(
            0,
            CustomModelConfig {
                id: "cpa/model-new".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "model-new".to_owned(),
                display_name: "Model New".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
        );
        let mut upstream2 = json!({
            "models": {
                "google-occupied-a": { "model": "MODEL_PLACEHOLDER_M334", "displayName": "Occupied A" },
                "google-occupied-b": { "model": "MODEL_PLACEHOLDER_M800", "displayName": "Occupied B" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }]
        });
        let (second_slots, _) = merge_catalog_with_icons(&mut upstream2, &cfg, None, Some(&first_slots));
        assert_eq!(second_slots.len(), 46);
        assert_eq!(
            upstream2["models"]["custom-cpa-model-00"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M335")
        );
        assert_eq!(
            upstream2["models"]["custom-cpa-model-44"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M814")
        );
        assert_eq!(
            upstream2["models"]["custom-cpa-model-new"]["model"].as_str(),
            Some("MODEL_PLACEHOLDER_M815")
        );
    }

    #[test]
    fn mirror_remote_catalog_prunes_google_only_chat_models_and_keeps_matches_overrides_and_background() {
        use crate::config::{InterceptRule, RouteTarget, RuleKind};

        let mut cfg = sample_cfg();
        cfg.mirror_remote_catalog = true;
        // Remote (CPA) only has gemini-4-hydrogen-xhigh and gemini-4-neon-{high,xhigh} (no Claude, no Argon).
        cfg.models = vec![
            CustomModelConfig {
                id: "cpa/gemini-4-hydrogen-xhigh".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-hydrogen-xhigh".to_owned(),
                display_name: "Gemini 4 Hydrogen".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/gemini-4-neon-high".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-neon-high".to_owned(),
                display_name: "Gemini 4 Neon (High)".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/gemini-4-neon-xhigh".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-neon-xhigh".to_owned(),
                display_name: "Gemini 4 Neon".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/gpt-6-luna".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gpt-6-luna".to_owned(),
                display_name: "GPT 6.0 Luna".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
        ];
        // 100% Remote catch-all + explicit Account pin for claude-sonnet-5-5-high + manual override for gemini-4-argon-high.
        cfg.rules = vec![
            InterceptRule {
                id: "acc-sonnet".to_owned(),
                label: "Account Sonnet".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "claude-sonnet-5-5-high".to_owned(),
                target: RouteTarget::Account,
                target_model_id: None,
            },
            InterceptRule {
                id: "manual-argon".to_owned(),
                label: "Manual Argon".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "gemini-4-argon-high".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: Some("cpa/gemini-4-neon-xhigh".to_owned()),
            },
            InterceptRule {
                id: "catch-all".to_owned(),
                label: "All".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "*".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: None,
            },
        ];

        let mut upstream = json!({
            "defaultAgentModelId": "claude-opus-5-5-high",
            "models": {
                "claude-opus-5-5-high": { "model": "MODEL_PLACEHOLDER_M1", "displayName": "Claude Opus 5.5 (High)" },
                "claude-opus-5-5-low": { "model": "MODEL_PLACEHOLDER_M2", "displayName": "Claude Opus 5.5 (Low)" },
                "claude-sonnet-5-5-high": { "model": "MODEL_PLACEHOLDER_M3", "displayName": "Claude Sonnet 5.5 (High)" },
                "gemini-4-argon-high": { "model": "MODEL_PLACEHOLDER_M4", "displayName": "Gemini 4 Argon (High)" },
                "gemini-4-hydrogen-low": { "model": "MODEL_PLACEHOLDER_M5", "displayName": "Gemini 4 Hydrogen (Low)" },
                "gemini-4-hydrogen-xhigh": { "model": "MODEL_PLACEHOLDER_M6", "displayName": "Gemini 4 Hydrogen (XHigh)" },
                "gemini-4-neon-medium": { "model": "MODEL_PLACEHOLDER_M7", "displayName": "Gemini 4 Neon (Medium)" },
                "gemini-4-neon-high": { "model": "MODEL_PLACEHOLDER_M8", "displayName": "Gemini 4 Neon (High)" },
                "gemini-4-neon-xhigh": { "model": "MODEL_PLACEHOLDER_M9", "displayName": "Gemini 4 Neon (XHigh)" },
                "gemini-3.5-flash-lite": { "model": "MODEL_PLACEHOLDER_M10", "displayName": "Gemini 3.5 Flash Lite" },
                "gemini-3.1-flash-image": { "model": "MODEL_PLACEHOLDER_M11", "displayName": "Gemini 3.1 Flash Image" }
            },
            "groupedModels": {
                "claude-opus-5-5": {
                    "displayName": "Claude Opus 5.5",
                    "defaultThinkingSuffix": "high",
                    "supportedThinkingLevels": [
                        { "thinkingSuffix": "low", "thinkingDisplayName": "Low" },
                        { "thinkingSuffix": "high", "thinkingDisplayName": "High" }
                    ]
                },
                "gemini-4-hydrogen": {
                    "displayName": "Gemini 4 Hydrogen",
                    "defaultThinkingSuffix": "low",
                    "supportedThinkingLevels": [
                        { "thinkingSuffix": "low", "thinkingDisplayName": "Low" },
                        { "thinkingSuffix": "xhigh", "thinkingDisplayName": "Extra High" }
                    ]
                },
                "gemini-4-neon": {
                    "displayName": "Gemini 4 Neon",
                    "defaultThinkingSuffix": "medium",
                    "supportedThinkingLevels": [
                        { "thinkingSuffix": "medium", "thinkingDisplayName": "Medium" },
                        { "thinkingSuffix": "high", "thinkingDisplayName": "High" },
                        { "thinkingSuffix": "xhigh", "thinkingDisplayName": "Extra High" }
                    ]
                }
            },
            "agentModelSorts": [{
                "displayName": "Recommended",
                "groups": [{
                    "modelIds": [
                        "claude-opus-5-5-high",
                        "claude-opus-5-5-low",
                        "claude-sonnet-5-5-high",
                        "gemini-4-argon-high",
                        "gemini-4-hydrogen-low",
                        "gemini-4-hydrogen-xhigh",
                        "gemini-4-neon-medium",
                        "gemini-4-neon-high",
                        "gemini-4-neon-xhigh"
                    ]
                }]
            }]
        });

        merge_catalog(&mut upstream, &cfg);

        // Google-only chat models missing from CPA are pruned.
        assert!(upstream["models"].get("claude-opus-5-5-high").is_none());
        assert!(upstream["models"].get("claude-opus-5-5-low").is_none());
        assert!(upstream["models"].get("gemini-4-hydrogen-low").is_none());
        assert!(upstream["models"].get("gemini-4-neon-medium").is_none());

        // Exact matches, Account overrides, valid manual overrides, background/image models, and remote-only models stay.
        assert!(upstream["models"].get("gemini-4-hydrogen-xhigh").is_some());
        assert!(upstream["models"].get("gemini-4-neon-high").is_some());
        assert!(upstream["models"].get("gemini-4-neon-xhigh").is_some());
        assert!(upstream["models"].get("claude-sonnet-5-5-high").is_some());
        assert!(upstream["models"].get("gemini-4-argon-high").is_some());
        assert!(upstream["models"].get("gemini-3.5-flash-lite").is_some());
        assert!(upstream["models"].get("gemini-3.1-flash-image").is_some());
        assert!(upstream["models"].get("custom-cpa-gpt-6-luna").is_some());

        // groupedModels pruned cleanly: 0-level & 1-level groups dropped; 2-level group keeps surviving levels & fixes default.
        assert!(upstream["groupedModels"].get("claude-opus-5-5").is_none());
        assert!(upstream["groupedModels"].get("gemini-4-hydrogen").is_none());
        let neon_group = &upstream["groupedModels"]["gemini-4-neon"];
        assert_eq!(neon_group["defaultThinkingSuffix"], "high");
        let neon_suffixes: Vec<&str> = neon_group["supportedThinkingLevels"]
            .as_array()
            .expect("neon levels")
            .iter()
            .filter_map(|v| v.get("thinkingSuffix").and_then(Value::as_str))
            .collect();
        assert_eq!(neon_suffixes, vec!["high", "xhigh"]);

        // Pruned defaultAgentModelId is repaired to a surviving picker model.
        assert_eq!(upstream["defaultAgentModelId"], "claude-sonnet-5-5-high");

        // Disabling mirror_remote_catalog preserves Google-only chat models again.
        cfg.mirror_remote_catalog = false;
        assert!(!is_hidden_by_remote_mirror(&cfg, "claude-opus-5-5-high"));
    }

    #[test]
    fn compute_usable_context_limit_option_b_scales_safely() {
        // 200K / 64K -> reserve 32_768 -> 167_232
        assert_eq!(compute_usable_context_limit(200_000, 65_536), 167_232);
        // 1M / 64K -> reserve 32_768 -> 967_232
        assert_eq!(compute_usable_context_limit(1_000_000, 65_536), 967_232);
        // 1MiB / 64K -> reserve 32_768 -> 1_015_808
        assert_eq!(compute_usable_context_limit(1_048_576, 65_536), 1_015_808);
        // 2MiB / 64K -> reserve 32_768 -> 2_064_384
        assert_eq!(compute_usable_context_limit(2_097_152, 65_536), 2_064_384);
        // 128K / 16K -> reserve 16_384 -> 111_616
        assert_eq!(compute_usable_context_limit(128_000, 16_384), 111_616);
        // Small 32KiB / 8KiB -> reserve capped at min(8192, 32768, 8192) -> 24_576
        assert_eq!(compute_usable_context_limit(32_768, 8_192), 24_576);
        // Tiny 8KiB / 4KiB -> reserve capped at cw/4 = 2048 -> 6_144
        assert_eq!(compute_usable_context_limit(8_192, 4_096), 6_144);
    }

    #[test]
    fn synthetic_remote_models_inject_checkpointer_experiments_and_large_context_presets() {
        let mut cfg = sample_cfg();
        cfg.models = vec![
            CustomModelConfig {
                id: "cpa/claude-1m".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "claude-1m".to_owned(),
                display_name: "Claude 1M".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_000_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/std-200k".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "std-200k".to_owned(),
                display_name: "Standard 200K".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/small-32k".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "small-32k".to_owned(),
                display_name: "Small 32K".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 32_768,
                max_output_tokens: 8_192,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: false,
                supports_thinking: false,
            },
        ];

        let mut upstream = json!({ "models": {} });
        merge_catalog(&mut upstream, &cfg);

        // 1M model breaks Antigravity's 256K default cap and exposes 200K / 500K / 1M presets.
        let m1m = &upstream["models"]["custom-cpa-claude-1m"];
        let exp1m = m1m["modelExperiments"]["experiments"]
            .as_object()
            .expect("experiments map");
        let base_cfg: Value = serde_json::from_str(
            exp1m["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                .as_str()
                .expect("base checkpointer str"),
        )
        .expect("base checkpointer json");
        assert_eq!(base_cfg["strategy"], "CHECKPOINT_STRATEGY_SAME_MODEL");
        assert_eq!(base_cfg["enabled"], true);
        assert_eq!(base_cfg["maxTokenLimit"], 967_232);
        assert_eq!(base_cfg["maxOutputTokens"], 16_384);
        assert_eq!(base_cfg["useModelReportedTokenCount"], true);
        // maxTokens leaves full headroom for plannerMaxOutputTokens so clamping never shrinks maxTokenLimit.
        assert!(
            m1m["maxTokens"].as_u64().expect("maxTokens")
                >= base_cfg["maxTokenLimit"].as_u64().expect("limit") + 65_536
        );

        let opts_raw = exp1m["context-window-options"]["stringValue"]
            .as_str()
            .expect("context-window-options");
        let opts_doc: Value = serde_json::from_str(opts_raw).expect("opts json");
        let opts = opts_doc["options"].as_array().expect("options array");
        let names: Vec<&str> = opts
            .iter()
            .filter_map(|o| o.get("name").and_then(Value::as_str))
            .collect();
        assert_eq!(names, vec!["200K", "500K", "1M"]);
        assert_eq!(opts[2]["expensive"], true);
        for name in &names {
            assert_ne!(*name, "Default");
            let key = format!("CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_{name}");
            let v_raw = exp1m[&key]["stringValue"]
                .as_str()
                .expect("variant checkpointer");
            let v_doc: Value = serde_json::from_str(v_raw).expect("variant json");
            assert!(v_doc["maxTokenLimit"].as_u64().expect("variant limit") > 0);
        }
        let ignores_1m = m1m["ignoreExperimentNames"].as_array().expect("ignores");
        assert!(ignores_1m.contains(&json!("checkpoint-variant")));
        assert!(!ignores_1m.contains(&json!("context-window-options")));

        // 200K model uses Option B (167_232) and omits context-window-options.
        let m200 = &upstream["models"]["custom-cpa-std-200k"];
        let exp200 = m200["modelExperiments"]["experiments"]
            .as_object()
            .expect("200k exp");
        let base200: Value = serde_json::from_str(
            exp200["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                .as_str()
                .expect("200k str"),
        )
        .expect("200k json");
        assert_eq!(base200["maxTokenLimit"], 167_232);
        assert!(!exp200.contains_key("context-window-options"));
        let ignores_200 = m200["ignoreExperimentNames"].as_array().expect("ignores");
        assert!(ignores_200.contains(&json!("checkpoint-variant")));
        assert!(ignores_200.contains(&json!("context-window-options")));

        // Small 32K model clamps summary maxOutputTokens <= model.maxOutputTokens and tokenThreshold <= usable/2.
        let m32 = &upstream["models"]["custom-cpa-small-32k"];
        let base32: Value = serde_json::from_str(
            m32["modelExperiments"]["experiments"]["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                .as_str()
                .expect("32k str"),
        )
        .expect("32k json");
        assert_eq!(base32["maxTokenLimit"], 24_576);
        assert_eq!(base32["maxOutputTokens"], 8_192);
        assert!(base32["tokenThreshold"].as_u64().expect("threshold") <= 12_288);
    }

    #[test]
    fn native_models_routed_to_remote_override_context_window_while_account_models_stay_untouched() {
        use crate::config::InterceptRule;

        let mut cfg = sample_cfg();
        cfg.mirror_remote_catalog = false;
        cfg.models = vec![
            CustomModelConfig {
                id: "cpa/gemini-4-neon-high".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-neon-high".to_owned(),
                display_name: "Gemini 4 Neon (High)".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 128_000,
                max_output_tokens: 16_384,
                custom_token_limits: true,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/big-remote".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "big-remote".to_owned(),
                display_name: "Big 1M Remote".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_048_576,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
        ];
        cfg.rules = vec![
            InterceptRule {
                id: "r-opus".to_owned(),
                label: "Opus -> Big 1M".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "claude-opus-5-5-high".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: Some("cpa/big-remote".to_owned()),
            },
            InterceptRule {
                id: "r-acct".to_owned(),
                label: "Argon -> Account".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "gemini-4-argon-high".to_owned(),
                target: RouteTarget::Account,
                target_model_id: None,
            },
        ];

        let mut upstream = json!({
            "models": {
                "gemini-4-neon-high": {
                    "model": "MODEL_PLACEHOLDER_M1",
                    "displayName": "Gemini 4 Neon (High)",
                    "maxTokens": 1_048_576,
                    "maxOutputTokens": 65_536,
                    "modelExperimentIds": ["shared-non-checkpoint-flag"],
                    "modelExperiments": {
                        "experiments": {
                            "unrelated-flag": { "boolValue": true },
                            "checkpoint-variant": { "stringValue": "google-v2" },
                            "context-window-options": { "stringValue": "{\"options\":[{\"name\":\"1M\"}]}" },
                            "CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_1M": { "stringValue": "{}" }
                        }
                    }
                },
                "claude-opus-5-5-high": {
                    "model": "MODEL_PLACEHOLDER_M2",
                    "displayName": "Claude Opus 5.5 (High)",
                    "maxTokens": 200_000,
                    "maxOutputTokens": 65_536,
                    "ignoreExperimentNames": ["context-window-options", "CASCADE_USE_EXPERIMENT_CHECKPOINTER"]
                },
                "gemini-4-argon-high": {
                    "model": "MODEL_PLACEHOLDER_M3",
                    "displayName": "Gemini 4 Argon (High)",
                    "maxTokens": 1_048_576,
                    "maxOutputTokens": 65_536
                }
            }
        });

        merge_catalog(&mut upstream, &cfg);

        // 1. Native 1M model auto-mapped to 128K remote gets capped to 111_616 usable & strips stale 1M options,
        //    while preserving unrelated experiments and modelExperimentIds.
        let neon = &upstream["models"]["gemini-4-neon-high"];
        assert_eq!(neon["maxOutputTokens"], 16_384);
        assert_eq!(neon["modelExperimentIds"], json!(["shared-non-checkpoint-flag"]));
        let neon_exps = neon["modelExperiments"]["experiments"].as_object().expect("neon exps");
        assert_eq!(neon_exps["unrelated-flag"], json!({ "boolValue": true }));
        assert!(!neon_exps.contains_key("context-window-options"));
        assert!(!neon_exps.contains_key("checkpoint-variant"));
        assert!(!neon_exps.contains_key("CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_1M"));
        let neon_cp: Value = serde_json::from_str(
            neon_exps["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                .as_str()
                .expect("neon cp"),
        )
        .expect("neon cp json");
        assert_eq!(neon_cp["maxTokenLimit"], 111_616);
        let neon_ign = neon["ignoreExperimentNames"].as_array().expect("neon ignore");
        assert!(neon_ign.contains(&json!("checkpoint-variant")));
        assert!(neon_ign.contains(&json!("context-window-options")));

        // 2. Native 200K model rule-mapped to 1MiB remote unlocks full 1_015_808 usable + presets
        //    and removes Google's ignore entries for checkpointer/context-window-options.
        let opus = &upstream["models"]["claude-opus-5-5-high"];
        let opus_exps = opus["modelExperiments"]["experiments"].as_object().expect("opus exps");
        let opus_cp: Value = serde_json::from_str(
            opus_exps["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                .as_str()
                .expect("opus cp"),
        )
        .expect("opus cp json");
        assert_eq!(opus_cp["maxTokenLimit"], 1_015_808);
        assert!(opus_exps.contains_key("context-window-options"));
        let opus_ign = opus["ignoreExperimentNames"].as_array().expect("opus ignore");
        assert!(!opus_ign.contains(&json!("context-window-options")));
        assert!(!opus_ign.contains(&json!("CASCADE_USE_EXPERIMENT_CHECKPOINTER")));
        assert!(opus_ign.contains(&json!("checkpoint-variant")));

        // 3. Native model routed to Account stays completely untouched.
        let argon = &upstream["models"]["gemini-4-argon-high"];
        assert_eq!(argon["maxTokens"], 1_048_576);
        assert!(argon.get("modelExperiments").is_none());
        assert!(argon.get("ignoreExperimentNames").is_none());
    }

    #[test]
    fn synthesizes_virtual_thinking_level_slots_and_grouped_models_only_when_metadata_present() {
        let cfg = BridgeConfig {
            master_mode: MasterMode::Remote,
            auto_map_native: true,
            mirror_remote_catalog: false,
            group_thinking_levels: true,
            models: vec![
                // Single external model WITH CPA thinking_levels -> expands into 4 virtual slots + groupedModels.
                CustomModelConfig {
                    id: "cpa/gpt-6-astra".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gpt-6-astra".to_owned(),
                    display_name: "GPT 6 Astra".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![NativeRole::Orchestrator],
                    fallback_models: vec![],
                    context_window: 400_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: vec![
                        "low".to_owned(),
                        "medium".to_owned(),
                        "high".to_owned(),
                        "xhigh".to_owned(),
                    ],
                    supports_images: true,
                    supports_thinking: true,
                },
                // External model WITHOUT thinking_levels -> 1 flat entry, NO groupedModels.
                CustomModelConfig {
                    id: "cpa/grok-plain".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "grok-plain".to_owned(),
                    display_name: "Grok Plain".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 16_384,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: false,
                    supports_thinking: false,
                },
                // Suffixed model even if thinking_levels were populated -> NEVER double-expands.
                CustomModelConfig {
                    id: "cpa/claude-opus-5-5-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-high".to_owned(),
                    display_name: "Claude Opus 5.5 (High)".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: vec!["low".to_owned(), "high".to_owned()],
                    supports_images: true,
                    supports_thinking: true,
                },
            ],
            ..BridgeConfig::default()
        };

        let mut upstream = json!({
            "models": {},
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }],
            "groupedModels": {}
        });

        let slots = merge_catalog(&mut upstream, &cfg);

        // 1. Virtual thinking levels expanded into 4 distinct models + slots + 1 groupedModels entry.
        for (suffix, expected_lvl) in [("low", 1), ("medium", 2), ("high", 3), ("xhigh", 7)] {
            let slug = format!("custom-cpa-gpt-6-astra-{suffix}");
            let entry = &upstream["models"][&slug];
            assert!(entry.is_object(), "missing {slug}");
            assert_eq!(entry["thinkingLevel"], json!(expected_lvl));
            assert_eq!(entry["supportsThinking"], json!(true));
            let slot = entry["model"].as_str().expect("slot").to_ascii_lowercase();
            let target = slots.get(&slot).expect("slot target");
            assert_eq!(decode_slot_target(target), ("cpa/gpt-6-astra", Some(suffix)));
        }
        assert!(upstream["models"].get("custom-cpa-gpt-6-astra").is_none());

        let grouped = &upstream["groupedModels"]["custom-cpa-gpt-6-astra"];
        assert_eq!(grouped["displayName"], "GPT 6 Astra");
        assert_eq!(grouped["defaultThinkingSuffix"], "high");
        let suffixes: Vec<&str> = grouped["supportedThinkingLevels"]
            .as_array()
            .expect("levels")
            .iter()
            .filter_map(|v| v["thinkingSuffix"].as_str())
            .collect();
        assert_eq!(suffixes, vec!["low", "medium", "high", "xhigh"]);

        // 2. Model without thinking_levels stays flat with NO groupedModels entry.
        assert!(upstream["models"]["custom-cpa-grok-plain"].is_object());
        assert!(upstream["groupedModels"].get("custom-cpa-grok-plain").is_none());

        // 3. Suffixed model is NOT double-expanded into `-high-low`.
        assert!(upstream["models"]["custom-cpa-claude-opus-5-5-high"].is_object());
        assert!(upstream["models"].get("custom-cpa-claude-opus-5-5-high-low").is_none());

        // 4. Sticky slots stay pinned across catalog refresh.
        let mut upstream2 = json!({
            "models": {},
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }],
            "groupedModels": {}
        });
        let (slots2, _) = merge_catalog_with_icons(&mut upstream2, &cfg, None, Some(&slots));
        assert_eq!(slots2, slots);

        // 5. Orchestrator role IDs include expanded virtual variants.
        let (orch, _) = opted_in_role_ids(&cfg);
        assert!(orch.iter().any(|id| id == "custom-cpa-gpt-6-astra"));
        assert!(orch.iter().any(|id| id == "custom-cpa-gpt-6-astra-xhigh"));
    }

    #[test]
    fn global_max_context_window_applies_hard_cap_and_soft_default_modes() {
        let base_models = vec![
            CustomModelConfig {
                id: "cpa/big-1m".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "big-1m".to_owned(),
                display_name: "Big 1M".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_000_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/small-128k".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "small-128k".to_owned(),
                display_name: "Small 128K".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 128_000,
                max_output_tokens: 16_384,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: false,
                supports_thinking: false,
            },
        ];

        let extract_cp_and_opts = |entry: &Value| -> (u32, Vec<String>) {
            let exps = entry["modelExperiments"]["experiments"].as_object().expect("exps");
            let cp: Value = serde_json::from_str(
                exps["CASCADE_USE_EXPERIMENT_CHECKPOINTER"]["stringValue"]
                    .as_str()
                    .expect("cp"),
            )
            .expect("cp json");
            let limit = cp["maxTokenLimit"].as_u64().expect("limit") as u32;
            let opts = exps
                .get("context-window-options")
                .and_then(|v| v["stringValue"].as_str())
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .and_then(|v| v["options"].as_array().cloned())
                .unwrap_or_default()
                .into_iter()
                .filter_map(|o| o["name"].as_str().map(ToOwned::to_owned))
                .collect();
            (limit, opts)
        };

        // 1. HardCap at 512K: 1M custom + 1M Account native drop to 512K (presets: 200K, 512K);
        //    128K custom and 200K Account native stay untouched.
        let cfg_hard = BridgeConfig {
            master_mode: MasterMode::Remote,
            auto_map_native: true,
            mirror_remote_catalog: false,
            global_max_context_window: Some(512_000),
            global_context_cap_mode: ContextCapMode::HardCap,
            models: base_models.clone(),
            ..BridgeConfig::default()
        };
        let mut upstream_hard = json!({
            "models": {
                "native-account-1m": {
                    "model": "MODEL_PLACEHOLDER_M1",
                    "displayName": "Native 1M",
                    "maxTokens": 1_048_576,
                    "maxOutputTokens": 65_536
                },
                "native-account-200k": {
                    "model": "MODEL_PLACEHOLDER_M2",
                    "displayName": "Native 200K",
                    "maxTokens": 200_000,
                    "maxOutputTokens": 32_768
                }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["native-account-1m", "native-account-200k"] }] }]
        });
        merge_catalog(&mut upstream_hard, &cfg_hard);

        let (big_lim, big_opts) = extract_cp_and_opts(&upstream_hard["models"]["custom-cpa-big-1m"]);
        assert_eq!(big_lim, 512_000 - 32_768);
        assert_eq!(big_opts, vec!["200K", "512K"]);

        let (small_lim, small_opts) =
            extract_cp_and_opts(&upstream_hard["models"]["custom-cpa-small-128k"]);
        assert_eq!(small_lim, 128_000 - 16_384);
        assert!(small_opts.is_empty());

        let (nat1m_lim, nat1m_opts) = extract_cp_and_opts(&upstream_hard["models"]["native-account-1m"]);
        assert_eq!(nat1m_lim, 512_000 - 32_768);
        assert_eq!(nat1m_opts, vec!["200K", "512K"]);

        assert!(upstream_hard["models"]["native-account-200k"].get("modelExperiments").is_none());

        // 2. SoftDefault at 512K: 1M starts at 512K default while keeping 1M preset selectable
        //    (and deduplicating 500K vs 512K).
        let cfg_soft = BridgeConfig {
            master_mode: MasterMode::Remote,
            auto_map_native: true,
            mirror_remote_catalog: false,
            global_max_context_window: Some(512_000),
            global_context_cap_mode: ContextCapMode::SoftDefault,
            models: base_models,
            ..BridgeConfig::default()
        };
        let mut upstream_soft = json!({
            "models": {},
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": [] }] }]
        });
        merge_catalog(&mut upstream_soft, &cfg_soft);

        let big_soft = &upstream_soft["models"]["custom-cpa-big-1m"];
        let (soft_lim, soft_opts) = extract_cp_and_opts(big_soft);
        assert_eq!(soft_lim, 512_000 - 32_768);
        assert_eq!(soft_opts, vec!["200K", "512K", "1M"]);
        assert!(big_soft["maxTokens"].as_u64().expect("maxTokens") >= 1_000_000);
    }

    #[test]
    fn deduplicated_explicit_effort_models_suppress_conflicting_virtual_thinking_slots() {
        let cfg = BridgeConfig {
            master_mode: MasterMode::Remote,
            auto_map_native: true,
            hide_mapped_duplicates_in_picker: true,
            mirror_remote_catalog: false,
            group_thinking_levels: true,
            models: vec![
                CustomModelConfig {
                    id: "cpa/gemini-4-neon".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-neon".to_owned(),
                    display_name: "Gemini 4 Neon".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 1_048_576,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: vec![
                        "low".to_owned(),
                        "medium".to_owned(),
                        "high".to_owned(),
                        "xhigh".to_owned(),
                    ],
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
                    id: "cpa/gemini-4-neon-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-neon-high".to_owned(),
                    display_name: "Gemini 4 Neon (High)".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 1_048_576,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
                    id: "cpa/gemini-4-neon-xhigh".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-neon-xhigh".to_owned(),
                    display_name: "Gemini 4 Neon (Extra High)".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 1_048_576,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
            ],
            ..BridgeConfig::default()
        };

        let mut upstream = json!({
            "models": {
                "gemini-4-neon-high": {
                    "model": "MODEL_PLACEHOLDER_M10",
                    "displayName": "Gemini 4 Neon (High)",
                    "maxTokens": 1_048_576,
                    "maxOutputTokens": 65_536
                },
                "gemini-4-neon-xhigh": {
                    "model": "MODEL_PLACEHOLDER_M11",
                    "displayName": "Gemini 4 Neon (Extra High)",
                    "maxTokens": 1_048_576,
                    "maxOutputTokens": 65_536
                }
            },
            "agentModelSorts": [{
                "displayName": "Recommended",
                "groups": [{ "modelIds": ["gemini-4-neon-high", "gemini-4-neon-xhigh"] }]
            }],
            "groupedModels": {
                "gemini-4-neon": {
                    "displayName": "Gemini 4 Neon",
                    "defaultThinkingSuffix": "high",
                    "supportedThinkingLevels": [
                        { "thinkingSuffix": "high", "thinkingDisplayName": "High" },
                        { "thinkingSuffix": "xhigh", "thinkingDisplayName": "Extra High" }
                    ]
                }
            }
        });

        let slots = merge_catalog(&mut upstream, &cfg);
        let models = upstream["models"].as_object().expect("models");

        // Bare base model stays a single entry (`custom-cpa-gemini-4-neon`) and MUST NOT
        // synthesize conflicting virtual `-high`/`-xhigh` slots or duplicate `groupedModels`.
        assert!(models.contains_key("custom-cpa-gemini-4-neon"));
        assert!(!models.contains_key("custom-cpa-gemini-4-neon-high"));
        assert!(!models.contains_key("custom-cpa-gemini-4-neon-xhigh"));
        assert!(!slots.values().any(|target| target.contains("::")),
            "unexpected virtual thinking slot target: {slots:?}"
        );
        let grouped = upstream["groupedModels"].as_object().expect("groupedModels");
        assert!(!grouped.contains_key("custom-cpa-gemini-4-neon"));
    }

    #[test]
    fn non_thinking_models_never_force_supports_thinking_or_virtual_levels() {
        let mut cfg = sample_cfg();
        cfg.hide_mapped_duplicates_in_picker = false;
        cfg.models = vec![
            CustomModelConfig {
                id: "cpa/qwen-2.5-low".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "qwen-2.5-low".to_owned(),
                display_name: "Qwen 2.5 (Low)".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 128_000,
                max_output_tokens: 16_384,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: false,
                supports_thinking: false,
            },
            CustomModelConfig {
                id: "cpa/qwen-2.5-max".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "qwen-2.5-max".to_owned(),
                display_name: "Qwen 2.5 (Max)".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 128_000,
                max_output_tokens: 16_384,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: false,
                supports_thinking: false,
            },
            CustomModelConfig {
                id: "cpa/flat-no-think".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "flat-no-think".to_owned(),
                display_name: "Flat No Think".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![NativeRole::Orchestrator],
                fallback_models: vec![],
                context_window: 128_000,
                max_output_tokens: 16_384,
                custom_token_limits: false,
                thinking_levels: vec!["low".to_owned(), "high".to_owned()],
                supports_images: false,
                supports_thinking: false,
            },
        ];

        let mut upstream = json!({ "models": {}, "groupedModels": {} });
        let slots = merge_catalog(&mut upstream, &cfg);
        for slug in ["custom-cpa-qwen-2-5-low", "custom-cpa-qwen-2-5-max"] {
            let entry = &upstream["models"][slug];
            assert_eq!(entry["supportsThinking"], false);
            assert_eq!(entry["supportsThoughtCirculation"], false);
            assert!(entry.get("thinkingLevel").is_none());
        }
        assert!(upstream["groupedModels"].get("custom-cpa-qwen-2-5").is_none());
        assert!(upstream["models"].get("custom-cpa-flat-no-think").is_some());
        assert!(upstream["models"].get("custom-cpa-flat-no-think-low").is_none());
        assert!(upstream["models"].get("custom-cpa-flat-no-think-high").is_none());
        assert!(!slots.values().any(|target| target.contains("::")));

        let (orch, _) = opted_in_role_ids(&cfg);
        assert!(orch.contains(&"custom-cpa-flat-no-think".to_owned()));
        assert!(!orch.contains(&"custom-cpa-flat-no-think-low".to_owned()));

        let mut baic = json!({
            "availableExperiences": [{
                "name": "native-a",
                "model": { "modelId": "native-a", "inputTokenLimit": 200_000, "outputTokenLimit": 32_768 },
                "surfaceConfig": { "clientModelEnumName": "MODEL_PLACEHOLDER_M10" }
            }]
        });
        merge_baic_config_catalog(&mut baic, &cfg, None, None);
        let exps = baic["availableExperiences"].as_array().expect("exps");
        assert!(exps.iter().any(|e| e["name"] == "custom-cpa-flat-no-think"));
        assert!(!exps.iter().any(|e| e["name"] == "custom-cpa-flat-no-think-low"));
    }

    #[test]
    fn baic_override_strips_stale_presets_handles_disabled_orch_and_skips_native_slots() {
        let mut cfg = sample_cfg();
        cfg.hide_background_in_picker = true;
        cfg.global_max_context_window = Some(200_000);
        cfg.global_context_cap_mode = ContextCapMode::HardCap;
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash-lite".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash-lite".to_owned(),
            display_name: "Gemini 3.5 Flash Lite".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-pro-orchestrator-neon".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-pro-orchestrator-neon".to_owned(),
            display_name: "Orchestrator (Neon)".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        });
        let mut baic = json!({
            "availableExperiences": [
                {
                    "name": "gemini-4-neon-high",
                    "model": {
                        "modelId": "gemini-4-neon-high",
                        "displayName": "Gemini 4 Neon (High)",
                        "inputTokenLimit": 1_048_576,
                        "outputTokenLimit": 65_536
                    },
                    "surfaceConfig": {
                        "clientModelEnumName": "MODEL_PLACEHOLDER_M100",
                        "modelExperiments": {
                            "unrelated-exp": { "boolValue": true },
                            "checkpoint-variant": { "stringValue": "google-v2" },
                            "context-window-options": { "stringValue": "{\"options\":[{\"name\":\"1M\"}]}" },
                            "CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_1M": { "stringValue": "{}" }
                        }
                    }
                },
                {
                    "name": "gemini-pro-orchestrator",
                    "model": { "modelId": "gemini-pro-orchestrator", "inputTokenLimit": 200_000 },
                    "surfaceConfig": { "clientModelEnumName": "MODEL_PLACEHOLDER_M667", "disabled": true }
                }
            ],
            "agySurfaceConfig": { "agentExperiences": { "experienceNames": [] } }
        });

        let (slots, _, modified) = merge_baic_config_catalog(&mut baic, &cfg, None, None);
        assert!(modified);
        // Native orch/worker slots are never persisted into assigned_slots.
        assert!(!slots.values().any(|v| is_native_orchestrator_id(v) || is_native_worker_id(v)));

        let exps = baic["availableExperiences"].as_array().expect("exps");
        // Background flash-lite is hidden in BAIC when hide_background_in_picker is true.
        assert!(!exps.iter().any(|e| e["name"] == "custom-cpa-gemini-3-5-flash-lite"));
        // Orchestrator variant already satisfies has_active_orch -> no duplicate gemini-pro-orchestrator.
        assert!(exps.iter().any(|e| e["name"] == "gemini-pro-orchestrator-neon"));
        assert!(
            !exps.iter().any(|e| {
                e["name"] == "gemini-pro-orchestrator"
                    && e["surfaceConfig"]["disabled"] != true
            })
        );

        let neon = &exps[0];
        assert_eq!(neon["model"]["inputTokenLimit"], 200_000);
        let neon_exps = neon["surfaceConfig"]["modelExperiments"].as_object().expect("exps");
        assert_eq!(neon_exps["unrelated-exp"], json!({ "boolValue": true }));
        assert!(!neon_exps.contains_key("context-window-options"));
        assert!(!neon_exps.contains_key("checkpoint-variant"));
        assert!(!neon_exps.contains_key("CASCADE_USE_EXPERIMENT_CHECKPOINTER/context-window_1M"));
        let neon_ign = neon["surfaceConfig"]["ignoreExperimentNames"]
            .as_array()
            .expect("ignoreExperimentNames");
        assert!(neon_ign.contains(&json!("checkpoint-variant")));
        assert!(neon_ign.contains(&json!("context-window-options")));

        // Re-running on the already-patched BAIC doc is idempotent (no compounding inflation).
        let (_, _, modified_again) = merge_baic_config_catalog(&mut baic, &cfg, None, None);
        assert!(!modified_again);
    }

    #[test]
    fn baic_replaces_disabled_orchestrator_when_no_variant_exists_and_ignores_zero_cap() {
        let mut cfg = sample_cfg();
        cfg.global_max_context_window = Some(0);
        let mut baic = json!({
            "availableExperiences": [
                {
                    "name": "native-1m",
                    "model": { "modelId": "native-1m", "inputTokenLimit": 1_048_576, "outputTokenLimit": 65_536 },
                    "surfaceConfig": { "clientModelEnumName": "MODEL_PLACEHOLDER_M10" }
                },
                {
                    "name": "gemini-pro-orchestrator",
                    "model": { "modelId": "gemini-pro-orchestrator", "inputTokenLimit": 200_000 },
                    "surfaceConfig": { "clientModelEnumName": "MODEL_PLACEHOLDER_M667", "disabled": true }
                }
            ],
            "agySurfaceConfig": { "agentExperiences": { "experienceNames": [] } }
        });

        let (slots, _, modified) = merge_baic_config_catalog(&mut baic, &cfg, None, None);
        assert!(modified);
        assert!(!slots.values().any(|v| is_native_orchestrator_id(v) || is_native_worker_id(v)));
        let exps = baic["availableExperiences"].as_array().expect("exps");
        // Zero cap is treated as unlimited so native-1m stays untouched.
        assert_eq!(exps[0]["model"]["inputTokenLimit"], 1_048_576);
        assert!(exps[0]["surfaceConfig"].get("modelExperiments").is_none());
        // Disabled gemini-pro-orchestrator is replaced with exactly one active entry.
        let orch_entries: Vec<&Value> = exps
            .iter()
            .filter(|e| e["name"] == "gemini-pro-orchestrator")
            .collect();
        assert_eq!(orch_entries.len(), 1);
        assert!(orch_entries[0]["surfaceConfig"].get("disabled").is_none());
    }

    #[test]
    fn prevents_double_inflation_clamps_tiny_caps_and_honors_account_mode() {
        let mut cfg = sample_cfg();
        cfg.master_mode = MasterMode::Account;
        cfg.global_max_context_window = Some(512_000);
        cfg.global_context_cap_mode = ContextCapMode::SoftDefault;
        cfg.models = vec![CustomModelConfig {
            id: "cpa/gemini-pro-orchestrator".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-pro-orchestrator".to_owned(),
            display_name: "Orchestrator".to_owned(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![NativeRole::Orchestrator],
            fallback_models: vec![],
            context_window: 512_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: Vec::new(),
            supports_images: true,
            supports_thinking: true,
        }];

        let mut upstream = json!({
            "models": {
                "native-1m": { "model": "MODEL_PLACEHOLDER_M1", "maxTokens": 1_048_576, "maxOutputTokens": 65_536 }
            }
        });
        let slots = merge_catalog(&mut upstream, &cfg);
        assert!(!slots.contains_key("model_placeholder_m667"));
        assert_eq!(
            upstream["models"]["gemini-pro-orchestrator"]["maxTokens"],
            effective_model_max_tokens(512_000, 65_536)
        );
        // MasterMode::Account returns no opted-in role IDs and skips role injection while disabling AICode flags.
        let (orch, exec) = opted_in_role_ids(&cfg);
        assert!(orch.is_empty() && exec.is_empty());
        let mut flags_doc = json!({ "flags": [] });
        assert!(merge_orchestrator_roles(&mut flags_doc, &cfg));
        let flags = flags_doc["flags"].as_array().expect("flags");
        assert!(flags.iter().all(|f| f["name"] != "enable-orchestrator-model-selection"));
        assert_eq!(flags.len(), AICODE_ROUTING_FLAGS.len());

        // Tiny global cap clamps maxOutputTokens and checkpointer summary maxOutputTokens.
        // Note: compute_usable_context_limit floors usable context at min(cw, 4_096), so cw=4_096 yields 4_096.
        let mut tiny_obj = Map::new();
        apply_context_window_override(&mut tiny_obj, 200_000, 65_536, Some(4_096), ContextCapMode::HardCap);
        assert_eq!(tiny_obj["maxOutputTokens"], 4_096);
        assert_eq!(tiny_obj["maxTokens"], 8_192);
        let tiny_cp: Value = serde_json::from_str(
            tiny_obj["modelExperiments"]["experiments"][CHECKPOINTER_EXPERIMENT_KEY]["stringValue"]
                .as_str()
                .expect("tiny cp"),
        )
        .expect("tiny cp json");
        assert_eq!(tiny_cp["maxTokenLimit"], 4_096);
        assert_eq!(tiny_cp["maxOutputTokens"], 4_096);

        // Zero cap in Cloud Code leaves native models untouched.
        let mut zero_cfg = sample_cfg();
        zero_cfg.master_mode = MasterMode::Account;
        zero_cfg.global_max_context_window = Some(0);
        zero_cfg.models.clear();
        let mut cc_zero = json!({
            "models": {
                "native-1m": { "model": "MODEL_PLACEHOLDER_M1", "maxTokens": 1_048_576, "maxOutputTokens": 65_536 }
            }
        });
        merge_catalog(&mut cc_zero, &zero_cfg);
        assert_eq!(cc_zero["models"]["native-1m"]["maxTokens"], 1_048_576);
        assert!(cc_zero["models"]["native-1m"].get("modelExperiments").is_none());
    }

    #[test]
    fn context_tier_labels_decode_slot_disabled_filtering_and_role_fallback_hygiene() {
        let presets = build_context_window_presets_for(1_000_000, 1_048_576);
        let names: Vec<&str> = presets.iter().map(|(n, _, _, _)| n.as_str()).collect();
        assert_eq!(names, vec!["200K", "500K", "1M", "1Mi"]);
        assert_eq!(decode_slot_target("cpa/gpt-6-astra::XHIGH"), ("cpa/gpt-6-astra", Some("xhigh")));
        assert_eq!(preferred_native_slot("gemini-pro-coordinator"), Some("MODEL_PLACEHOLDER_M667"));

        let mut upstream = json!({
            "models": {
                "active-model": { "model": "MODEL_PLACEHOLDER_M1", "displayName": "Active" },
                "hidden-model": { "model": "MODEL_PLACEHOLDER_M2", "displayName": "Hidden", "disabled": true }
            },
            "agentModelSorts": [{
                "displayName": "Recommended",
                "groups": [{ "modelIds": ["active-model", "hidden-model"] }]
            }],
            "groupedModels": {
                "hidden-model": { "displayName": "Hidden" }
            }
        });
        let extracted = extract_native_catalog_models(&upstream);
        assert_eq!(extracted.len(), 1);
        assert_eq!(extracted[0].0, "active-model");
        merge_catalog(&mut upstream, &BridgeConfig::default());
        assert!(upstream["models"].get("hidden-model").is_none());
        assert!(upstream["groupedModels"].get("hidden-model").is_none());
        assert_eq!(
            upstream["agentModelSorts"][0]["groups"][0]["modelIds"],
            json!(["active-model"])
        );

        let cfg = sample_cfg();
        let mut bad_json_doc = json!({
            "flags": [{ "name": "orchestrator-model-roles", "stringValue": "{bad-json" }]
        });
        assert!(merge_orchestrator_roles(&mut bad_json_doc, &cfg));
        assert_eq!(bad_json_doc["flags"][0]["stringValue"], "{bad-json");

        let mut missing_roles_doc = json!({ "flags": [] });
        assert!(merge_orchestrator_roles(&mut missing_roles_doc, &cfg));
        let roles_raw = missing_roles_doc["flags"]
            .as_array()
            .expect("flags")
            .iter()
            .find(|f| f["name"] == "orchestrator-model-roles")
            .and_then(|f| f["stringValue"].as_str())
            .expect("roles");
        let roles: Value = serde_json::from_str(roles_raw).expect("roles json");
        assert!(
            roles["executors"]
                .as_array()
                .expect("executors")
                .contains(&json!("gemini-helium"))
        );
    }
}
