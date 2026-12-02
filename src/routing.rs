//! Routing decision engine: Master switch, Account vs Remote intercept rules, and fallback chains.

use std::collections::HashSet;

use crate::catalog::{allocate_placeholders, catalog_slug, is_native_orchestrator_id, is_native_worker_id};
use crate::config::{BridgeConfig, CustomModelConfig, MasterMode, RemoteConfig, RouteTarget, RuleKind};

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

    // 1. Direct match against an enabled custom model (by ID, catalog slug, or placeholder enum).
    if let Some(model) = match_direct_custom_model(cfg, normalized) {
        let chain = build_fallback_chain(cfg, model);
        if !chain.is_empty() {
            return RouteDecision::Remote {
                chain,
                matched_rule: None,
            };
        }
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
        return apply_rule(cfg, rule);
    }

    // 4. Explicit native model pattern rules ranked by specificity: exact (3) > specific wildcard (2) > catch-all * (1).
    let mut best_specific: Option<(u8, &crate::config::InterceptRule)> = None;
    let mut catch_all: Option<&crate::config::InterceptRule> = None;
    for rule in &cfg.rules {
        if !rule.enabled || rule.kind != RuleKind::ModelPattern {
            continue;
        }
        let rank = rule_specificity(normalized, &rule.pattern);
        if rank >= 2 && best_specific.is_none_or(|(best_rank, _)| rank > best_rank) {
            best_specific = Some((rank, rule));
        } else if rank == 1 && catch_all.is_none() {
            catch_all = Some(rule);
        }
    }

    if let Some((_, rule)) = best_specific {
        return apply_rule(cfg, rule);
    }

    // 5. Auto-Map Native -> Remote: 1:1 exact match against enabled remote models' upstream_model
    //    (also enabled for injected native Orchestrator/Worker entries when auto_map_native is off).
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

    // 6. Catch-all `*` rule applies to remaining native models that had no exact auto-map match.
    if let Some(rule) = catch_all {
        return apply_rule(cfg, rule);
    }

    RouteDecision::Account { matched_rule: None }
}

fn match_auto_map_remote<'a>(cfg: &'a BridgeConfig, normalized_native: &str) -> Option<&'a CustomModelConfig> {
    let target = normalized_native.to_ascii_lowercase();
    cfg.models.iter().find(|m| {
        if !m.enabled {
            return false;
        }
        let upstream = strip_models_prefix(&m.upstream_model).to_ascii_lowercase();
        if upstream != target {
            return false;
        }
        cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
    })
}

fn apply_rule(cfg: &BridgeConfig, rule: &crate::config::InterceptRule) -> RouteDecision {
    match rule.target {
        RouteTarget::Account => RouteDecision::Account {
            matched_rule: Some(rule.label.clone()),
        },
        RouteTarget::Remote => {
            let Some(target_id) = rule.target_model_id.as_deref() else {
                return RouteDecision::Account {
                    matched_rule: Some(format!("{} (no target)", rule.label)),
                };
            };
            let Some(model) = cfg.models.iter().find(|m| m.enabled && m.id == target_id) else {
                return RouteDecision::Account {
                    matched_rule: Some(format!("{} (target disabled)", rule.label)),
                };
            };
            let chain = build_fallback_chain(cfg, model);
            if chain.is_empty() {
                return RouteDecision::Account {
                    matched_rule: Some(format!("{} (remote disabled)", rule.label)),
                };
            }
            RouteDecision::Remote {
                chain,
                matched_rule: Some(rule.label.clone()),
            }
        }
    }
}

fn match_direct_custom_model<'a>(cfg: &'a BridgeConfig, normalized: &str) -> Option<&'a CustomModelConfig> {
    let slots = allocate_placeholders(&cfg.models, &HashSet::new());
    cfg.models.iter().find(|m| {
        if !m.enabled {
            return false;
        }
        let id_clean = strip_models_prefix(&m.id);
        let slug = catalog_slug(m);
        id_clean.eq_ignore_ascii_case(normalized)
            || slug.eq_ignore_ascii_case(normalized)
            || slots
                .get(&m.id)
                .is_some_and(|slot| slot.eq_ignore_ascii_case(normalized))
    })
}

/// Build an ordered deduplicated chain `[primary, ...fallbacks]` of enabled model + remote pairs.
#[must_use]
pub fn build_fallback_chain(cfg: &BridgeConfig, primary: &CustomModelConfig) -> Vec<RemoteCandidate> {
    let mut visited = HashSet::new();
    let mut chain = Vec::with_capacity(1 + primary.fallback_models.len());

    let mut push_model = |model: &CustomModelConfig| {
        if !model.enabled || !visited.insert(model.id.clone()) {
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

/// Compute highest specificity match across a comma-separated pattern list.
#[must_use]
pub fn rule_specificity(selector: &str, patterns_csv: &str) -> u8 {
    let target = strip_models_prefix(selector).to_ascii_lowercase();
    if target.is_empty() || target.starts_with("custom-") {
        return 0;
    }
    let mut best = 0u8;
    for raw in patterns_csv.split(',') {
        let pattern = strip_models_prefix(raw).to_ascii_lowercase();
        if pattern.is_empty() {
            continue;
        }
        let rank = if !pattern.contains('*') {
            u8::from(target == pattern) * 3
        } else if pattern == "*" {
            1
        } else if glob_match(&pattern, &target) {
            2
        } else {
            0
        };
        if rank > best {
            best = rank;
        }
    }
    best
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

fn strip_models_prefix(s: &str) -> &str {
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
                    id: "cpa/opus-high".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "claude-opus-5-5-high".to_owned(),
                    display_name: "Opus High".to_owned(),
                    enabled: true,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![],
                    fallback_models: vec!["cpa/hydrogen-low".to_owned()],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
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
            show_in_picker: true,
            effort_group: None,
            native_roles: vec![],
            fallback_models: vec![],
            context_window: 200_000,
            max_output_tokens: 65_536,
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
}
