//! Routing decision engine: Master switch, Account vs Remote intercept rules, and fallback chains.

use std::collections::HashSet;

use crate::catalog::{catalog_slug, is_native_orchestrator_id, is_native_worker_id};
use crate::config::{BridgeConfig, CustomModelConfig, MasterMode, NativeRole, RemoteConfig, RouteTarget, RuleKind};

/// Resolved upstream candidate in a fallback chain.
#[derive(Debug, Clone)]
pub struct RemoteCandidate {
    pub model: CustomModelConfig,
    pub remote: RemoteConfig,
}

/// Routing verdict for a generation request.
#[derive(Debug, Clone)]
pub enum RouteDecision {
    /// Forward directly to the logged-in Antigravity Google account quota.
    Account { matched_rule: Option<String> },
    /// Route through one or more configured remote Gemini endpoints (primary + fallbacks).
    Remote {
        chain: Vec<RemoteCandidate>,
        matched_rule: Option<String>,
    },
}

/// Resolve whether a generation request should use the logged-in Account or a Remote chain.
#[must_use]
pub fn resolve_route(cfg: &BridgeConfig, requested_model: &str, is_web_search: bool) -> RouteDecision {
    let normalized = strip_models_prefix(requested_model);

    // 1. Direct match against a configured custom model (exact ID/slug first, then virtual
    //    thinking-level slugs only when no exact model exists). If a matched custom model is
    //    disabled or its remote is offline, return Account immediately so synthetic requests
    //    fail closed with 503 instead of hijacking another model or leaking into wildcard rules.
    match resolve_direct_custom_model(cfg, normalized) {
        DirectCustomModelMatch::Enabled(model) => {
            let chain = build_fallback_chain(cfg, model);
            if !chain.is_empty() {
                return RouteDecision::Remote {
                    chain,
                    matched_rule: None,
                };
            }
            return RouteDecision::Account { matched_rule: None };
        }
        DirectCustomModelMatch::Disabled => {
            return RouteDecision::Account { matched_rule: None };
        }
        DirectCustomModelMatch::None => {}
    }

    // 2. Master Account switch bypasses all native intercept rules instantly.
    if cfg.master_mode == MasterMode::Account {
        return RouteDecision::Account {
            matched_rule: Some("master:account".to_owned()),
        };
    }

    // 3. Web Search rules take priority when the request performs web search grounding.
    if is_web_search
        && let Some(rule) = cfg
            .rules
            .iter()
            .find(|r| r.enabled && r.kind == RuleKind::WebSearch)
    {
        return apply_rule(cfg, rule, normalized);
    }

    // 4. Bucket enabled native model pattern rules: exact (3), wildcard Account (2), wildcard Remote (2), catch-all * (1).
    // Among wildcard matches (specificity 2), prefer the pattern with more literal (non-`*`) characters.
    let mut exact_rule: Option<&crate::config::InterceptRule> = None;
    let mut wildcard_account: Option<(&crate::config::InterceptRule, usize)> = None;
    let mut wildcard_remote: Option<(&crate::config::InterceptRule, usize)> = None;
    let mut catch_all: Option<&crate::config::InterceptRule> = None;
    for rule in &cfg.rules {
        if !rule.enabled || rule.kind != RuleKind::ModelPattern {
            continue;
        }
        let (spec, lit_len) = rule_match_rank(normalized, &rule.pattern);
        match spec {
            3 if exact_rule.is_none() => exact_rule = Some(rule),
            2 => match rule.target {
                RouteTarget::Account => {
                    if wildcard_account.is_none_or(|(_, best)| lit_len > best) {
                        wildcard_account = Some((rule, lit_len));
                    }
                }
                RouteTarget::Remote => {
                    if wildcard_remote.is_none_or(|(_, best)| lit_len > best) {
                        wildcard_remote = Some((rule, lit_len));
                    }
                }
            },
            1 if catch_all.is_none() => catch_all = Some(rule),
            _ => {}
        }
    }

    if let Some(rule) = exact_rule {
        return apply_rule(cfg, rule, normalized);
    }

    // 5. Explicit group Account rules (e.g. `*flash*, tab_* -> Account`) win over 1:1 auto-map.
    if let Some((rule, _)) = wildcard_account {
        return apply_rule(cfg, rule, normalized);
    }

    // 6. Auto-Map Native -> Remote: 1:1 exact match against enabled remote models' upstream_model
    //    (runs before wildcard Remote fallback so models like tab_* / *flash* map 1:1 whenever remote has them).
    if (cfg.auto_map_native || is_native_orchestrator_id(normalized) || is_native_worker_id(normalized))
        && !normalized.is_empty()
        && !normalized.to_ascii_lowercase().starts_with("custom-")
        && let Some(model) = match_auto_map_remote(cfg, normalized)
    {
        let chain = build_fallback_chain(cfg, model);
        if !chain.is_empty() {
            return RouteDecision::Remote {
                chain,
                matched_rule: Some("auto-map".to_owned()),
            };
        }
    }

    // 7. Role fallback for native Orchestrator/Worker aliases that lack an exact 1:1 remote model.
    if cfg.auto_map_native
        && let Some((model, rule_label)) = match_role_fallback(cfg, normalized)
    {
        let chain = build_fallback_chain(cfg, model);
        if !chain.is_empty() {
            return RouteDecision::Remote {
                chain,
                matched_rule: Some(rule_label.to_owned()),
            };
        }
    }

    // 8. Wildcard Remote rules act as fallback when 1:1 auto-map / role fallback found no match.
    if let Some((rule, _)) = wildcard_remote {
        return apply_rule(cfg, rule, normalized);
    }

    // 9. Catch-all `*` rule applies to remaining native models.
    if let Some(rule) = catch_all {
        return apply_rule(cfg, rule, normalized);
    }

    RouteDecision::Account { matched_rule: None }
}

