//! Cloud Code model catalog injection, thinking-level grouping, and Orchestrator/Executor role merging.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Map, Value, json};

use crate::config::{BridgeConfig, CustomModelConfig, NativeRole};

const PLACEHOLDER_START: u32 = 334;
const PLACEHOLDER_END: u32 = 365;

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

const EFFORT_LEVELS: &[(&str, EffortMeta)] = &[
    (
        "minimal",
        EffortMeta {
            suffix: "minimal",
            display_name: "Minimal",
            thinking_level: 1,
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
            thinking_level: 4,
            order: 4,
        },
    ),
    (
        "max",
        EffortMeta {
            suffix: "max",
            display_name: "Max",
            thinking_level: 5,
            order: 5,
        },
    ),
];

/// Compute a deterministic, URL-safe catalog slug for a custom model.
#[must_use]
pub fn catalog_slug(model: &CustomModelConfig) -> String {
    let raw = model.id.trim().trim_start_matches("models/");
    let mut slug = String::with_capacity(raw.len() + 7);
    slug.push_str("custom-");
    let mut prev_dash = true;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if !prev_dash {
            slug.push('-');
            prev_dash = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    slug
}

/// Split a slug like `custom-cpa-claude-opus-5-5-high` into `(group_slug, EffortMeta)`.
#[must_use]
pub fn parse_slug_effort(slug: &str) -> Option<(&str, EffortMeta)> {
    let (prefix, tail) = slug.rsplit_once('-')?;
    if prefix.is_empty() {
        return None;
    }
    let lower = tail.to_ascii_lowercase();
    EFFORT_LEVELS
        .iter()
        .find(|(k, _)| *k == lower)
        .map(|(_, meta)| (prefix, *meta))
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

/// Allocate deterministic placeholder slots (`MODEL_PLACEHOLDER_M334..M365`) for enabled models.
#[must_use]
pub fn allocate_placeholders(
    models: &[CustomModelConfig],
    used_upstream_slots: &HashSet<String>,
) -> HashMap<String, String> {
    let mut used = used_upstream_slots.clone();
    let mut assigned = HashMap::with_capacity(models.len());
    let mut next = PLACEHOLDER_START;

    for model in models {
        if !model.enabled {
            continue;
        }
        while next <= PLACEHOLDER_END {
            let candidate = format!("MODEL_PLACEHOLDER_M{next}");
            next += 1;
            if used.insert(candidate.clone()) {
                assigned.insert(model.id.clone(), candidate);
                break;
            }
        }
    }
    assigned
}

/// Return `true` for internal/background helper models that should not clutter the main chat picker.
#[must_use]
pub fn is_background_model(model_id: &str) -> bool {
    let id = model_id
        .trim()
        .trim_start_matches("models/")
        .to_ascii_lowercase();
    id.contains("flash-lite")
        || id.starts_with("tab_")
        || id.ends_with("-sonar")
        || id.contains("embedding")
        || id == "gemini-2.5-flash"
        || id == "gemini-2.5-flash-thinking"
        || id == "gemini-3-flash"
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
            if id.starts_with("custom-") {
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

/// Inject enabled picker models and optional `groupedModels` submenus into `/v1internal:fetchAvailableModels`.
pub fn merge_catalog(doc: &mut Value, cfg: &BridgeConfig) {
    let Some(root) = doc.as_object_mut() else {
        return;
    };

    let models_map = root
        .entry("models")
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(models_obj) = models_map.as_object_mut() else {
        return;
    };

    let mut used_slots = HashSet::new();
    let mut used_labels = HashSet::new();
    let mut native_model_keys: HashMap<String, String> = HashMap::new();
    for (key, entry) in models_obj.iter() {
        native_model_keys.insert(
            key.trim().trim_start_matches("models/").to_ascii_lowercase(),
            key.clone(),
        );
        if let Some(slot) = entry.get("model").and_then(Value::as_str) {
            used_slots.insert(slot.to_owned());
        }
        if let Some(name) = entry.get("displayName").and_then(Value::as_str) {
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
        if !m.show_in_picker && !has_native_role {
            continue;
        }
        let norm = m
            .upstream_model
            .trim()
            .trim_start_matches("models/")
            .to_ascii_lowercase();
        if cfg.hide_mapped_duplicates_in_picker
            && cfg.auto_map_native
            && let Some(native_key) = native_model_keys.get(&norm)
        {
            // Keep the native entry deduplicated, but promote it into agentModelSorts when opted into
            // Orchestrator/Executor so Antigravity's role dropdowns actually list it.
            if has_native_role {
                promoted_native_keys.push(native_key.clone());
            }
            continue;
        }
        if !has_native_role && cfg.hide_background_in_picker && is_background_model(&m.upstream_model) {
            continue;
        }
        picker_models.push(m);
    }

    for native_key in &promoted_native_keys {
        if let Some(obj) = models_obj.get_mut(native_key).and_then(Value::as_object_mut) {
            obj.insert("recommended".to_owned(), Value::Bool(true));
        }
    }

    if picker_models.is_empty() && promoted_native_keys.is_empty() {
        return;
    }

    let slots = allocate_placeholders(&cfg.models, &used_slots);
    let mut added_slugs = Vec::with_capacity(picker_models.len() + promoted_native_keys.len());
    added_slugs.extend(promoted_native_keys);
    let mut variant_meta: Vec<VariantEntry<'_>> = Vec::with_capacity(picker_models.len());

    for model in &picker_models {
        let Some(slot) = slots.get(&model.id) else {
            continue;
        };
        let slug = catalog_slug(model);
        let parsed = parse_slug_effort(&slug).map(|(prefix, meta)| {
            let group_key = model
                .effort_group
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map_or_else(|| prefix.to_owned(), |g| format!("custom-{}", sanitize_part(g)));
            (group_key, meta)
        });

        let mut display = model.display_name.trim().to_owned();
        if display.is_empty() {
            display.clone_from(&model.upstream_model);
        }
        if used_labels.contains(&display.to_ascii_lowercase()) {
            display = format!("{display} (Remote)");
        }
        used_labels.insert(display.to_ascii_lowercase());

        let mut mime_types = Map::new();
        mime_types.insert("text/plain".to_owned(), Value::Bool(true));
        if model.supports_images {
            for mime in ["image/png", "image/jpeg", "image/webp", "image/gif"] {
                mime_types.insert(mime.to_owned(), Value::Bool(true));
            }
        }

        let mut entry = json!({
            "model": slot,
            "displayName": display,
            "recommended": true,
            "maxTokens": model.context_window,
            "maxOutputTokens": model.max_output_tokens,
            "supportsImages": model.supports_images,
            "supportsThinking": model.supports_thinking,
            "supportsThoughtCirculation": model.supports_thinking,
            "supportsVideo": false,
            "supportedMimeTypes": mime_types,
            "apiProvider": "API_PROVIDER_GOOGLE_GEMINI",
            "modelProvider": "MODEL_PROVIDER_GOOGLE",
            "tokenizerType": "LLAMA_WITH_SPECIAL",
            "quotaInfo": { "remainingFraction": 1.0 }
        });
        if let Some((_, meta)) = &parsed
            && let Some(obj) = entry.as_object_mut()
        {
            obj.insert("thinkingLevel".to_owned(), json!(meta.thinking_level));
            obj.insert("supportsThinking".to_owned(), Value::Bool(true));
            obj.insert("supportsThoughtCirculation".to_owned(), Value::Bool(true));
        }

        models_obj.insert(slug.clone(), entry);
        added_slugs.push(slug);
        variant_meta.push(VariantEntry {
            model,
            group_and_effort: parsed,
        });
    }

    if added_slugs.is_empty() {
        return;
    }

    append_to_agent_model_sorts(root, &added_slugs);

    if cfg.group_thinking_levels {
        inject_grouped_models(root, &variant_meta);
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

    for model in &cfg.models {
        if !model.enabled || !enabled_remotes.contains(model.remote_id.as_str()) {
            continue;
        }
        if model.native_roles.is_empty() {
            continue;
        }
        let slug = catalog_slug(model);
        let native_id = model.upstream_model.trim().trim_start_matches("models/");
        if model.native_roles.contains(&NativeRole::Orchestrator) {
            push_ids(&mut orch, &mut seen_orch, &slug);
            if !native_id.is_empty() {
                push_ids(&mut orch, &mut seen_orch, native_id);
            }
        }
        if model.native_roles.contains(&NativeRole::Executor) {
            push_ids(&mut exec, &mut seen_exec, &slug);
            if !native_id.is_empty() {
                push_ids(&mut exec, &mut seen_exec, native_id);
            }
        }
    }

    (orch, exec)
}

/// Merge opted-in Orchestrator/Executor IDs into either Cloud Code `/v1internal:listExperiments`
/// (`flags`) or AICode `:fetchConfig` (`experimentConfig.experimentFlags`).
///
/// Returns `true` if `doc` was modified.
pub fn merge_orchestrator_roles(doc: &mut Value, cfg: &BridgeConfig) -> bool {
    let (orch, exec) = opted_in_role_ids(cfg);
    if orch.is_empty() && exec.is_empty() {
        return false;
    }
    let Some(root) = doc.as_object_mut() else {
        return false;
    };

    if let Some(flags) = root.get_mut("flags").and_then(Value::as_array_mut) {
        return patch_flags_array(flags, &orch, &exec);
    }

    for (cfg_key, flags_key) in [
        ("experimentConfig", "experimentFlags"),
        ("experiment_config", "experiment_flags"),
    ] {
        if let Some(flags) = root
            .get_mut(cfg_key)
            .and_then(Value::as_object_mut)
            .and_then(|c| c.get_mut(flags_key))
            .and_then(Value::as_array_mut)
        {
            return patch_flags_array(flags, &orch, &exec);
        }
    }

    false
}

fn patch_flags_array(flags: &mut [Value], orch: &[String], exec: &[String]) -> bool {
    for flag in flags.iter_mut() {
        let Some(obj) = flag.as_object_mut() else {
            continue;
        };
        if obj.get("name").and_then(Value::as_str) != Some("orchestrator-model-roles") {
            continue;
        }
        let value_key = if obj.get("stringValue").and_then(Value::as_str).is_some() {
            "stringValue"
        } else if obj.get("string_value").and_then(Value::as_str).is_some() {
            "string_value"
        } else {
            return false;
        };
        let Some(raw) = obj.get(value_key).and_then(Value::as_str) else {
            return false;
        };
        let Ok(mut decoded) = serde_json::from_str::<Value>(raw) else {
            return false;
        };
        let Some(role_map) = decoded.as_object_mut() else {
            return false;
        };
        let changed_orch = append_unique_strings(role_map.get_mut("orchestrators"), orch);
        let changed_exec = append_unique_strings(role_map.get_mut("executors"), exec);
        if !changed_orch && !changed_exec {
            return false;
        }
        if let Ok(serialized) = serde_json::to_string(&decoded) {
            obj.insert(value_key.to_owned(), Value::String(serialized));
            return true;
        }
    }
    false
}

fn append_unique_strings(target: Option<&mut Value>, additions: &[String]) -> bool {
    let Some(arr) = target.and_then(Value::as_array_mut) else {
        return false;
    };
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
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
                    id: "cpa/claude-opus-5-5-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-high".to_owned(),
                    display_name: "Claude Opus 5.5 (High)".to_owned(),
                    enabled: true,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![NativeRole::Orchestrator, NativeRole::Executor],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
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
    fn hides_background_and_auto_mapped_duplicates_from_picker() {
        let mut cfg = sample_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash-lite".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash-lite".to_owned(),
            display_name: "Gemini 3.5 Flash Lite".to_owned(),
            enabled: true,
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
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
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![NativeRole::Executor],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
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
}