/// Return `true` if any enabled remote provides an exact 1:1 `upstream_model` matching `native_id`.
#[must_use]
pub fn has_exact_remote_model(cfg: &BridgeConfig, native_id: &str) -> bool {
    match_auto_map_remote(cfg, strip_models_prefix(native_id)).is_some()
}

/// Return `true` if any enabled exact `ModelPattern` rule targets `native_id`.
#[must_use]
pub fn has_enabled_exact_rule(cfg: &BridgeConfig, native_id: &str) -> bool {
    cfg.rules.iter().any(|r| {
        r.enabled && r.kind == RuleKind::ModelPattern && rule_specificity(native_id, &r.pattern) == 3
    })
}

/// Classify how `decision` matched `native_id`: `"exact"`, `"manual"`, `"fallback"`, or `"account"`.
#[must_use]
pub fn classify_native_match(cfg: &BridgeConfig, native_id: &str, decision: &RouteDecision) -> &'static str {
    let RouteDecision::Remote { matched_rule, .. } = decision else {
        return "account";
    };
    if let Some(exact_rule) = cfg.rules.iter().find(|r| {
        r.enabled
            && r.kind == RuleKind::ModelPattern
            && r.target == RouteTarget::Remote
            && rule_specificity(native_id, &r.pattern) == 3
    }) {
        if let Some(tid) = exact_rule
            .target_model_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            && cfg.models.iter().any(|m| {
                m.enabled
                    && m.id == tid
                    && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
            })
        {
            return "manual";
        }
        return if has_exact_remote_model(cfg, native_id) {
            "exact"
        } else {
            "fallback"
        };
    }
    if matched_rule.is_none() || matched_rule.as_deref() == Some("auto-map") {
        "exact"
    } else {
        "fallback"
    }
}

fn match_auto_map_remote<'a>(cfg: &'a BridgeConfig, normalized_native: &str) -> Option<&'a CustomModelConfig> {
    cfg.models.iter().find(|m| {
        m.enabled
            && strip_models_prefix(&m.upstream_model).eq_ignore_ascii_case(normalized_native)
            && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
    })
}

fn match_role_fallback<'a>(
    cfg: &'a BridgeConfig,
    normalized_native: &str,
) -> Option<(&'a CustomModelConfig, &'static str)> {
    let (wanted_role, label) = if is_native_orchestrator_id(normalized_native) {
        (NativeRole::Orchestrator, "role-fallback:orchestrator")
    } else if is_native_worker_id(normalized_native) {
        (NativeRole::Executor, "role-fallback:worker")
    } else {
        return None;
    };
    cfg.models
        .iter()
        .find(|m| {
            m.enabled
                && m.native_roles.contains(&wanted_role)
                && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
        })
        .map(|m| (m, label))
}

fn apply_rule(
    cfg: &BridgeConfig,
    rule: &crate::config::InterceptRule,
    normalized_native: &str,
) -> RouteDecision {
    match rule.target {
        RouteTarget::Account => RouteDecision::Account {
            matched_rule: Some(rule.label.clone()),
        },
        RouteTarget::Remote => {
            let pick_fallback = || {
                match_auto_map_remote(cfg, normalized_native)
                    .or_else(|| match_role_fallback(cfg, normalized_native).map(|(m, _)| m))
                    .or_else(|| pick_auto_remote_fallback(cfg, normalized_native))
            };
            let explicit_id = rule
                .target_model_id
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let (model, used_fallback) = if let Some(target_id) = explicit_id {
                if let Some(model) = cfg.models.iter().find(|m| {
                    m.enabled
                        && m.id == target_id
                        && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
                }) {
                    (model, false)
                } else if let Some(chosen) = pick_fallback() {
                    (chosen, true)
                } else {
                    return RouteDecision::Account {
                        matched_rule: Some(format!("{} (no remote model)", rule.label)),
                    };
                }
            } else if let Some(chosen) = pick_fallback() {
                (chosen, false)
            } else {
                return RouteDecision::Account {
                    matched_rule: Some(format!("{} (no remote model)", rule.label)),
                };
            };
            let chain = build_fallback_chain(cfg, model);
            if chain.is_empty() {
                return RouteDecision::Account {
                    matched_rule: Some(format!("{} (remote disabled)", rule.label)),
                };
            }
            let matched_label = if used_fallback {
                format!("{} (fallback)", rule.label)
            } else {
                rule.label.clone()
            };
            RouteDecision::Remote {
                chain,
                matched_rule: Some(matched_label),
            }
        }
    }
}

fn is_image_model(upstream_lower: &str) -> bool {
    ["image", "imagen", "nano-banana"]
        .iter()
        .any(|kw| upstream_lower.contains(kw))
}

/// Return `true` when `upstream_lower` identifies an image, TTS, audio, video, or embedding model.
#[must_use]
pub fn is_non_text_model(upstream_lower: &str) -> bool {
    is_image_model(upstream_lower)
        || ["tts", "audio", "embedding", "veo", "video"]
            .iter()
            .any(|kw| upstream_lower.contains(kw))
}

fn contains_word_token(haystack: &str, token: &str) -> bool {
    let h = haystack.as_bytes();
    let t = token.as_bytes();
    if t.is_empty() || h.len() < t.len() {
        return false;
    }
    let mut start = 0;
    while let Some(rel) = haystack[start..].find(token) {
        let idx = start + rel;
        let end = idx + t.len();
        let left_ok = idx == 0 || !h[idx - 1].is_ascii_alphanumeric();
        let right_ok = end == h.len() || !h[end].is_ascii_alphanumeric();
        if left_ok && right_ok {
            return true;
        }
        start = idx + 1;
    }
    false
}

fn find_image_candidate<'a>(
    candidates: &[(&'a CustomModelConfig, String)],
    pred: impl Fn(&str) -> bool,
) -> Option<&'a CustomModelConfig> {
    candidates
        .iter()
        .find(|(_, u)| is_image_model(u) && pred(u))
        .map(|(m, _)| *m)
}

fn find_text_candidate<'a>(
    candidates: &[(&'a CustomModelConfig, String)],
    pred: impl Fn(&str) -> bool,
) -> Option<&'a CustomModelConfig> {
    candidates
        .iter()
        .find(|(_, u)| !is_non_text_model(u) && !u.starts_with("tab_") && pred(u))
        .map(|(m, _)| *m)
}

fn pick_family_candidate<'a>(
    candidates: &[(&'a CustomModelConfig, String)],
    native_lower: &str,
) -> Option<&'a CustomModelConfig> {
    if native_lower.contains("flash") {
        return None;
    }
    const CLAUDE_FAMILIES: &[(&str, &[&str])] = &[
        ("opus", &["opus", "claude"]),
        ("sonnet", &["sonnet", "claude"]),
        ("haiku", &["haiku", "claude"]),
        ("claude", &["claude"]),
    ];
    for (needle, hints) in CLAUDE_FAMILIES {
        if native_lower.contains(needle) {
            for hint in *hints {
                if let Some(found) = find_text_candidate(candidates, |u| u.contains(hint)) {
                    return Some(found);
                }
            }
            return None;
        }
    }

    const GEMINI_FAMILIES: &[(&str, &[&str])] = &[
        ("orchestrator", &["orchestrator", "neon", "argon", "carbon"]),
        ("carbon", &["carbon"]),
        ("neon", &["neon"]),
        ("argon", &["argon"]),
        ("hydrogen", &["hydrogen"]),
        ("pro", &[]),
    ];
    for (needle, hints) in GEMINI_FAMILIES {
        let matched = if *needle == "pro" {
            contains_word_token(native_lower, needle)
        } else {
            native_lower.contains(needle)
        };
        if matched {
            for hint in *hints {
                if let Some(found) = find_text_candidate(candidates, |u| u.contains(hint) && !u.contains("flash")) {
                    return Some(found);
                }
            }
            if *needle != "hydrogen" {
                return find_text_candidate(candidates, |u| contains_word_token(u, "pro") && !u.contains("flash"));
            }
            return None;
        }
    }
    None
}

fn pick_auto_remote_fallback<'a>(
    cfg: &'a BridgeConfig,
    normalized_native: &str,
) -> Option<&'a CustomModelConfig> {
    let candidates: Vec<(&CustomModelConfig, String)> = cfg
        .models
        .iter()
        .filter(|m| m.enabled && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id))
        .map(|m| (m, strip_models_prefix(&m.upstream_model).to_ascii_lowercase()))
        .collect();
    if candidates.is_empty() {
        return None;
    }

    let native_lower = normalized_native.to_ascii_lowercase();
    if is_image_model(&native_lower) {
        return if native_lower.contains("banana") {
            find_image_candidate(&candidates, |u| u.contains("banana"))
        } else if native_lower.contains("flash") {
            find_image_candidate(&candidates, |u| u.contains("flash"))
        } else {
            None
        }
        .or_else(|| find_image_candidate(&candidates, |_| true));
    }
    if is_non_text_model(&native_lower) {
        return None;
    }

    let wants_lite = native_lower.contains("lite") || native_lower.starts_with("tab_");

    if wants_lite {
        find_text_candidate(&candidates, |u| u.contains("flash-lite") || u.contains("flash_lite"))
            .or_else(|| find_text_candidate(&candidates, |u| u.contains("flash")))
    } else {
        pick_family_candidate(&candidates, &native_lower)
            .or_else(|| find_text_candidate(&candidates, |u| u.contains("flash") && !u.contains("lite")))
            .or_else(|| find_text_candidate(&candidates, |u| u.contains("flash")))
    }
    .or_else(|| find_text_candidate(&candidates, |_| true))
}

enum DirectCustomModelMatch<'a> {
    Enabled(&'a CustomModelConfig),
    Disabled,
    None,
}

fn is_custom_slug(normalized: &str) -> bool {
    normalized
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("custom-"))
}

fn matches_exact_custom_model_identifier(
    m: &CustomModelConfig,
    normalized: &str,
    may_be_slug: bool,
) -> bool {
    let id_clean = strip_models_prefix(&m.id);
    if !may_be_slug {
        // Only match namespaced internal IDs (e.g. `cpa/foo` decoded from a placeholder slot)
        // so a manually disabled bare custom ID cannot shadow native Google models.
        return id_clean.contains('/') && id_clean.eq_ignore_ascii_case(normalized);
    }
    if id_clean.eq_ignore_ascii_case(normalized) {
        return true;
    }
    let slug = catalog_slug(m);
    if slug.eq_ignore_ascii_case(normalized) {
        return true;
    }
    // Explicit effort variants with a custom `effort_group` are published in the catalog as
    // `{group_key}-{suffix}` (see `catalog.rs`), so match that published slug as an exact match.
    if m.effort_group
        .as_deref()
        .is_some_and(|g| !g.trim().is_empty())
        && let Some((prefix, meta)) = crate::catalog::parse_slug_effort(&slug)
    {
        let group_key = crate::catalog::resolved_effort_group_slug(m, prefix);
        let published = format!("{group_key}-{}", meta.suffix);
        if published.eq_ignore_ascii_case(normalized) {
            return true;
        }
    }
    false
}

fn match_virtual_thinking_level_slug(m: &CustomModelConfig, normalized: &str) -> Option<&'static str> {
    if !m.supports_thinking || m.thinking_levels.len() < 2 {
        return None;
    }
    let slug = catalog_slug(m);
    if crate::catalog::parse_slug_effort(&slug).is_some() {
        return None;
    }
    let (req_prefix, meta) = crate::catalog::parse_slug_effort(normalized)?;
    if !m
        .thinking_levels
        .iter()
        .any(|lvl| lvl.eq_ignore_ascii_case(meta.suffix))
    {
        return None;
    }
    let group_key = crate::catalog::resolved_effort_group_slug(m, &slug);
    group_key
        .eq_ignore_ascii_case(req_prefix)
        .then_some(meta.suffix)
}

fn resolve_direct_custom_model<'a>(
    cfg: &'a BridgeConfig,
    normalized: &str,
) -> DirectCustomModelMatch<'a> {
    let may_be_slug = is_custom_slug(normalized);

    // Pass 1: exact ID or catalog slug across ALL configured models so a base model with
    // `thinking_levels` (e.g. `cpa/gemini-4-neon`) NEVER shadows an explicit effort variant
    // (e.g. `cpa/gemini-4-neon-xhigh`) listed later in `cfg.models`.
    if let Some(model) = cfg
        .models
        .iter()
        .find(|m| m.enabled && matches_exact_custom_model_identifier(m, normalized, may_be_slug))
    {
        return DirectCustomModelMatch::Enabled(model);
    }
    if cfg
        .models
        .iter()
        .any(|m| matches_exact_custom_model_identifier(m, normalized, may_be_slug))
    {
        return DirectCustomModelMatch::Disabled;
    }

    // Pass 2: virtual thinking-level slugs (`custom-<group>-<level>`) synthesized from metadata.
    if may_be_slug {
        if let Some(model) = cfg
            .models
            .iter()
            .find(|m| m.enabled && match_virtual_thinking_level_slug(m, normalized).is_some())
        {
            return DirectCustomModelMatch::Enabled(model);
        }
        if cfg
            .models
            .iter()
            .any(|m| match_virtual_thinking_level_slug(m, normalized).is_some())
        {
            return DirectCustomModelMatch::Disabled;
        }
    }

    DirectCustomModelMatch::None
}

/// If `requested_model` resolves via a synthesized virtual thinking-level slug (rather than an
/// explicit configured model), return the canonical thinking-level suffix (e.g. `"high"`).
#[must_use]
pub fn resolve_virtual_thinking_level(
    cfg: &BridgeConfig,
    requested_model: &str,
) -> Option<&'static str> {
    let normalized = strip_models_prefix(requested_model);
    if !is_custom_slug(normalized) {
        return None;
    }
    if cfg
        .models
        .iter()
        .any(|m| matches_exact_custom_model_identifier(m, normalized, true))
    {
        return None;
    }
    cfg.models
        .iter()
        .filter(|m| m.enabled)
        .find_map(|m| match_virtual_thinking_level_slug(m, normalized))
}

/// Build an ordered deduplicated chain `[primary, ...fallbacks]` of enabled model + remote pairs.
#[must_use]
pub fn build_fallback_chain<'a>(
    cfg: &'a BridgeConfig,
    primary: &'a CustomModelConfig,
) -> Vec<RemoteCandidate> {
    let mut visited: HashSet<&str> = HashSet::with_capacity(1 + primary.fallback_models.len());
    let mut chain = Vec::with_capacity(1 + primary.fallback_models.len());

    let mut push_model = |model: &'a CustomModelConfig| {
        if !model.enabled || !visited.insert(model.id.as_str()) {
            return;
        }
        if let Some(remote) = cfg
            .remotes
            .iter()
            .find(|r| r.enabled && r.id == model.remote_id)
        {
            chain.push(RemoteCandidate {
                model: model.clone(),
                remote: remote.clone(),
            });
        }
    };

    push_model(primary);
    for fb_id in &primary.fallback_models {
        if let Some(fb_model) = cfg.models.iter().find(|m| m.id == *fb_id) {
            push_model(fb_model);
        }
    }
    chain
}

/// Compute highest `(specificity, literal_len)` match across a comma-separated pattern list.
fn rule_match_rank(selector: &str, patterns_csv: &str) -> (u8, usize) {
    let target = strip_models_prefix(selector).to_ascii_lowercase();
    if target.is_empty() || target.starts_with("custom-") {
        return (0, 0);
    }
    let mut best = (0u8, 0usize);
    for raw in patterns_csv.split(',') {
        let pattern = strip_models_prefix(raw).to_ascii_lowercase();
        if pattern.is_empty() {
            continue;
        }
        let lit_len = pattern.bytes().filter(|&b| b != b'*').count();
        let rank = if !pattern.contains('*') {
            if target == pattern { (3, lit_len) } else { (0, 0) }
        } else if lit_len == 0 {
            (1, 0)
        } else if glob_match(&pattern, &target) {
            (2, lit_len)
        } else {
            (0, 0)
        };
        if rank > best {
            best = rank;
        }
    }
    best
}

/// Compute highest specificity match across a comma-separated pattern list.
#[must_use]
pub fn rule_specificity(selector: &str, patterns_csv: &str) -> u8 {
    rule_match_rank(selector, patterns_csv).0
}

/// Simple iterative `*` wildcard matcher (case-insensitive inputs expected).
#[must_use]
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let p = pattern.as_bytes();
    let t = text.as_bytes();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && p[pi] == t[ti] {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == b'*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(star) = star_idx {
            pi = star + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == b'*' {
        pi += 1;
    }
    pi == p.len()
}

pub(crate) fn strip_models_prefix(s: &str) -> &str {
    let trimmed = s.trim();
    trimmed
        .strip_prefix("models/")
        .or_else(|| trimmed.strip_prefix("MODELS/"))
        .unwrap_or(trimmed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{AuthStyle, InterceptRule};
    use std::collections::BTreeMap;

    fn test_cfg() -> BridgeConfig {
        BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: "http://127.0.0.1:8317/v1beta".to_owned(),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "k".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![
                CustomModelConfig {
                    id: "cpa/hydrogen-low".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-hydrogen-low".to_owned(),
                    display_name: "Hydrogen Low".to_owned(),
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
                    id: "cpa/opus-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-high".to_owned(),
                    display_name: "Opus High".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec!["cpa/hydrogen-low".to_owned()],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
            ],
            rules: vec![
                InterceptRule {
                    id: "flash".to_owned(),
                    label: "Flash".to_owned(),
                    enabled: true,
                    kind: RuleKind::ModelPattern,
                    pattern: "*flash*, tab_*".to_owned(),
                    target: RouteTarget::Remote,
                    target_model_id: Some("cpa/hydrogen-low".to_owned()),
                },
                InterceptRule {
                    id: "search".to_owned(),
                    label: "Web Search".to_owned(),
                    enabled: true,
                    kind: RuleKind::WebSearch,
                    pattern: String::new(),
                    target: RouteTarget::Account,
                    target_model_id: None,
                },
                InterceptRule {
                    id: "all".to_owned(),
                    label: "Catch All".to_owned(),
                    enabled: true,
                    kind: RuleKind::ModelPattern,
                    pattern: "*".to_owned(),
                    target: RouteTarget::Remote,
                    target_model_id: Some("cpa/opus-high".to_owned()),
                },
            ],
            ..BridgeConfig::default()
        }
    }

    #[test]
    fn routes_flash_to_remote_and_web_search_to_account() {
        let cfg = test_cfg();
        match resolve_route(&cfg, "gemini-3.5-flash-lite", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/hydrogen-low");
                assert_eq!(matched_rule.as_deref(), Some("Flash"));
            }
            RouteDecision::Account { .. } => panic!("expected remote"),
        }

        match resolve_route(&cfg, "gemini-3.5-flash-lite", true) {
            RouteDecision::Account { matched_rule } => {
                assert_eq!(matched_rule.as_deref(), Some("Web Search"));
            }
            RouteDecision::Remote { .. } => panic!("expected web search on account"),
        }
    }

    #[test]
    fn master_account_mode_bypasses_intercept_rules_but_keeps_direct_custom_models() {
        let mut cfg = test_cfg();
        cfg.master_mode = MasterMode::Account;

        assert!(matches!(
            resolve_route(&cfg, "gemini-3.5-flash-lite", false),
            RouteDecision::Account { .. }
        ));

        match resolve_route(&cfg, "custom-cpa-opus-high", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain.len(), 2);
                assert_eq!(chain[0].model.id, "cpa/opus-high");
                assert_eq!(chain[1].model.id, "cpa/hydrogen-low");
            }
            RouteDecision::Account { .. } => panic!("direct custom model should still route"),
        }
    }

    #[test]
    fn auto_maps_exact_native_model_before_catch_all_and_respects_account_override() {
        let mut cfg = test_cfg();
        match resolve_route(&cfg, "claude-opus-5-5-high", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/opus-high");
                assert_eq!(matched_rule.as_deref(), Some("auto-map"));
            }
            RouteDecision::Account { .. } => panic!("expected auto-map remote"),
        }

        cfg.rules.push(InterceptRule {
            id: "keep-opus-account".to_owned(),
            label: "Keep Opus on Account".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "claude-opus-5-5-high".to_owned(),
            target: RouteTarget::Account,
            target_model_id: None,
        });
        match resolve_route(&cfg, "claude-opus-5-5-high", false) {
            RouteDecision::Account { matched_rule } => {
                assert_eq!(matched_rule.as_deref(), Some("Keep Opus on Account"));
            }
            RouteDecision::Remote { .. } => panic!("explicit account rule should win over auto-map"),
        }
    }

    #[test]
    fn routes_orchestrator_and_worker_via_rule_or_direct_fallback() {
        let mut cfg = test_cfg();
        cfg.auto_map_native = false;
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
            label: "Orch".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-pro-orchestrator".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/opus-high".to_owned()),
        });

        // Exact rule wins for gemini-pro-orchestrator.
        match resolve_route(&cfg, "gemini-pro-orchestrator", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/opus-high");
                assert_eq!(matched_rule.as_deref(), Some("Orch"));
            }
            RouteDecision::Account { .. } => panic!("expected orch rule match"),
        }

        // Orchestrator variant still maps to its remote model even when auto_map_native=false.
        match resolve_route(&cfg, "gemini-pro-orchestrator-neon", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-pro-orchestrator-neon");
                assert_eq!(matched_rule.as_deref(), Some("auto-map"));
            }
            RouteDecision::Account { .. } => panic!("expected orchestrator fallback auto-map"),
        }
    }

    #[test]
    fn auto_maps_flash_and_tab_1_to_1_before_remote_wildcard_fallback() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/tab_flash_lite_preview".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "tab_flash_lite_preview".to_owned(),
            display_name: "Tab Flash Lite".to_owned(),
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
        // Add `tab_*` alongside `*flash*` in the wildcard Remote fallback rule.
        cfg.rules[0].pattern = "*flash*, tab_*".to_owned();

        // Known 1:1 model maps directly via auto-map instead of wildcard fallback.
        match resolve_route(&cfg, "tab_flash_lite_preview", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/tab_flash_lite_preview");
                assert_eq!(matched_rule.as_deref(), Some("auto-map"));
            }
            RouteDecision::Account { .. } => panic!("expected 1:1 auto-map for tab_flash_lite_preview"),
        }

        // Brand new / unmatched tab model still falls back to wildcard Remote rule.
        match resolve_route(&cfg, "tab_new_flash_v2", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/hydrogen-low");
                assert_eq!(matched_rule.as_deref(), Some("Flash"));
            }
            RouteDecision::Account { .. } => panic!("expected wildcard remote fallback"),
        }
    }

    #[test]
    fn wildcard_account_rule_wins_over_auto_map_1_to_1() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/tab_flash_lite_preview".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "tab_flash_lite_preview".to_owned(),
            display_name: "Tab Flash Lite".to_owned(),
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
        cfg.rules[0].pattern = "*flash*, tab_*".to_owned();
        cfg.rules[0].target = RouteTarget::Account;
        cfg.rules[0].target_model_id = None;

        match resolve_route(&cfg, "tab_flash_lite_preview", false) {
            RouteDecision::Account { matched_rule } => {
                assert_eq!(matched_rule.as_deref(), Some("Flash"));
            }
            RouteDecision::Remote { .. } => panic!("wildcard Account rule should beat auto-map"),
        }
    }

    #[test]
    fn role_fallback_maps_orchestrator_and_worker_aliases() {
        let mut cfg = test_cfg();
        cfg.models[0].native_roles = vec![NativeRole::Executor];
        cfg.models[1].native_roles = vec![NativeRole::Orchestrator];

        match resolve_route(&cfg, "gemini-pro-orchestrator", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/opus-high");
                assert_eq!(matched_rule.as_deref(), Some("role-fallback:orchestrator"));
            }
            RouteDecision::Account { .. } => panic!("expected orchestrator role fallback"),
        }

        match resolve_route(&cfg, "gemini-flash-worker-agy", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/hydrogen-low");
                assert_eq!(matched_rule.as_deref(), Some("role-fallback:worker"));
            }
            RouteDecision::Account { .. } => panic!("expected worker role fallback"),
        }
    }

    #[test]
    fn disabled_web_search_rule_auto_maps_to_native_model() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash-lite".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash-lite".to_owned(),
            display_name: "Gemini 3.5 Flash Lite".to_owned(),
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
        cfg.rules[1].enabled = false;

        match resolve_route(&cfg, "gemini-3.5-flash-lite", true) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-3.5-flash-lite");
                assert_eq!(matched_rule.as_deref(), Some("auto-map"));
            }
            RouteDecision::Account { .. } => panic!("expected 1:1 auto-map when web search rule is disabled"),
        }
    }

    #[test]
    fn auto_mount_web_search_remote_maps_1_to_1_and_skips_image_models_on_fallback() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.1-flash-image".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.1-flash-image".to_owned(),
            display_name: "Gemini 3.1 Flash Image".to_owned(),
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
            supports_thinking: false,
        });
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-2.5-flash".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-2.5-flash".to_owned(),
            display_name: "Gemini 2.5 Flash".to_owned(),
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
        cfg.rules[1].enabled = true;
        cfg.rules[1].target = RouteTarget::Remote;
        cfg.rules[1].target_model_id = None;

        // Exact 1:1 model present on remote.
        match resolve_route(&cfg, "gemini-2.5-flash", true) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-2.5-flash");
                assert_eq!(matched_rule.as_deref(), Some("Web Search"));
            }
            RouteDecision::Account { .. } => panic!("expected 1:1 auto-mount for web search"),
        }

        // Unknown search model skips flash-image and chooses text flash model.
        match resolve_route(&cfg, "gemini-4-search-new", true) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-2.5-flash");
                assert_eq!(matched_rule.as_deref(), Some("Web Search"));
            }
            RouteDecision::Account { .. } => panic!("expected text flash fallback for web search"),
        }
    }

    #[test]
    fn auto_mount_background_remote_falls_back_to_flash_lite_for_unknown_tab_model() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.1-flash-image".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.1-flash-image".to_owned(),
            display_name: "Gemini 3.1 Flash Image".to_owned(),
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
            supports_thinking: false,
        });
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.5-flash-lite".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.5-flash-lite".to_owned(),
            display_name: "Gemini 3.5 Flash Lite".to_owned(),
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
        cfg.rules[0].enabled = true;
        cfg.rules[0].pattern = "*flash*, tab_*".to_owned();
        cfg.rules[0].target = RouteTarget::Remote;
        cfg.rules[0].target_model_id = None;

        match resolve_route(&cfg, "tab_jump_v2_preview", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-3.5-flash-lite");
                assert_eq!(matched_rule.as_deref(), Some("Flash"));
            }
            RouteDecision::Account { .. } => panic!("expected flash-lite auto fallback for unknown tab_*"),
        }
    }

    #[test]
    fn family_aware_fallback_keeps_claude_and_pro_out_of_flash() {
        let mut cfg = test_cfg();
        cfg.models.insert(
            0,
            CustomModelConfig {
                id: "cpa/gemini-2.5-flash".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-2.5-flash".to_owned(),
                display_name: "Gemini 2.5 Flash".to_owned(),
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
            },
        );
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
        cfg.rules[0].enabled = false;
        cfg.rules[2].enabled = true;
        cfg.rules[2].target = RouteTarget::Remote;
        cfg.rules[2].target_model_id = None;

        match resolve_route(&cfg, "claude-opus-6-high", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/opus-high");
                assert_eq!(matched_rule.as_deref(), Some("Catch All"));
            }
            RouteDecision::Account { .. } => panic!("expected family-aware opus fallback"),
        }

        match resolve_route(&cfg, "gemini-pro-orchestrator", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-pro-orchestrator-neon");
                assert_eq!(matched_rule.as_deref(), Some("Catch All"));
            }
            RouteDecision::Account { .. } => panic!("expected family-aware orchestrator fallback"),
        }
    }

    #[test]
    fn classifies_exact_manual_fallback_and_account_matches() {
        let mut cfg = test_cfg();
        cfg.rules[0].enabled = true;
        cfg.rules[0].target = RouteTarget::Remote;
        cfg.rules[0].target_model_id = None;
        cfg.rules[2].enabled = true;
        cfg.rules[2].target = RouteTarget::Remote;
        cfg.rules[2].target_model_id = None;
        cfg.rules.push(InterceptRule {
            id: "manual-orch".to_owned(),
            label: "Manual Orch".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-pro-orchestrator".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/opus-high".to_owned()),
        });
        cfg.rules.push(InterceptRule {
            id: "acc-carbon".to_owned(),
            label: "Acc Carbon".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-4-carbon-high".to_owned(),
            target: RouteTarget::Account,
            target_model_id: None,
        });

        assert!(has_exact_remote_model(&cfg, "claude-opus-5-5-high"));
        assert!(!has_exact_remote_model(&cfg, "gemini-pro-orchestrator"));
        assert!(has_enabled_exact_rule(&cfg, "gemini-pro-orchestrator"));
        assert!(has_enabled_exact_rule(&cfg, "gemini-4-carbon-high"));
        assert!(!has_enabled_exact_rule(&cfg, "claude-opus-5-5-high"));

        let d_exact = resolve_route(&cfg, "claude-opus-5-5-high", false);
        assert_eq!(classify_native_match(&cfg, "claude-opus-5-5-high", &d_exact), "exact");

        let d_manual = resolve_route(&cfg, "gemini-pro-orchestrator", false);
        assert_eq!(classify_native_match(&cfg, "gemini-pro-orchestrator", &d_manual), "manual");

        let d_fallback = resolve_route(&cfg, "gemini-3.5-flash-lite", false);
        assert_eq!(classify_native_match(&cfg, "gemini-3.5-flash-lite", &d_fallback), "fallback");

        let d_account = resolve_route(&cfg, "gemini-4-carbon-high", false);
        assert_eq!(classify_native_match(&cfg, "gemini-4-carbon-high", &d_account), "account");
    }

    #[test]
    fn disabled_exact_rule_target_falls_back_to_remote_instead_of_account() {
        let mut cfg = test_cfg();
        cfg.models.push(CustomModelConfig {
            id: "cpa/stale-orch".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "stale-orch".to_owned(),
            display_name: "Stale Orch".to_owned(),
            enabled: false,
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
            id: "exact-stale".to_owned(),
            label: "Exact Stale".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-pro-orchestrator".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/stale-orch".to_owned()),
        });

        let decision = resolve_route(&cfg, "gemini-pro-orchestrator", false);
        match &decision {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/hydrogen-low");
                assert_eq!(matched_rule.as_deref(), Some("Exact Stale (fallback)"));
            }
            RouteDecision::Account { .. } => {
                panic!("disabled exact rule target must fall back to remote instead of leaking to Account");
            }
        }
        assert_eq!(classify_native_match(&cfg, "gemini-pro-orchestrator", &decision), "fallback");
    }

    #[test]
    fn image_fallback_routes_to_image_model_and_text_skips_nano_banana() {
        let mut cfg = test_cfg();
        cfg.models.insert(
            0,
            CustomModelConfig {
                id: "cpa/gemini-nano-banana-3".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-nano-banana-3".to_owned(),
                display_name: "Nano Banana 3".to_owned(),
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
                supports_thinking: false,
            },
        );
        cfg.models.push(CustomModelConfig {
            id: "cpa/gemini-3.1-flash-image".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-3.1-flash-image".to_owned(),
            display_name: "Gemini 3.1 Flash Image".to_owned(),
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
            supports_thinking: false,
        });
        cfg.rules[0].enabled = true;
        cfg.rules[0].pattern = "*flash*, tab_*".to_owned();
        cfg.rules[0].target = RouteTarget::Remote;
        cfg.rules[0].target_model_id = None;
        cfg.rules[2].enabled = true;
        cfg.rules[2].target = RouteTarget::Remote;
        cfg.rules[2].target_model_id = None;

        // Unknown flash image model falls back to remote flash-image, not text flash.
        match resolve_route(&cfg, "gemini-2.5-flash-image", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-3.1-flash-image");
            }
            RouteDecision::Account { .. } => panic!("expected flash-image fallback"),
        }

        // Unknown banana image model prefers remote banana image model.
        match resolve_route(&cfg, "gemini-nano-banana-4", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-nano-banana-3");
            }
            RouteDecision::Account { .. } => panic!("expected banana image fallback"),
        }

        // Unknown text model must skip nano-banana even when it is first in models.
        match resolve_route(&cfg, "gemini-unknown-text", false) {
            RouteDecision::Remote { chain, .. } => {
                assert!(!is_non_text_model(&chain[0].model.upstream_model.to_ascii_lowercase()));
            }
            RouteDecision::Account { .. } => panic!("expected text fallback"),
        }

        // If no remote image model is enabled, an image request does not fall back to a text LLM.
        cfg.models.retain(|m| !is_image_model(&m.upstream_model.to_ascii_lowercase()));
        match resolve_route(&cfg, "imagen-4", false) {
            RouteDecision::Account { .. } => {}
            RouteDecision::Remote { chain, .. } => {
                panic!("image request must not fall back to text model {}", chain[0].model.id);
            }
        }
    }

    #[test]
    fn exact_effort_model_beats_earlier_base_model_virtual_thinking_levels() {
        let mut cfg = test_cfg();
        cfg.models = vec![
            // Base model listed FIRST in alphabetical order with thinking_levels populated.
            CustomModelConfig {
                id: "cpa/gemini-4-neon".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-neon".to_owned(),
                display_name: "Gemini Neon".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: false,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_048_576,
                max_output_tokens: 262_144,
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
            // Explicit effort variant listed AFTER the base model.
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
                context_window: 1_048_576,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: Vec::new(),
                supports_images: true,
                supports_thinking: true,
            },
            // Pure virtual thinking-level model with NO explicit -high/-low variants.
            CustomModelConfig {
                id: "cpa/gemini-3.8-flash".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-3.8-flash".to_owned(),
                display_name: "Gemini 3.8 Flash".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 1_048_576,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: vec!["low".to_owned(), "medium".to_owned(), "high".to_owned()],
                supports_images: true,
                supports_thinking: true,
            },
            // Explicit effort variant with a custom effort_group.
            CustomModelConfig {
                id: "cpa/alt-neon-high".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "alt-neon-high".to_owned(),
                display_name: "Alt Neon (High)".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: Some("neon-pro".to_owned()),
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

        // 1. Explicit `-xhigh` slug MUST resolve to `cpa/gemini-4-neon-xhigh`, NOT `cpa/gemini-4-neon`.
        match resolve_route(&cfg, "custom-cpa-gemini-4-neon-xhigh", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-4-neon-xhigh");
                assert_eq!(chain[0].model.upstream_model, "gemini-4-neon-xhigh");
            }
            RouteDecision::Account { .. } => panic!("expected explicit xhigh model"),
        }
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-cpa-gemini-4-neon-xhigh"), None);

        // 2. Base slug still resolves directly to the base model without virtual override.
        match resolve_route(&cfg, "custom-cpa-gemini-4-neon", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-4-neon");
            }
            RouteDecision::Account { .. } => panic!("expected base neon model"),
        }
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-cpa-gemini-4-neon"), None);

        // 3. Pure virtual slug resolves to base model AND returns the virtual thinking level.
        match resolve_route(&cfg, "custom-cpa-gemini-3-8-flash-high", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-3.8-flash");
                assert_eq!(chain[0].model.upstream_model, "gemini-3.8-flash");
            }
            RouteDecision::Account { .. } => panic!("expected virtual flash-high match"),
        }
        assert_eq!(
            resolve_virtual_thinking_level(&cfg, "custom-cpa-gemini-3-8-flash-high"),
            Some("high")
        );
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-cpa-gemini-3-8-flash-max"), None);

        // 4. Custom `effort_group` published slug matches its explicit effort variant directly.
        match resolve_route(&cfg, "custom-neon-pro-high", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/alt-neon-high");
            }
            RouteDecision::Account { .. } => panic!("expected custom effort_group exact match"),
        }
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-neon-pro-high"), None);

        // 5. Disabled explicit `-xhigh` variant fails closed instead of hijacking to base `cpa/gemini-4-neon`.
        cfg.models[1].enabled = false;
        assert!(matches!(
            resolve_route(&cfg, "custom-cpa-gemini-4-neon-xhigh", false),
            RouteDecision::Account { matched_rule: None }
        ));
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-cpa-gemini-4-neon-xhigh"), None);
    }

    #[test]
    fn routing_edge_cases_respect_thinking_video_word_boundary_glob_len_and_bare_ids() {
        assert!(is_non_text_model("grok-imagine-video-1"));
        assert!(!contains_word_token("proxy-provider-production", "pro"));
        assert!(contains_word_token("gemini-2.5-pro-preview", "pro"));

        let mut cfg = test_cfg();
        // Wildcard tie-breaking prefers longer literal pattern before list order.
        cfg.rules = vec![
            InterceptRule {
                id: "broad".to_owned(),
                label: "Broad".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "*gemini*".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: Some("cpa/opus-high".to_owned()),
            },
            InterceptRule {
                id: "narrow".to_owned(),
                label: "Narrow".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "*gemini-special*".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: Some("cpa/hydrogen-low".to_owned()),
            },
        ];
        match resolve_route(&cfg, "gemini-special-v1", false) {
            RouteDecision::Remote { chain, matched_rule } => {
                assert_eq!(chain[0].model.id, "cpa/hydrogen-low");
                assert_eq!(matched_rule.as_deref(), Some("Narrow"));
            }
            RouteDecision::Account { .. } => panic!("expected narrower wildcard rule"),
        }

        // Wildcard rule matching same upstream_model when auto_map_native=false is "fallback", not "exact".
        cfg.auto_map_native = false;
        cfg.rules = vec![InterceptRule {
            id: "wc-same".to_owned(),
            label: "WC".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "*opus*".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: Some("cpa/opus-high".to_owned()),
        }];
        let d_wc = resolve_route(&cfg, "claude-opus-5-5-high", false);
        assert_eq!(classify_native_match(&cfg, "claude-opus-5-5-high", &d_wc), "fallback");

        // Virtual thinking levels are ignored when supports_thinking is false.
        cfg.models.push(CustomModelConfig {
            id: "cpa/no-think".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "no-think".to_owned(),
            display_name: "No Think".to_owned(),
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
            supports_thinking: false,
        });
        assert_eq!(resolve_virtual_thinking_level(&cfg, "custom-cpa-no-think-high"), None);
        assert!(matches!(
            resolve_route(&cfg, "custom-cpa-no-think-high", false),
            RouteDecision::Account { .. }
        ));

        // Disabled bare custom ID (no '/') must not shadow native model rules/auto-map.
        cfg.auto_map_native = true;
        cfg.models.push(CustomModelConfig {
            id: "gemini-4-native-shadow".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "gemini-4-native-shadow".to_owned(),
            display_name: "Shadow".to_owned(),
            enabled: false,
            disabled_reason: Some(crate::config::ModelDisableReason::User),
            show_in_picker: false,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
            custom_token_limits: false,
            thinking_levels: vec![],
            supports_images: true,
            supports_thinking: true,
        });
        cfg.rules = vec![InterceptRule {
            id: "acc-shadow".to_owned(),
            label: "Shadow Rule".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "gemini-4-native-shadow".to_owned(),
            target: RouteTarget::Account,
            target_model_id: None,
        }];
        match resolve_route(&cfg, "gemini-4-native-shadow", false) {
            RouteDecision::Account { matched_rule } => {
                assert_eq!(matched_rule.as_deref(), Some("Shadow Rule"));
            }
            RouteDecision::Remote { .. } => panic!("expected native rule to apply"),
        }

        // `proxy-model` must not fall back to a `provider-model` via raw `"pro"` substring.
        let mut pro_cfg = test_cfg();
        pro_cfg.models = vec![
            CustomModelConfig {
                id: "cpa/provider-chat".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "provider-chat".to_owned(),
                display_name: "Provider Chat".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: vec![],
                supports_images: true,
                supports_thinking: true,
            },
            CustomModelConfig {
                id: "cpa/gemini-2.5-flash".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-2.5-flash".to_owned(),
                display_name: "Flash".to_owned(),
                enabled: true,
                disabled_reason: None,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                custom_token_limits: false,
                thinking_levels: vec![],
                supports_images: true,
                supports_thinking: true,
            },
        ];
        pro_cfg.rules = vec![InterceptRule {
            id: "all".to_owned(),
            label: "All".to_owned(),
            enabled: true,
            kind: RuleKind::ModelPattern,
            pattern: "*".to_owned(),
            target: RouteTarget::Remote,
            target_model_id: None,
        }];
        match resolve_route(&pro_cfg, "proxy-router", false) {
            RouteDecision::Remote { chain, .. } => {
                assert_eq!(chain[0].model.id, "cpa/gemini-2.5-flash");
            }
            RouteDecision::Account { .. } => panic!("expected flash fallback instead of false pro match"),
        }
    }
}
