//! Embedded Web UI serving and local control-plane JSON API (`/api/*`).

use std::collections::{HashMap, HashSet};
use std::io::SeekFrom;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, Request, Response, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect};
use futures_util::stream;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use crate::AppState;
use crate::antigravity::{detect_status, detect_status_without_log};
use crate::catalog::{
    is_background_model, is_hidden_by_remote_mirror_prechecked, is_remote_mirror_active,
};
use crate::wallpaper;
use crate::config::{
    BridgeConfig, ConfigStore, CustomModelConfig, MAX_CONTEXT_WINDOW, MAX_MAX_OUTPUT_TOKENS,
    MIN_CONTEXT_WINDOW, MIN_MAX_OUTPUT_TOKENS, MasterMode, ModelDisableReason, RemoteConfig,
    RouteTarget,
};
use crate::proxy::is_loopback_host;
use crate::routing::{
    RouteDecision, classify_native_match, has_enabled_exact_rule, has_exact_remote_model, resolve_route,
};

#[derive(RustEmbed)]
#[folder = "web/"]
struct WebAssets;

const SESSION_COOKIE: &str = "agy_bridge_session";
const SESSION_COOKIE_PREFIX: &str = "agy_bridge_session=";

/// Query params for one-time `/auth?code=...` browser login.
#[derive(Debug, Deserialize)]
pub struct AuthQuery {
    pub code: String,
}

/// Request payload for `POST /api/ssh/probe`, `/api/ssh/install`, `/api/ssh/sync`, `/api/ssh/uninstall`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostPayload {
    pub host: String,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub restart_ls: bool,
}

/// Request payload for `POST /api/mode`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModePayload {
    pub master_mode: MasterMode,
}

/// Request payload for `POST /api/rules/{id}/target`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleTargetPayload {
    pub target: RouteTarget,
    #[serde(default)]
    pub target_model_id: Option<String>,
    #[serde(default)]
    pub enabled: Option<bool>,
}

/// Discovered upstream model entry parsed from a remote's `/v1beta/models` or `/v1/models` list.
#[derive(Debug)]
struct DiscoveredModel {
    id: String,
    display_name: String,
    context_window: Option<u32>,
    max_output_tokens: Option<u32>,
    supports_images: Option<bool>,
    supports_thinking: Option<bool>,
    thinking_levels: Vec<String>,
    non_text_metadata: bool,
}

fn apply_security_headers(headers: &mut axum::http::HeaderMap, is_ui: bool) {
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::X_FRAME_OPTIONS,
        header::HeaderValue::from_static("DENY"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        header::HeaderValue::from_static("no-referrer"),
    );
    if is_ui {
        headers.insert(
            header::CONTENT_SECURITY_POLICY,
            header::HeaderValue::from_static("frame-ancestors 'none'"),
        );
    }
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut diff = ab.len() ^ bb.len();
    let max_len = ab.len().max(bb.len());
    for i in 0..max_len {
        let x = ab.get(i).copied().unwrap_or(0);
        let y = bb.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// Lightweight health check endpoint (`GET /healthz`).
pub async fn healthz(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if !is_loopback_host(&headers) {
        return api_error(StatusCode::FORBIDDEN, "forbidden host");
    }
    let cfg = state.config_snapshot();
    let mut resp = Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "port": state.bound_port(),
        "masterMode": cfg.master_mode
    }))
    .into_response();
    apply_security_headers(resp.headers_mut(), false);
    resp
}

/// Exchange a one-time bootstrap token for an `HttpOnly` loopback session cookie.
pub async fn auth_exchange(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<AuthQuery>,
) -> Response<Body> {
    if !is_loopback_host(&headers) {
        return api_error(StatusCode::FORBIDDEN, "forbidden host");
    }
    let Some(session_token) = state.exchange_login_code(&query.code) else {
        return api_error(StatusCode::UNAUTHORIZED, "invalid or expired sign-in link");
    };
    let cookie = format!("{SESSION_COOKIE}={session_token}; HttpOnly; SameSite=Strict; Path=/api");
    let mut resp = Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(header::SET_COOKIE, cookie)
        .header(header::LOCATION, "/ui/")
        .body(Body::empty())
        .unwrap_or_else(|_| Redirect::to("/ui/").into_response());
    apply_security_headers(resp.headers_mut(), true);
    resp
}

/// Redirect `/` to `/ui/`.
pub async fn root_redirect() -> Redirect {
    Redirect::to("/ui/")
}

/// Serve `/favicon.ico` directly from the embedded SVG icon so browser requests do not hit the proxy fallback.
pub async fn serve_favicon(headers: HeaderMap) -> Response<Body> {
    serve_ui(headers, Some(Path("icon.svg".to_owned()))).await
}

fn ui_asset_mime(path: &str) -> &'static str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".html") {
        "text/html; charset=utf-8"
    } else if lower.ends_with(".js") {
        "application/javascript; charset=utf-8"
    } else if lower.ends_with(".css") {
        "text/css; charset=utf-8"
    } else if lower.ends_with(".svg") {
        "image/svg+xml"
    } else if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".ico") {
        "image/x-icon"
    } else if lower.ends_with(".json") {
        "application/json; charset=utf-8"
    } else if lower.ends_with(".woff2") {
        "font/woff2"
    } else if lower.ends_with(".woff") {
        "font/woff"
    } else {
        "application/octet-stream"
    }
}

/// Serve embedded static files under `/ui/` and `/ui/{*path}`.
pub async fn serve_ui(
    headers: HeaderMap,
    path: Option<Path<String>>,
) -> Response<Body> {
    if !is_loopback_host(&headers) {
        return api_error(StatusCode::FORBIDDEN, "forbidden host");
    }
    let asset_path = match path {
        Some(Path(p)) if !p.is_empty() => p,
        _ => "index.html".to_owned(),
    };
    let (resolved_name, file) = match WebAssets::get(&asset_path) {
        Some(f) => (asset_path.as_str(), f),
        None => {
            // Missing asset files with explicit extensions return 404 rather than SPA index.html.
            if asset_path
                .rsplit('/')
                .next()
                .is_some_and(|seg| seg.contains('.'))
            {
                return api_error(StatusCode::NOT_FOUND, "ui asset not found");
            }
            match WebAssets::get("index.html") {
                Some(f) => ("index.html", f),
                None => return api_error(StatusCode::NOT_FOUND, "ui asset missing"),
            }
        }
    };
    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, ui_asset_mime(resolved_name))
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(file.data.into_owned()))
        .unwrap_or_else(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "asset response error"));
    apply_security_headers(resp.headers_mut(), true);
    resp
}

/// Axum middleware enforcing loopback Host, Origin, Sec-Fetch-Site, and session cookie on all `/api/*` routes.
pub async fn control_plane_auth_middleware(
    State(state): State<Arc<AppState>>,
    req: Request<Body>,
    next: Next,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, req.method(), req.headers()) {
        return err;
    }
    let mut resp = next.run(req).await;
    apply_security_headers(resp.headers_mut(), false);
    resp
}

/// `GET /api/config` — return redacted config + current runtime status.
pub async fn get_config(State(state): State<Arc<AppState>>) -> Response<Body> {
    let cfg = state.config_snapshot();
    Json(cfg.redacted()).into_response()
}

/// `PUT /api/config` — validate, encrypt secrets, persist atomically, and hot-reload in memory.
pub async fn put_config(
    State(state): State<Arc<AppState>>,
    Json(incoming): Json<BridgeConfig>,
) -> Response<Body> {
    let bound_port = state.bound_port();
    let res = state
        .mutate_config_async(move |current| {
            let mut next = incoming;
            for remote in &next.remotes {
                if crate::proxy::is_self_loop_url(remote.base_url.trim(), bound_port) {
                    return Err(crate::error::BridgeError::InvalidConfig(format!(
                        "remote '{}' baseUrl cannot target agy-bridge's own listening port",
                        remote.id
                    )));
                }
            }
            let visual_changed =
                next.wallpaper != current.wallpaper || next.chat_effects != current.chat_effects;
            let auto_hook_changed = next.auto_hook_antigravity != current.auto_hook_antigravity;
            let auto_update_changed = next.auto_update != current.auto_update;
            ConfigStore::merge_preserved_secrets(&mut next, current);
            reconcile_model_disable_reasons(&mut next, current);
            *current = next;
            Ok((true, (visual_changed, auto_hook_changed, auto_update_changed)))
        })
        .await;
    let (visual_changed, auto_hook_changed, auto_update_changed) = match res {
        Ok(flags) => flags,
        Err(err) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    if visual_changed {
        state.bump_wallpaper_rev();
    } else if auto_hook_changed {
        state.notify_monitor();
    }
    if auto_update_changed {
        state.updater.notify_config_changed();
    }
    let saved = state.config_snapshot();
    Json(saved.redacted()).into_response()
}

/// `POST /api/mode` — instant global `Account` ↔ `Remote` toggle.
pub async fn set_mode(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<ModePayload>,
) -> Response<Body> {
    let mode = payload.master_mode;
    if let Err(err) = state
        .mutate_config_async(move |cfg| {
            cfg.master_mode = mode;
            Ok((true, ()))
        })
        .await
    {
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    Json(json!({ "masterMode": mode })).into_response()
}

/// `POST /api/rules/{id}/target` — instant per-rule `Account` ↔ `Remote` switch.
pub async fn set_rule_target(
    State(state): State<Arc<AppState>>,
    Path(rule_id): Path<String>,
    Json(payload): Json<RuleTargetPayload>,
) -> Response<Body> {
    let res = state
        .mutate_config_async(move |cfg| {
            let Some(rule) = cfg.rules.iter_mut().find(|r| r.id == rule_id) else {
                return Ok((false, false));
            };
            rule.target = payload.target;
            if let Some(ref target_model_id) = payload.target_model_id {
                rule.target_model_id = if target_model_id.trim().is_empty() {
                    None
                } else {
                    Some(target_model_id.clone())
                };
            }
            if let Some(enabled) = payload.enabled {
                rule.enabled = enabled;
            }
            Ok((true, true))
        })
        .await;
    match res {
        Ok(false) => api_error(StatusCode::NOT_FOUND, "rule not found"),
        Ok(true) => Json(state.config_snapshot().redacted()).into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    }
}

/// Summary of changes applied while merging a remote's `/v1beta/models` list into config.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SyncMergeStats {
    pub added: usize,
    pub reenabled: usize,
    pub updated: usize,
    pub disabled: usize,
}

impl SyncMergeStats {
    /// Return `true` when any model was added, re-enabled, updated, or disabled.
    #[must_use]
    pub const fn has_changes(self) -> bool {
        self.added > 0 || self.reenabled > 0 || self.updated > 0 || self.disabled > 0
    }
}

fn reconcile_model_disable_reasons(incoming: &mut BridgeConfig, existing: &BridgeConfig) {
    let prev_by_id: HashMap<&str, &CustomModelConfig> = existing
        .models
        .iter()
        .map(|m| (m.id.as_str(), m))
        .collect();
    for model in &mut incoming.models {
        model.thinking_levels = crate::config::normalize_thinking_levels(&model.thinking_levels);
        if model.thinking_levels.len() < 2 {
            model.thinking_levels.clear();
        }
        // Only lock `custom_token_limits` when explicitly requested by the caller (Web UI sets it
        // on token edits), so stale browser tabs saving unrelated settings never revert and lock
        // limits updated by background auto-sync.
        if model.enabled {
            model.disabled_reason = None;
            continue;
        }
        match prev_by_id.get(model.id.as_str()) {
            None => {
                model.disabled_reason =
                    Some(model.disabled_reason.unwrap_or(ModelDisableReason::User));
            }
            Some(prev) if prev.enabled => {
                model.disabled_reason = Some(ModelDisableReason::User);
            }
            Some(prev) => {
                if model.disabled_reason.is_none() {
                    model.disabled_reason = prev.disabled_reason;
                }
            }
        }
    }
}

fn merge_discovered_models(
    next: &mut BridgeConfig,
    remote_id: &str,
    discovered: &[DiscoveredModel],
    reconcile_legacy: bool,
) -> SyncMergeStats {
    let mut existing_indices: HashMap<String, Vec<usize>> = HashMap::new();
    let mut existing_ids: HashSet<String> = HashSet::with_capacity(next.models.len());
    for (idx, m) in next.models.iter().enumerate() {
        existing_ids.insert(m.id.clone());
        if m.remote_id == remote_id {
            let norm = crate::routing::strip_models_prefix(&m.upstream_model).to_ascii_lowercase();
            existing_indices.entry(norm).or_default().push(idx);
        }
    }

    let mut seen_in_batch = HashSet::new();
    let mut stats = SyncMergeStats::default();
    for item in discovered {
        let clean_id = crate::routing::strip_models_prefix(&item.id);
        let norm = clean_id.to_ascii_lowercase();
        if clean_id.is_empty() || !seen_in_batch.insert(norm.clone()) {
            continue;
        }
        if let Some(indices) = existing_indices.get(&norm) {
            for &idx in indices {
                let m = &mut next.models[idx];
                let mut changed = false;
                if !m.enabled
                    && (m.disabled_reason == Some(ModelDisableReason::Sync)
                        || (reconcile_legacy && m.disabled_reason.is_none()))
                {
                    m.enabled = true;
                    m.disabled_reason = None;
                    stats.reenabled += 1;
                } else if m.enabled && m.disabled_reason.is_some() {
                    m.disabled_reason = None;
                    changed = true;
                }
                if !m.custom_token_limits {
                    let target_cw = item.context_window.unwrap_or(m.context_window);
                    if let Some(cw) = item.context_window
                        && m.context_window != cw
                    {
                        m.context_window = cw;
                        changed = true;
                    }
                    if let Some(raw_max_out) = item.max_output_tokens {
                        let clamped = raw_max_out.min(target_cw);
                        if m.max_output_tokens != clamped {
                            m.max_output_tokens = clamped;
                            changed = true;
                        }
                    } else if m.max_output_tokens > m.context_window {
                        m.max_output_tokens = m.context_window;
                        changed = true;
                    }
                }
                if let Some(imgs) = item.supports_images
                    && m.supports_images != imgs
                {
                    m.supports_images = imgs;
                    changed = true;
                }
                let synced_levels = if item.supports_thinking != Some(false) && item.thinking_levels.len() >= 2 {
                    item.thinking_levels.clone()
                } else {
                    Vec::new()
                };
                if m.thinking_levels != synced_levels {
                    m.thinking_levels = synced_levels;
                    changed = true;
                }
                let effective_thinking = if item.supports_thinking == Some(false) {
                    Some(false)
                } else if !m.thinking_levels.is_empty() {
                    Some(true)
                } else {
                    item.supports_thinking
                };
                if let Some(think) = effective_thinking
                    && m.supports_thinking != think
                {
                    m.supports_thinking = think;
                    changed = true;
                }
                if changed {
                    stats.updated += 1;
                }
            }
            continue;
        }
        let base_id = format!("{remote_id}/{clean_id}");
        let mut unique_id = base_id.clone();
        let mut suffix = 2u32;
        while !existing_ids.insert(unique_id.clone()) {
            unique_id = format!("{base_id}-{suffix}");
            suffix += 1;
        }
        let context_window = item.context_window.unwrap_or(200_000);
        let max_output_tokens = item
            .max_output_tokens
            .unwrap_or_else(|| 65_536u32.min(context_window / 2).max(1_024))
            .min(context_window);
        let thinking_levels = if item.supports_thinking != Some(false) && item.thinking_levels.len() >= 2 {
            item.thinking_levels.clone()
        } else {
            Vec::new()
        };
        let supports_thinking = if item.supports_thinking == Some(false) {
            false
        } else if !thinking_levels.is_empty() {
            true
        } else {
            item.supports_thinking.unwrap_or(true)
        };
        next.models.push(CustomModelConfig {
            id: unique_id,
            remote_id: remote_id.to_owned(),
            upstream_model: clean_id.to_owned(),
            display_name: item.display_name.clone(),
            enabled: true,
            disabled_reason: None,
            show_in_picker: !(crate::routing::is_non_text_model(&norm) || item.non_text_metadata),
            effort_group: None,
            native_roles: Vec::new(),
            fallback_models: Vec::new(),
            context_window,
            max_output_tokens,
            custom_token_limits: false,
            thinking_levels,
            supports_images: item.supports_images.unwrap_or(true),
            supports_thinking,
        });
        stats.added += 1;
    }

    // Only auto-disable stale models when the remote returned a valid non-empty list.
    if !seen_in_batch.is_empty() {
        for m in &mut next.models {
            if m.remote_id == remote_id && m.enabled {
                let norm = crate::routing::strip_models_prefix(&m.upstream_model).to_ascii_lowercase();
                if !seen_in_batch.contains(&norm) {
                    m.enabled = false;
                    m.disabled_reason = Some(ModelDisableReason::Sync);
                    stats.disabled += 1;
                }
            }
        }
    }

    stats
}

/// Fetch and merge models from all enabled remotes concurrently using a custom request timeout,
/// returning `(stats, fetched_any_non_empty)` so callers can distinguish transient failures from
/// healthy syncs.
pub async fn sync_all_enabled_remotes_detailed(
    state: &Arc<AppState>,
    reason: &str,
    timeout: Duration,
) -> (SyncMergeStats, bool) {
    let remotes: Vec<RemoteConfig> = state
        .config_snapshot()
        .remotes
        .iter()
        .filter(|r| r.enabled && !r.base_url.trim().is_empty())
        .cloned()
        .collect();
    if remotes.is_empty() {
        return (SyncMergeStats::default(), false);
    }

    let bound_port = state.bound_port();
    let fetches = remotes.into_iter().map(|remote| {
        let http = &state.http;
        async move {
            let res = query_remote_models_with_timeout(http, &remote, timeout, bound_port).await;
            (remote.id, remote.base_url, res)
        }
    });
    let mut batches = Vec::new();
    for (remote_id, fetched_base, res) in futures_util::future::join_all(fetches).await {
        match res {
            Ok(discovered) => batches.push((remote_id, fetched_base, discovered)),
            Err(err) => {
                tracing::debug!(remote = %remote_id, reason, error = %err, "auto-sync remote failed");
            }
        }
    }
    if batches.is_empty() {
        return (SyncMergeStats::default(), false);
    }

    let fetched_any = batches.iter().any(|(_, _, discovered)| !discovered.is_empty());
    let res = state
        .mutate_config_async(move |next| {
            let mut total = SyncMergeStats::default();
            for (remote_id, fetched_base, discovered) in &batches {
                // Skip remotes deleted, disabled, or repointed while the fetch was in flight.
                if !next
                    .remotes
                    .iter()
                    .any(|r| r.id == *remote_id && r.enabled && r.base_url == *fetched_base)
                {
                    continue;
                }
                let stats = merge_discovered_models(next, remote_id, discovered, false);
                total.added += stats.added;
                total.reenabled += stats.reenabled;
                total.updated += stats.updated;
                total.disabled += stats.disabled;
            }
            Ok((total.has_changes(), total))
        })
        .await;

    let total = match res {
        Ok(total) => {
            if total.has_changes() {
                tracing::info!(
                    reason,
                    added = total.added,
                    reenabled = total.reenabled,
                    updated = total.updated,
                    disabled = total.disabled,
                    "auto-synced remote models"
                );
            }
            total
        }
        Err(err) => {
            tracing::warn!(reason, error = %err, "auto-sync failed to persist updated config");
            SyncMergeStats::default()
        }
    };
    (total, fetched_any)
}

/// Fetch and merge models from all enabled remotes without overwriting existing model settings.
#[cfg(test)]
pub async fn sync_all_enabled_remotes(state: &Arc<AppState>, reason: &str) -> usize {
    sync_all_enabled_remotes_detailed(state, reason, Duration::from_secs(15))
        .await
        .0
        .added
}

/// `POST /api/remotes/{id}/sync` — fetch all remote models and merge them directly into config,
/// recovering sync-disabled/legacy models while preserving explicit user disables and overrides.
pub async fn sync_remote_models(
    State(state): State<Arc<AppState>>,
    Path(remote_id): Path<String>,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let Some(remote) = cfg.remotes.iter().find(|r| r.id == remote_id).cloned() else {
        return api_error(StatusCode::NOT_FOUND, "remote not found");
    };
    if !remote.enabled {
        return api_error(StatusCode::CONFLICT, "remote is disabled");
    }
    let fetched_base = remote.base_url.clone();

    let discovered = match query_remote_models(&state.http, &remote, state.bound_port()).await {
        Ok(models) => models,
        Err(err) => return api_error(StatusCode::BAD_GATEWAY, &err),
    };
    let discovered_len = discovered.len();

    let res = state
        .mutate_config_async(move |next| {
            if !next
                .remotes
                .iter()
                .any(|r| r.id == remote_id && r.enabled && r.base_url == fetched_base)
            {
                return Ok((false, None));
            }
            let stats = merge_discovered_models(next, &remote_id, &discovered, true);
            Ok((stats.has_changes(), Some(stats)))
        })
        .await;
    let stats = match res {
        Ok(Some(stats)) => stats,
        Ok(None) => return api_error(StatusCode::CONFLICT, "remote changed or was disabled during sync"),
        Err(err) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    let saved = state.config_snapshot();
    Json(json!({
        "config": saved.redacted(),
        "added": stats.added,
        "reenabled": stats.reenabled,
        "updated": stats.updated,
        "disabled": stats.disabled,
        "total": discovered_len
    }))
    .into_response()
}

/// `POST /api/remotes/{id}/test` — test connectivity and authentication against a remote.
pub async fn test_remote(
    State(state): State<Arc<AppState>>,
    Path(remote_id): Path<String>,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let Some(remote) = cfg.remotes.iter().find(|r| r.id == remote_id).cloned() else {
        return api_error(StatusCode::NOT_FOUND, "remote not found");
    };
    match query_remote_models(&state.http, &remote, state.bound_port()).await {
        Ok(models) => Json(json!({ "ok": true, "modelCount": models.len() })).into_response(),
        Err(err) => Json(json!({ "ok": false, "error": err })).into_response(),
    }
}

/// `GET /api/native-models` — list native Antigravity models observed from catalog & traffic
/// along with their live resolved routing target (`Account` vs `Remote` + exact matched model).
pub async fn get_native_models(State(state): State<Arc<AppState>>) -> Response<Body> {
    let cfg = state.config_snapshot();
    let observed = state.traffic.native_models_snapshot();
    let mirror_active = is_remote_mirror_active(&cfg);
    let rows: Vec<Value> = observed
        .into_iter()
        .map(|item| {
            let decision = resolve_route(&cfg, &item.id, false);
            let has_exact_remote = has_exact_remote_model(&cfg, &item.id);
            let match_status = classify_native_match(&cfg, &item.id, &decision);
            let has_exact_rule = has_enabled_exact_rule(&cfg, &item.id);
            let hidden_in_picker =
                is_hidden_by_remote_mirror_prechecked(&cfg, &item.id, mirror_active);
            let (resolved_target, resolved_model, resolved_model_id, matched_rule) = match decision {
                RouteDecision::Account { matched_rule } => {
                    ("account", "google_account".to_owned(), None, matched_rule)
                }
                RouteDecision::Remote { chain, matched_rule } => {
                    let first = chain.first();
                    let label = first
                        .map(|c| format!("{}/{}", c.remote.id, c.model.upstream_model))
                        .unwrap_or_else(|| "remote".to_owned());
                    let model_id = first.map(|c| c.model.id.clone());
                    ("remote", label, model_id, matched_rule)
                }
            };
            json!({
                "id": item.id,
                "displayName": item.display_name,
                "category": item.category,
                "isBackground": is_background_model(&item.id) || item.category == "background",
                "hits": item.hits,
                "hasExactRemote": has_exact_remote,
                "hiddenInPicker": hidden_in_picker,
                "matchStatus": match_status,
                "hasExactRule": has_exact_rule,
                "resolvedTarget": resolved_target,
                "resolvedModel": resolved_model,
                "resolvedModelId": resolved_model_id,
                "matchedRule": matched_rule
            })
        })
        .collect();
    Json(json!({ "models": rows })).into_response()
}

/// `GET /api/traffic` — return aggregate counters and recent prompt-free request events.
pub async fn get_traffic(State(state): State<Arc<AppState>>) -> Response<Body> {
    let (stats, events) = state.traffic.snapshot();
    Json(json!({ "stats": stats, "events": events })).into_response()
}

/// `DELETE /api/traffic` — clear recent traffic rows.
pub async fn clear_traffic(State(state): State<Arc<AppState>>) -> Response<Body> {
    state.traffic.clear();
    Json(json!({ "ok": true })).into_response()
}

/// Query params for `GET /api/logs`.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsQuery {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub since_id: Option<u64>,
}

/// `GET /api/logs` — return captured `agy-bridge` and `Antigravity` console log lines.
pub async fn get_logs(
    State(state): State<Arc<AppState>>,
    Query(query): Query<LogsQuery>,
) -> Response<Body> {
    let entries = state
        .logs
        .snapshot_since(query.source.as_deref(), query.since_id);
    Json(json!({ "entries": entries })).into_response()
}

/// `DELETE /api/logs` — clear captured runtime logs.
pub async fn clear_logs(State(state): State<Arc<AppState>>) -> Response<Body> {
    state.logs.clear();
    Json(json!({ "ok": true })).into_response()
}

/// `GET /api/update` — return cached auto-update status.
pub async fn get_update_status(State(state): State<Arc<AppState>>) -> Response<Body> {
    Json(state.updater.snapshot()).into_response()
}

/// `POST /api/update/check` — query GitHub Releases immediately for a newer version.
pub async fn check_update(State(state): State<Arc<AppState>>) -> Response<Body> {
    let status = state.updater.check_now(&state.http).await;
    Json(status).into_response()
}

/// `POST /api/update/install` — download and run the silent installer, then shut down for upgrade.
pub async fn install_update(State(state): State<Arc<AppState>>) -> Response<Body> {
    match state.updater.install_latest(&state).await {
        Ok(status) => Json(json!({ "ok": true, "status": status })).into_response(),
        Err(err) => {
            let lower = err.to_ascii_lowercase();
            let status = if lower.contains("github")
                || lower.contains("http ")
                || lower.contains("download")
                || lower.contains("sha256")
                || lower.contains("checksum")
                || lower.contains("redirect")
                || lower.contains("manifest")
                || lower.contains("timed out")
            {
                StatusCode::BAD_GATEWAY
            } else {
                StatusCode::INTERNAL_SERVER_ERROR
            };
            api_error(status, &err)
        }
    }
}

/// `GET /api/antigravity` — inspect local Antigravity Desktop install and live hook telemetry.
pub async fn get_antigravity(State(state): State<Arc<AppState>>) -> Response<Body> {
    let cfg = state.config_snapshot();
    let live = state.live_antigravity_snapshot();
    let explicit_res = cfg.antigravity_resources.clone();
    let proxy_url = state.proxy_url();
    let live_running = live.running;
    let mut status = match tokio::task::spawn_blocking(move || {
        if live_running {
            detect_status_without_log(explicit_res.as_deref(), &proxy_url)
        } else {
            detect_status(explicit_res.as_deref(), &proxy_url)
        }
    })
    .await
    {
        Ok(s) => s,
        Err(err) => {
            return api_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                &format!("antigravity status task failed: {err}"),
            );
        }
    };

    status.running = live.running;
    status.pid = live.pid;
    status.hook_state = live.hook_state;
    status.cdp_port = live.cdp_port;
    status.cdp_active = live.cdp_active;
    status.cdp_targets = live.cdp_targets;
    status.auto_hook = cfg.auto_hook_antigravity;
    if live.running {
        status.proxy_connected = live.proxy_connected;
        if live.detected_log_route.is_some() {
            status.detected_log_route = live.detected_log_route;
        }
    }
    Json(status).into_response()
}

/// `POST /api/antigravity/launch` — launch Antigravity Desktop with 0-patch proxy env vars and CDP.
pub async fn launch_antigravity(State(state): State<Arc<AppState>>) -> Response<Body> {
    let launch_state = Arc::clone(&state);
    match tokio::task::spawn_blocking(move || launch_state.launch_antigravity_app()).await {
        Ok(Ok(exe)) => {
            let live = state.live_antigravity_snapshot();
            Json(json!({
                "ok": true,
                "executable": exe,
                "cdpActive": live.cdp_active,
                "cdpPort": live.cdp_port,
                "hookState": live.hook_state,
            }))
            .into_response()
        }
        Ok(Err(err)) => api_error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("launch task failed: {err}")),
    }
}

/// `POST /api/antigravity/wsl/mirrored` — write `networkingMode=mirrored` to `%USERPROFILE%\.wslconfig`
/// and shut down WSL so WSL2 distros can reach `agy-bridge` on `127.0.0.1`.
pub async fn enable_wsl_mirrored(State(state): State<Arc<AppState>>) -> Response<Body> {
    match tokio::task::spawn_blocking(|| {
        let res = crate::antigravity::enable_wsl_mirrored(true)?;
        let wsl = crate::antigravity::detect_wsl_status();
        Ok::<_, crate::error::BridgeError>((res, wsl))
    })
    .await
    {
        Ok(Ok((res, wsl))) => {
            state.logs.push(
                "bridge",
                "INFO",
                &format!(
                    "WSL2 mirrored mode configured at {} (already_enabled={}, wsl_shutdown={})",
                    res.path, res.already_enabled, res.wsl_shutdown_ran
                ),
            );
            Json(json!({
                "ok": true,
                "path": res.path,
                "alreadyEnabled": res.already_enabled,
                "wslShutdownRan": res.wsl_shutdown_ran,
                "wsl": wsl,
            }))
            .into_response()
        }
        Ok(Err(err)) => api_error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(err) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("wsl mirrored task failed: {err}"),
        ),
    }
}

/// `GET /api/ssh/hosts` — list SSH hosts discovered from Antigravity recent hosts and `~/.ssh/config`.
pub async fn list_ssh_hosts(State(state): State<Arc<AppState>>) -> Response<Body> {
    let cfg = state.config_snapshot();
    match tokio::task::spawn_blocking(move || crate::remote_ssh::list_ssh_hosts(&cfg)).await {
        Ok(list) => Json(list).into_response(),
        Err(err) => api_error(
            StatusCode::INTERNAL_SERVER_ERROR,
            &format!("failed listing SSH hosts: {err}"),
        ),
    }
}

/// `POST /api/ssh/probe` — inspect a remote Linux SSH host over OpenSSH.
pub async fn probe_ssh_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SshHostPayload>,
) -> Response<Body> {
    let port = payload
        .port
        .filter(|&p| p > 0)
        .unwrap_or_else(|| state.config_snapshot().server.port);
    let probe = crate::remote_ssh::probe_ssh_host(&payload.host, port).await;
    Json(probe).into_response()
}

/// `POST /api/ssh/install` — install Linux `agy-bridge`, sync config, start daemon, and hook env on a remote SSH host.
pub async fn install_ssh_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SshHostPayload>,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let port = payload.port.filter(|&p| p > 0).unwrap_or(cfg.server.port);
    match crate::remote_ssh::install_ssh_host(
        &state.http,
        state.data_dir(),
        &cfg,
        &payload.host,
        port,
        payload.restart_ls,
    )
    .await
    {
        Ok(res) => {
            state.logs.push(
                "bridge",
                "INFO",
                &format!(
                    "installed remote agy-bridge on SSH host '{}' (port={}, source={})",
                    res.host,
                    res.port,
                    res.binary_source.as_deref().unwrap_or("unknown")
                ),
            );
            Json(res).into_response()
        }
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err),
    }
}

/// `POST /api/ssh/sync` — push latest local config to an installed remote SSH host and restart remote `agy-bridge`.
pub async fn sync_ssh_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SshHostPayload>,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let port = payload.port.filter(|&p| p > 0).unwrap_or(cfg.server.port);
    match crate::remote_ssh::sync_ssh_host_config(&cfg, &payload.host, port, payload.restart_ls)
        .await
    {
        Ok(res) => {
            state.logs.push(
                "bridge",
                "INFO",
                &format!(
                    "synced config to remote SSH host '{}' (port={})",
                    res.host, res.port
                ),
            );
            Json(res).into_response()
        }
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err),
    }
}

/// `POST /api/ssh/uninstall` — stop remote `agy-bridge`, remove env hooks, and delete binary on a remote SSH host.
pub async fn uninstall_ssh_host(
    State(state): State<Arc<AppState>>,
    Json(payload): Json<SshHostPayload>,
) -> Response<Body> {
    let port = payload
        .port
        .filter(|&p| p > 0)
        .unwrap_or_else(|| state.config_snapshot().server.port);
    match crate::remote_ssh::uninstall_ssh_host(&payload.host, port).await {
        Ok(probe) => {
            state.logs.push(
                "bridge",
                "INFO",
                &format!("uninstalled remote agy-bridge on SSH host '{}'", probe.host),
            );
            Json(json!({ "ok": true, "probe": probe })).into_response()
        }
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err),
    }
}

fn content_type_header(headers: &HeaderMap) -> &str {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// `POST /api/wallpaper` — upload an Antigravity custom background image/video (`<= 50 MiB`).
pub async fn upload_wallpaper(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response<Body> {
    let dir = state.data_dir().to_path_buf();
    let ct = content_type_header(&headers).to_owned();
    let filename = match tokio::task::spawn_blocking(move || {
        wallpaper::save_wallpaper_bytes(&dir, &ct, &body)
    })
    .await
    {
        Ok(Ok(name)) => name,
        Ok(Err(err)) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &err.to_string()),
    };

    let saved_name = filename.clone();
    if let Err(err) = state
        .mutate_config_async(move |cfg| {
            cfg.wallpaper.filename = Some(filename);
            cfg.wallpaper.enabled = true;
            Ok((true, ()))
        })
        .await
    {
        let cleanup_dir = state.data_dir().to_path_buf();
        let _ = tokio::task::spawn_blocking(move || {
            wallpaper::delete_wallpaper_file(&cleanup_dir, Some(&saved_name));
        })
        .await;
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    state.bump_wallpaper_file_rev();
    Json(state.config_snapshot().redacted()).into_response()
}

/// `POST /api/mascot` — upload an Antigravity chat composer mascot sprite/animation/video (`<= 50 MiB`).
pub async fn upload_mascot(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response<Body> {
    let dir = state.data_dir().to_path_buf();
    let ct = content_type_header(&headers).to_owned();
    let filename = match tokio::task::spawn_blocking(move || {
        wallpaper::save_mascot_bytes(&dir, &ct, &body)
    })
    .await
    {
        Ok(Ok(name)) => name,
        Ok(Err(err)) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(err) => return api_error(StatusCode::INTERNAL_SERVER_ERROR, &err.to_string()),
    };

    let saved_name = filename.clone();
    if let Err(err) = state
        .mutate_config_async(move |cfg| {
            cfg.chat_effects.mascot_filename = Some(filename);
            cfg.chat_effects.mascot_enabled = true;
            Ok((true, ()))
        })
        .await
    {
        let cleanup_dir = state.data_dir().to_path_buf();
        let _ = tokio::task::spawn_blocking(move || {
            wallpaper::delete_mascot_file(&cleanup_dir, Some(&saved_name));
        })
        .await;
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    state.bump_mascot_file_rev();
    Json(state.config_snapshot().redacted()).into_response()
}

/// `DELETE /api/mascot` — remove the stored chat mascot and disable the overlay.
pub async fn delete_mascot(State(state): State<Arc<AppState>>) -> Response<Body> {
    let old_file = match state
        .mutate_config_async(|cfg| {
            let old = cfg.chat_effects.mascot_filename.take();
            cfg.chat_effects.mascot_enabled = false;
            Ok((true, old))
        })
        .await
    {
        Ok(old) => old,
        Err(err) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    let dir = state.data_dir().to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        wallpaper::delete_mascot_file(&dir, old_file.as_deref());
    })
    .await;
    state.bump_mascot_file_rev();
    Json(state.config_snapshot().redacted()).into_response()
}

/// Query params for `POST /api/wallpaper/blur?px=...`.
#[derive(Debug, Deserialize)]
pub struct WallpaperBlurQuery {
    pub px: u8,
}

/// `POST /api/wallpaper/blur?px=...` — save a pre-rendered blurred copy of the active static image.
pub async fn upload_blurred_wallpaper(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WallpaperBlurQuery>,
    headers: HeaderMap,
    body: Bytes,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let is_static = cfg
        .wallpaper
        .filename
        .as_deref()
        .is_some_and(wallpaper::is_static_image_filename);
    if !is_static {
        return api_error(
            StatusCode::BAD_REQUEST,
            "pre-rendered blur only applies to static image wallpapers",
        );
    }
    let dir = state.data_dir().to_path_buf();
    let ct = content_type_header(&headers).to_owned();
    let px = query.px;
    match tokio::task::spawn_blocking(move || {
        wallpaper::save_blurred_wallpaper_bytes(&dir, px, &ct, &body)
    })
    .await
    {
        Ok(Ok(filename)) => {
            state.bump_wallpaper_rev();
            Json(json!({ "ok": true, "filename": filename })).into_response()
        }
        Ok(Err(err)) => api_error(StatusCode::BAD_REQUEST, &err.to_string()),
        Err(err) => api_error(StatusCode::INTERNAL_SERVER_ERROR, &err.to_string()),
    }
}

/// `DELETE /api/wallpaper` — remove the stored background image/video and disable the overlay.
pub async fn delete_wallpaper(State(state): State<Arc<AppState>>) -> Response<Body> {
    let old_file = match state
        .mutate_config_async(|cfg| {
            let old = cfg.wallpaper.filename.take();
            cfg.wallpaper.enabled = false;
            Ok((true, old))
        })
        .await
    {
        Ok(old) => old,
        Err(err) => return api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    };
    let dir = state.data_dir().to_path_buf();
    let _ = tokio::task::spawn_blocking(move || {
        wallpaper::delete_wallpaper_file(&dir, old_file.as_deref());
    })
    .await;
    state.bump_wallpaper_file_rev();
    Json(state.config_snapshot().redacted()).into_response()
}

/// Query params for loopback `/wallpaper-media?k=...&kind=...`.
#[derive(Debug, Deserialize)]
pub struct WallpaperMediaQuery {
    pub k: String,
    #[serde(default)]
    pub kind: Option<String>,
}

const MEDIA_STREAM_CHUNK: usize = 64 * 1024;

fn parse_byte_range(headers: &HeaderMap, total_len: u64) -> Option<std::result::Result<(u64, u64), ()>> {
    let raw = headers.get(header::RANGE)?.to_str().ok()?.trim();
    let spec = raw.strip_prefix("bytes=")?;
    if spec.contains(',') {
        return None;
    }
    let (start_str, end_str) = spec.split_once('-')?;
    if total_len == 0 {
        return Some(Err(()));
    }
    if start_str.is_empty() {
        let suffix: u64 = end_str.trim().parse().ok()?;
        if suffix == 0 {
            return Some(Err(()));
        }
        let start = total_len.saturating_sub(suffix);
        return Some(Ok((start, total_len - 1)));
    }
    let start: u64 = start_str.trim().parse().ok()?;
    if start >= total_len {
        return Some(Err(()));
    }
    let end = if end_str.trim().is_empty() {
        total_len - 1
    } else {
        let parsed_end: u64 = end_str.trim().parse().ok()?;
        if parsed_end < start {
            return Some(Err(()));
        }
        parsed_end.min(total_len - 1)
    };
    Some(Ok((start, end)))
}

async fn open_file_range_stream(path: PathBuf, start: u64, len: u64) -> std::io::Result<Body> {
    let mut file = tokio::fs::File::open(&path).await?;
    if start > 0 {
        file.seek(SeekFrom::Start(start)).await?;
    }
    let body_stream = stream::unfold((file, len), |(mut file, remaining)| async move {
        if remaining == 0 {
            return None;
        }
        let to_read = usize::try_from(remaining.min(MEDIA_STREAM_CHUNK as u64))
            .unwrap_or(MEDIA_STREAM_CHUNK);
        let mut buf = vec![0_u8; to_read];
        match file.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                let next_rem = remaining.saturating_sub(n as u64);
                Some((Ok::<Bytes, std::io::Error>(Bytes::from(buf)), (file, next_rem)))
            }
            Err(err) => Some((Err(err), (file, 0))),
        }
    });
    Ok(Body::from_stream(body_stream))
}

async fn serve_file_with_range(
    path: PathBuf,
    mime: &'static str,
    headers: &HeaderMap,
    allow_cors: bool,
    cache_control: &'static str,
) -> Response<Body> {
    let Ok(meta) = tokio::fs::metadata(&path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let total = meta.len();
    let add_common = |mut builder: axum::http::response::Builder| {
        builder = builder
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(header::CACHE_CONTROL, cache_control);
        if allow_cors {
            builder = builder.header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*");
        }
        builder
    };

    match parse_byte_range(headers, total) {
        Some(Ok((start, end))) => {
            let slice_len = end - start + 1;
            let Ok(body) = open_file_range_stream(path, start, slice_len).await else {
                return StatusCode::NOT_FOUND.into_response();
            };
            let content_range = format!("bytes {start}-{end}/{total}");
            add_common(
                Response::builder()
                    .status(StatusCode::PARTIAL_CONTENT)
                    .header(header::CONTENT_RANGE, content_range)
                    .header(header::CONTENT_LENGTH, slice_len.to_string()),
            )
            .body(body)
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
        Some(Err(())) => Response::builder()
            .status(StatusCode::RANGE_NOT_SATISFIABLE)
            .header(header::CONTENT_RANGE, format!("bytes */{total}"))
            .body(Body::empty())
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        None => {
            let Ok(body) = open_file_range_stream(path, 0, total).await else {
                return StatusCode::NOT_FOUND.into_response();
            };
            add_common(
                Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_LENGTH, total.to_string()),
            )
            .body(body)
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
        }
    }
}

fn configured_wallpaper_path(
    filename: Option<&str>,
    data_dir: &std::path::Path,
) -> Option<(PathBuf, &'static str)> {
    let name = filename?;
    let path = wallpaper::wallpaper_asset_path(data_dir, name)?;
    Some((path, wallpaper::mime_for_filename(name)))
}

fn configured_mascot_path(
    filename: Option<&str>,
    data_dir: &std::path::Path,
) -> Option<(PathBuf, &'static str)> {
    let name = filename?;
    let path = wallpaper::mascot_asset_path(data_dir, name)?;
    Some((path, wallpaper::mime_for_filename(name)))
}

/// `GET /api/wallpaper/image` — serve the saved wallpaper image/video for Web UI preview.
pub async fn get_wallpaper_image(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    let cfg = state.config_snapshot();
    let Some((path, mime)) = configured_wallpaper_path(cfg.wallpaper.filename.as_deref(), state.data_dir()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_file_with_range(path, mime, &headers, false, "no-store").await
}

/// `GET /api/mascot/image` — serve the saved mascot image/video for Web UI preview.
pub async fn get_mascot_image(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    let cfg = state.config_snapshot();
    let Some((path, mime)) = configured_mascot_path(cfg.chat_effects.mascot_filename.as_deref(), state.data_dir()) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_file_with_range(path, mime, &headers, false, "no-store").await
}

/// `GET /wallpaper-media?k=...&kind=...` — loopback Range-capable media endpoint for injected Antigravity media.
pub async fn serve_wallpaper_media(
    State(state): State<Arc<AppState>>,
    Query(query): Query<WallpaperMediaQuery>,
    headers: HeaderMap,
) -> Response<Body> {
    if !is_loopback_host(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if !constant_time_eq(&query.k, state.wallpaper_media_token()) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let cfg = state.config_snapshot();
    let resolved = if query.kind.as_deref() == Some("mascot") {
        configured_mascot_path(cfg.chat_effects.mascot_filename.as_deref(), state.data_dir())
    } else {
        configured_wallpaper_path(cfg.wallpaper.filename.as_deref(), state.data_dir())
    };
    let Some((path, mime)) = resolved else {
        return StatusCode::NOT_FOUND.into_response();
    };
    serve_file_with_range(path, mime, &headers, true, "private, max-age=3600").await
}

/// `GET /api/export` — export configuration JSON with all API keys stripped.
pub async fn export_config(State(state): State<Arc<AppState>>) -> Response<Body> {
    Json(state.config_snapshot().export_safe()).into_response()
}

async fn query_remote_models(
    client: &reqwest::Client,
    remote: &RemoteConfig,
    bound_port: u16,
) -> std::result::Result<Vec<DiscoveredModel>, String> {
    query_remote_models_with_timeout(client, remote, Duration::from_secs(15), bound_port).await
}

async fn query_remote_models_with_timeout(
    client: &reqwest::Client,
    remote: &RemoteConfig,
    timeout: Duration,
    bound_port: u16,
) -> std::result::Result<Vec<DiscoveredModel>, String> {
    let base = remote.base_url.trim().trim_end_matches('/');
    let list_url = if base.ends_with("/models") {
        base.to_owned()
    } else if base.ends_with("/v1beta") || base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1beta/models")
    };

    if crate::proxy::is_self_loop_url(&list_url, bound_port) {
        return Err("refused proxy self-loop targeting agy-bridge's own listening port".to_owned());
    }

    let req = crate::proxy::apply_remote_headers(client.get(&list_url).timeout(timeout), remote, None);

    let resp = req
        .send()
        .await
        .map_err(|e| format!("request failed: {}", e.without_url()))?;
    let status = resp.status();
    let raw = crate::proxy::read_bounded_bytes(resp, crate::proxy::MAX_JSON_BODY)
        .await
        .map_err(|e| format!("response read failed (HTTP {}): {e}", status.as_u16()))?;
    if !status.is_success() {
        let msg = serde_json::from_slice::<Value>(&raw)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
            })
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| "upstream rejected request".to_owned());
        return Err(format!("HTTP {}: {msg}", status.as_u16()));
    }
    let body: Value = serde_json::from_slice(&raw)
        .map_err(|e| format!("invalid json (HTTP {}): {e}", status.as_u16()))?;

    Ok(parse_discovered_models(&body))
}

fn parse_discovered_thinking_levels(item: &Value) -> Vec<String> {
    const LEVEL_PTRS: &[&str] = &[
        "/supportedThinkingLevels",
        "/supported_thinking_levels",
        "/thinkingLevels",
        "/thinking_levels",
        "/thinking/levels",
        "/supported_reasoning_levels",
        "/reasoning_efforts",
    ];
    for ptr in LEVEL_PTRS {
        let Some(arr) = item.pointer(ptr).and_then(Value::as_array) else {
            continue;
        };
        let mut raw = Vec::with_capacity(arr.len());
        for elem in arr {
            if let Some(s) = elem.as_str() {
                raw.push(s);
            } else if let Some(s) = elem
                .get("thinkingSuffix")
                .or_else(|| elem.get("effort"))
                .or_else(|| elem.get("value"))
                .and_then(Value::as_str)
            {
                raw.push(s);
            }
        }
        let normalized = crate::config::normalize_thinking_levels(&raw);
        if !normalized.is_empty() {
            return normalized;
        }
    }
    Vec::new()
}

fn explicit_thinking_flag(item: &Value) -> Option<bool> {
    match item.get("thinking") {
        Some(Value::Bool(flag)) => Some(*flag),
        Some(Value::Object(map)) => {
            if let Some(flag) = map
                .get("enabled")
                .or_else(|| map.get("supported"))
                .and_then(Value::as_bool)
            {
                Some(flag)
            } else {
                Some(!map.is_empty())
            }
        }
        _ => item
            .get("supportsThinking")
            .or_else(|| item.get("supports_thinking"))
            .and_then(Value::as_bool),
    }
}

fn parse_discovered_thinking(item: &Value, levels: &[String]) -> Option<bool> {
    let explicit = explicit_thinking_flag(item);
    if explicit == Some(false) {
        return Some(false);
    }
    if !levels.is_empty() {
        return Some(true);
    }
    explicit
}

fn parse_discovered_non_text(item: &Value) -> bool {
    for ptr in ["/supportedOutputModalities", "/architecture/output_modalities"] {
        if let Some(mods) = item.pointer(ptr).and_then(Value::as_array)
            && !mods.is_empty()
            && !mods
                .iter()
                .filter_map(Value::as_str)
                .any(|s| s.eq_ignore_ascii_case("text"))
        {
            return true;
        }
    }
    if let Some(methods) = item
        .pointer("/supportedGenerationMethods")
        .or_else(|| item.pointer("/supported_generation_methods"))
        .and_then(Value::as_array)
        && !methods.is_empty()
        && !methods.iter().filter_map(Value::as_str).any(|s| {
            s.eq_ignore_ascii_case("generateContent")
                || s.eq_ignore_ascii_case("streamGenerateContent")
        })
    {
        return true;
    }
    false
}

fn parse_discovered_images(item: &Value) -> Option<bool> {
    for ptr in ["/supportedInputModalities", "/architecture/input_modalities"] {
        if let Some(mods) = item.pointer(ptr).and_then(Value::as_array)
            && !mods.is_empty()
        {
            return Some(
                mods.iter()
                    .filter_map(Value::as_str)
                    .any(|s| s.eq_ignore_ascii_case("image")),
            );
        }
    }
    item.get("supportsImages")
        .or_else(|| item.get("supports_images"))
        .and_then(Value::as_bool)
}

fn parse_token_limit(item: &Value, pointers: &[&str], min: u32, max: u32) -> Option<u32> {
    for ptr in pointers {
        let Some(val) = item.pointer(ptr) else {
            continue;
        };
        let raw = val
            .as_u64()
            .or_else(|| val.as_str().and_then(|s| s.trim().parse::<u64>().ok()));
        if let Some(n) = raw.and_then(|v| u32::try_from(v).ok())
            && (min..=max).contains(&n)
        {
            return Some(n);
        }
    }
    None
}

fn parse_discovered_context_window(item: &Value) -> Option<u32> {
    const CONTEXT_PTRS: &[&str] = &[
        "/inputTokenLimit",
        "/input_token_limit",
        "/contextWindow",
        "/context_window",
        "/contextLength",
        "/context_length",
        "/maxContextLength",
        "/max_context_length",
        "/max_model_len",
        "/maxInputTokens",
        "/max_input_tokens",
        "/top_provider/context_length",
        "/limits/context",
        "/meta/context_length",
    ];
    parse_token_limit(item, CONTEXT_PTRS, MIN_CONTEXT_WINDOW, MAX_CONTEXT_WINDOW)
}

fn parse_discovered_max_output(item: &Value) -> Option<u32> {
    const OUTPUT_PTRS: &[&str] = &[
        "/outputTokenLimit",
        "/output_token_limit",
        "/maxOutputTokens",
        "/max_output_tokens",
        "/maxCompletionTokens",
        "/max_completion_tokens",
        "/top_provider/max_completion_tokens",
        "/limits/output",
    ];
    parse_token_limit(item, OUTPUT_PTRS, MIN_MAX_OUTPUT_TOKENS, MAX_MAX_OUTPUT_TOKENS)
}

fn parse_discovered_models(body: &Value) -> Vec<DiscoveredModel> {
    let mut out = Vec::new();
    if let Some(arr) = body.get("models").and_then(Value::as_array) {
        for item in arr {
            if let Some(raw_name) = item.get("name").and_then(Value::as_str) {
                let id = crate::routing::strip_models_prefix(raw_name).to_owned();
                if id.is_empty() {
                    continue;
                }
                let display_name = item
                    .get("displayName")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&id)
                    .to_owned();
                let context_window = parse_discovered_context_window(item);
                let max_output_tokens = parse_discovered_max_output(item);
                let supports_images = parse_discovered_images(item);
                let mut thinking_levels = parse_discovered_thinking_levels(item);
                let supports_thinking = parse_discovered_thinking(item, &thinking_levels);
                if supports_thinking == Some(false) {
                    thinking_levels.clear();
                }
                out.push(DiscoveredModel {
                    id,
                    display_name,
                    context_window,
                    max_output_tokens,
                    supports_images,
                    supports_thinking,
                    thinking_levels,
                    non_text_metadata: parse_discovered_non_text(item),
                });
            }
        }
    } else if let Some(arr) = body.get("data").and_then(Value::as_array) {
        for item in arr {
            if let Some(raw_id) = item.get("id").and_then(Value::as_str) {
                let id = crate::routing::strip_models_prefix(raw_id).to_owned();
                if id.is_empty() {
                    continue;
                }
                let display_name = item
                    .get("displayName")
                    .or_else(|| item.get("display_name"))
                    .or_else(|| item.get("name"))
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&id)
                    .to_owned();
                let mut thinking_levels = parse_discovered_thinking_levels(item);
                let supports_thinking = parse_discovered_thinking(item, &thinking_levels);
                if supports_thinking == Some(false) {
                    thinking_levels.clear();
                }
                out.push(DiscoveredModel {
                    id,
                    display_name,
                    context_window: parse_discovered_context_window(item),
                    max_output_tokens: parse_discovered_max_output(item),
                    supports_images: parse_discovered_images(item),
                    supports_thinking,
                    thinking_levels,
                    non_text_metadata: parse_discovered_non_text(item),
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

fn verify_control_plane(
    state: &AppState,
    method: &axum::http::Method,
    headers: &HeaderMap,
) -> Option<Response<Body>> {
    if !is_loopback_host(headers) {
        return Some(api_error(StatusCode::FORBIDDEN, "forbidden host"));
    }
    if let Some(origin_val) = headers.get(header::ORIGIN) {
        let Ok(origin) = origin_val.to_str() else {
            return Some(api_error(StatusCode::FORBIDDEN, "forbidden origin"));
        };
        let port = state.bound_port();
        let expected_v4 = format!("http://127.0.0.1:{port}");
        let expected_localhost = format!("http://localhost:{port}");
        let expected_v6 = format!("http://[::1]:{port}");
        if !origin.eq_ignore_ascii_case(&expected_v4)
            && !origin.eq_ignore_ascii_case(&expected_localhost)
            && !origin.eq_ignore_ascii_case(&expected_v6)
        {
            return Some(api_error(StatusCode::FORBIDDEN, "forbidden origin"));
        }
    }
    // Reject cross-site and cross-port loopback (same-site) browser fetches on mutating calls.
    if matches!(
        *method,
        axum::http::Method::POST
            | axum::http::Method::PUT
            | axum::http::Method::DELETE
            | axum::http::Method::PATCH
    ) && let Some(sfs_val) = headers.get("sec-fetch-site")
    {
        let Ok(sfs) = sfs_val.to_str() else {
            return Some(api_error(StatusCode::FORBIDDEN, "forbidden fetch site"));
        };
        let sfs = sfs.trim();
        if !sfs.eq_ignore_ascii_case("same-origin") && !sfs.eq_ignore_ascii_case("none") {
            return Some(api_error(StatusCode::FORBIDDEN, "forbidden fetch site"));
        }
    }
    if !state.require_auth() {
        return None;
    }
    let cookie_ok = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|raw| {
            raw.split(';').any(|part| {
                part.trim()
                    .strip_prefix(SESSION_COOKIE_PREFIX)
                    .is_some_and(|tok| state.verify_session(tok))
            })
        });
    if !cookie_ok {
        return Some(api_error(
            StatusCode::UNAUTHORIZED,
            "open config from system tray or relaunch agy-bridge to authenticate",
        ));
    }
    None
}

fn api_error(status: StatusCode, message: &str) -> Response<Body> {
    let mut resp = (status, Json(json!({ "error": message }))).into_response();
    apply_security_headers(resp.headers_mut(), false);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    fn discovered(id: &str, cw: Option<u32>) -> DiscoveredModel {
        DiscoveredModel {
            id: id.to_owned(),
            display_name: id.to_owned(),
            context_window: cw,
            max_output_tokens: Some(65_536),
            supports_images: Some(true),
            supports_thinking: Some(true),
            thinking_levels: Vec::new(),
            non_text_metadata: false,
        }
    }

    #[test]
    fn merge_discovered_disables_stale_models_and_auto_recovers_without_overriding_user_disables() {
        let mut cfg = BridgeConfig {
            models: vec![
                CustomModelConfig {
                    id: "cpa/kept".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "kept".to_owned(),
                    display_name: "My Custom Display".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: false,
                    effort_group: None,
                    native_roles: vec![crate::config::NativeRole::Orchestrator],
                    fallback_models: vec!["cpa/other".to_owned()],
                    context_window: 100_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
                    id: "cpa/removed".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "removed".to_owned(),
                    display_name: "Removed Model".to_owned(),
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
                    id: "cpa/user-off".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "user-off".to_owned(),
                    display_name: "User Disabled".to_owned(),
                    enabled: false,
                    disabled_reason: Some(ModelDisableReason::User),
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
                    id: "cpa/legacy-off".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "legacy-off".to_owned(),
                    display_name: "Legacy Auto-Disabled".to_owned(),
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
                },
            ],
            ..BridgeConfig::default()
        };

        let s1 = merge_discovered_models(
            &mut cfg,
            "cpa",
            &[
                discovered("kept", Some(500_000)),
                discovered("fresh", None),
                discovered("gpt-image-2.6", None),
                discovered("user-off", None),
                discovered("legacy-off", None),
            ],
            false,
        );
        assert_eq!(
            s1,
            SyncMergeStats {
                added: 2,
                reenabled: 0,
                updated: 1,
                disabled: 1,
            }
        );
        assert_eq!(cfg.models[0].display_name, "My Custom Display");
        assert!(!cfg.models[0].show_in_picker);
        assert_eq!(cfg.models[0].context_window, 500_000);
        assert_eq!(cfg.models[0].native_roles, vec![crate::config::NativeRole::Orchestrator]);
        assert!(!cfg.models[1].enabled);
        assert_eq!(cfg.models[1].disabled_reason, Some(ModelDisableReason::Sync));
        assert!(!cfg.models[2].enabled);
        assert_eq!(cfg.models[2].disabled_reason, Some(ModelDisableReason::User));
        // Background auto-sync leaves legacy disabled_reason=None models untouched.
        assert!(!cfg.models[3].enabled);
        assert!(cfg.models[4].enabled);
        assert!(cfg.models[4].show_in_picker);
        assert!(cfg.models[5].enabled);
        assert!(!cfg.models[5].show_in_picker);

        // When the transiently dropped model returns, background auto-sync re-enables it
        // while still respecting explicit user disables.
        let s2 = merge_discovered_models(
            &mut cfg,
            "cpa",
            &[
                discovered("kept", Some(500_000)),
                discovered("removed", None),
                discovered("fresh", None),
                discovered("gpt-image-2.6", None),
                discovered("user-off", None),
                discovered("legacy-off", None),
            ],
            false,
        );
        assert_eq!(
            s2,
            SyncMergeStats {
                added: 0,
                reenabled: 1,
                updated: 0,
                disabled: 0,
            }
        );
        assert!(cfg.models[1].enabled);
        assert_eq!(cfg.models[1].disabled_reason, None);
        assert!(!cfg.models[2].enabled);
        assert!(!cfg.models[3].enabled);

        // Manual Sync Models heals legacy disabled_reason=None models returned by remote,
        // while continuing to respect explicit user disables.
        let s3 = merge_discovered_models(
            &mut cfg,
            "cpa",
            &[
                discovered("kept", Some(500_000)),
                discovered("removed", None),
                discovered("fresh", None),
                discovered("gpt-image-2.6", None),
                discovered("user-off", None),
                discovered("legacy-off", None),
            ],
            true,
        );
        assert_eq!(
            s3,
            SyncMergeStats {
                added: 0,
                reenabled: 1,
                updated: 0,
                disabled: 0,
            }
        );
        assert!(cfg.models[3].enabled);
        assert_eq!(cfg.models[3].disabled_reason, None);
        assert!(!cfg.models[2].enabled);
        assert_eq!(cfg.models[2].disabled_reason, Some(ModelDisableReason::User));

        // Empty batch must not wipe models on transient remote errors.
        let s4 = merge_discovered_models(&mut cfg, "cpa", &[], false);
        assert_eq!(s4, SyncMergeStats::default());
        assert!(cfg.models[0].enabled);
        assert!(cfg.models[1].enabled);
        assert!(cfg.models[3].enabled);
        assert!(cfg.models[4].enabled);
        assert!(cfg.models[5].enabled);
    }

    #[test]
    fn reconcile_model_disable_reasons_tracks_user_toggles_and_preserves_sync_reason() {
        let existing = BridgeConfig {
            models: vec![
                CustomModelConfig {
                    id: "cpa/a".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "a".to_owned(),
                    display_name: "A".to_owned(),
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
                    id: "cpa/b".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "b".to_owned(),
                    display_name: "B".to_owned(),
                    enabled: false,
                    disabled_reason: Some(ModelDisableReason::Sync),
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
                    id: "cpa/c".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "c".to_owned(),
                    display_name: "C".to_owned(),
                    enabled: false,
                    disabled_reason: Some(ModelDisableReason::Sync),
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
            ],
            ..BridgeConfig::default()
        };

        let mut incoming = existing.clone();
        // User turns off A without explicitly sending disabledReason
        incoming.models[0].enabled = false;
        incoming.models[0].disabled_reason = None;
        // User leaves B untouched (stale client omits disabledReason)
        incoming.models[1].disabled_reason = None;
        // User turns C back on
        incoming.models[2].enabled = true;

        reconcile_model_disable_reasons(&mut incoming, &existing);

        assert_eq!(incoming.models[0].disabled_reason, Some(ModelDisableReason::User));
        assert_eq!(incoming.models[1].disabled_reason, Some(ModelDisableReason::Sync));
        assert_eq!(incoming.models[2].disabled_reason, None);
    }

    #[tokio::test]
    async fn serve_file_with_range_supports_full_and_partial_requests() {
        let dir = tempfile::tempdir().expect("tempdir");
        let file_path = dir.path().join("sample.mp4");
        tokio::fs::write(&file_path, b"0123456789abcdef")
            .await
            .expect("write sample");

        let full = serve_file_with_range(
            file_path.clone(),
            "video/mp4",
            &HeaderMap::new(),
            true,
            "private, max-age=3600",
        )
        .await;
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN], "*");
        assert_eq!(full.headers()[header::ACCEPT_RANGES], "bytes");
        assert_eq!(full.headers()[header::CACHE_CONTROL], "private, max-age=3600");
        let full_body = axum::body::to_bytes(full.into_body(), 1024).await.expect("body");
        assert_eq!(full_body.as_ref(), b"0123456789abcdef");

        let mut hdrs = HeaderMap::new();
        hdrs.insert(header::RANGE, "bytes=4-7".parse().expect("range"));
        let partial = serve_file_with_range(
            file_path.clone(),
            "video/mp4",
            &hdrs,
            false,
            "no-store",
        )
        .await;
        assert_eq!(partial.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(partial.headers()[header::CONTENT_RANGE], "bytes 4-7/16");
        assert_eq!(partial.headers()[header::CACHE_CONTROL], "no-store");
        assert!(!partial.headers().contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
        let partial_body = axum::body::to_bytes(partial.into_body(), 1024).await.expect("body");
        assert_eq!(partial_body.as_ref(), b"4567");

        let mut oob_hdrs = HeaderMap::new();
        oob_hdrs.insert(header::RANGE, "bytes=99-120".parse().expect("range"));
        let oob = serve_file_with_range(
            file_path,
            "video/mp4",
            &oob_hdrs,
            true,
            "private, max-age=3600",
        )
        .await;
        assert_eq!(oob.status(), StatusCode::RANGE_NOT_SATISFIABLE);
        assert_eq!(oob.headers()[header::CONTENT_RANGE], "bytes */16");
        assert!(!oob.headers().contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    }

    #[test]
    fn parse_discovered_models_reads_boolean_and_object_thinking_metadata() {
        let body = json!({
            "models": [
                {
                    "name": "models/gemini-4-argon-high",
                    "displayName": "Gemini 4 Argon (High)",
                    "inputTokenLimit": 1048576,
                    "outputTokenLimit": 65536,
                    "supportedInputModalities": ["text", "image", "audio"],
                    "thinking": true
                },
                {
                    "name": "models/claude-sonnet-5-5-high",
                    "displayName": "Claude Sonnet 5.5 (High)",
                    "inputTokenLimit": 1000000,
                    "outputTokenLimit": 128000,
                    "supportedInputModalities": ["text", "image"],
                    "thinking": { "min": 1024, "max": 64000, "levels": ["low", "medium", "high"] }
                },
                {
                    "name": "models/gemini-2.5-flash-lite",
                    "displayName": "Gemini 2.5 Flash Lite",
                    "inputTokenLimit": 1048576,
                    "outputTokenLimit": 8192,
                    "supportedInputModalities": ["text"],
                    "thinking": false
                }
            ]
        });

        let parsed = parse_discovered_models(&body);
        assert_eq!(parsed.len(), 3);

        let claude = parsed.iter().find(|m| m.id == "claude-sonnet-5-5-high").expect("claude");
        assert_eq!(claude.context_window, Some(1_000_000));
        assert_eq!(claude.max_output_tokens, Some(128_000));
        assert_eq!(claude.supports_images, Some(true));
        assert_eq!(claude.supports_thinking, Some(true));

        let lite = parsed.iter().find(|m| m.id == "gemini-2.5-flash-lite").expect("lite");
        assert_eq!(lite.supports_images, Some(false));
        assert_eq!(lite.supports_thinking, Some(false));

        let argon = parsed.iter().find(|m| m.id == "gemini-4-argon-high").expect("argon");
        assert_eq!(argon.supports_images, Some(true));
        assert_eq!(argon.supports_thinking, Some(true));
    }

    #[test]
    fn parse_discovered_models_extracts_openai_and_extended_token_limits() {
        let body = json!({
            "data": [
                {
                    "id": "anthropic/claude-opus-4-6",
                    "name": "Claude Opus 4.6",
                    "context_length": 1_000_000,
                    "top_provider": {
                        "context_length": 1_000_000,
                        "max_completion_tokens": 128_000
                    },
                    "architecture": {
                        "input_modalities": ["text", "image"]
                    }
                },
                {
                    "id": "vllm-qwen-coder",
                    "max_model_len": 262_144,
                    "max_output_tokens": 32_768
                },
                {
                    "id": "proxy-custom",
                    "context_window": "500000",
                    "limits": { "output": 16_384 },
                    "supports_thinking": true
                },
                {
                    "id": "bogus-zero",
                    "context_window": 0,
                    "max_output_tokens": 10
                }
            ]
        });

        let parsed = parse_discovered_models(&body);
        assert_eq!(parsed.len(), 4);

        let opus = parsed
            .iter()
            .find(|m| m.id == "anthropic/claude-opus-4-6")
            .expect("opus");
        assert_eq!(opus.display_name, "Claude Opus 4.6");
        assert_eq!(opus.context_window, Some(1_000_000));
        assert_eq!(opus.max_output_tokens, Some(128_000));
        assert_eq!(opus.supports_images, Some(true));

        let qwen = parsed.iter().find(|m| m.id == "vllm-qwen-coder").expect("qwen");
        assert_eq!(qwen.context_window, Some(262_144));
        assert_eq!(qwen.max_output_tokens, Some(32_768));

        let custom = parsed.iter().find(|m| m.id == "proxy-custom").expect("custom");
        assert_eq!(custom.context_window, Some(500_000));
        assert_eq!(custom.max_output_tokens, Some(16_384));
        assert_eq!(custom.supports_thinking, Some(true));

        let bogus = parsed.iter().find(|m| m.id == "bogus-zero").expect("bogus");
        assert_eq!(bogus.context_window, None);
        assert_eq!(bogus.max_output_tokens, None);
    }

    #[test]
    fn custom_token_limits_survive_sync_and_reconcile_tracks_manual_edits() {
        let mut existing = BridgeConfig {
            models: vec![CustomModelConfig {
                id: "cpa/m1".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "m1".to_owned(),
                display_name: "M1".to_owned(),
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
            }],
            ..BridgeConfig::default()
        };

        // Explicit user edit via Web UI sets custom_token_limits=true -> preserved through sync.
        let mut incoming = existing.clone();
        incoming.models[0].context_window = 500_000;
        incoming.models[0].max_output_tokens = 32_768;
        incoming.models[0].custom_token_limits = true;
        reconcile_model_disable_reasons(&mut incoming, &existing);
        assert!(incoming.models[0].custom_token_limits);

        // Subsequent remote sync with different limits must NOT overwrite user's custom limits.
        let stats = merge_discovered_models(&mut incoming, "cpa", &[discovered("m1", Some(200_000))], true);
        assert_eq!(stats.updated, 0);
        assert_eq!(incoming.models[0].context_window, 500_000);
        assert_eq!(incoming.models[0].max_output_tokens, 32_768);

        // Clearing custom_token_limits allows sync to update limits again, and a stale browser tab
        // saving unrelated settings with custom_token_limits=false does NOT re-lock it.
        existing = incoming.clone();
        incoming.models[0].custom_token_limits = false;
        reconcile_model_disable_reasons(&mut incoming, &existing);
        assert!(!incoming.models[0].custom_token_limits);
        let stats2 = merge_discovered_models(&mut incoming, "cpa", &[discovered("m1", Some(1_000_000))], true);
        assert_eq!(stats2.updated, 1);
        assert_eq!(incoming.models[0].context_window, 1_000_000);
        assert_eq!(incoming.models[0].max_output_tokens, 65_536);

        let mut stale_tab = incoming.clone();
        stale_tab.models[0].context_window = 200_000;
        stale_tab.models[0].custom_token_limits = false;
        reconcile_model_disable_reasons(&mut stale_tab, &incoming);
        assert!(!stale_tab.models[0].custom_token_limits);
    }

    #[test]
    fn parses_and_syncs_thinking_levels_metadata_from_cpa_plugin() {
        let body = json!({
            "models": [
                {
                    "name": "models/gpt-6.3-astra",
                    "displayName": "GPT 6.3 Astra",
                    "inputTokenLimit": 400_000,
                    "outputTokenLimit": 128_000,
                    "thinking": true,
                    "supportedThinkingLevels": ["max", "low", "xhigh", "medium", "high", "ultra"]
                },
                {
                    "name": "models/plain-no-levels",
                    "displayName": "Plain Model",
                    "inputTokenLimit": 200_000,
                    "thinking": false
                },
                {
                    "name": "models/single-level",
                    "displayName": "Single Level",
                    "supportedThinkingLevels": ["high"]
                }
            ]
        });

        let discovered_list = parse_discovered_models(&body);
        assert_eq!(discovered_list.len(), 3);

        let astra = discovered_list
            .iter()
            .find(|m| m.id == "gpt-6.3-astra")
            .expect("astra");
        assert_eq!(
            astra.thinking_levels,
            vec!["low", "medium", "high", "xhigh", "max"]
        );
        assert_eq!(astra.supports_thinking, Some(true));

        let plain = discovered_list
            .iter()
            .find(|m| m.id == "plain-no-levels")
            .expect("plain");
        assert!(plain.thinking_levels.is_empty());

        let mut cfg = BridgeConfig::default();
        let stats = merge_discovered_models(&mut cfg, "cpa", &discovered_list, false);
        assert_eq!(stats.added, 3);

        let cfg_astra = cfg.models.iter().find(|m| m.upstream_model == "gpt-6.3-astra").expect("cfg astra");
        assert_eq!(cfg_astra.thinking_levels, vec!["low", "medium", "high", "xhigh", "max"]);

        // Single-level metadata does not produce a multi-level picker.
        let cfg_single = cfg.models.iter().find(|m| m.upstream_model == "single-level").expect("cfg single");
        assert!(cfg_single.thinking_levels.is_empty());

        // If a subsequent sync drops supportedThinkingLevels, thinking_levels clears cleanly.
        let no_levels_body = json!({
            "models": [
                { "name": "models/gpt-6.3-astra", "displayName": "GPT 6.3 Astra", "inputTokenLimit": 400_000 }
            ]
        });
        let stats_clear = merge_discovered_models(&mut cfg, "cpa", &parse_discovered_models(&no_levels_body), false);
        assert_eq!(stats_clear.updated, 1);
        let cfg_astra_after = cfg.models.iter().find(|m| m.upstream_model == "gpt-6.3-astra").expect("cfg astra");
        assert!(cfg_astra_after.thinking_levels.is_empty());
    }

    #[test]
    fn constant_time_eq_checks_equality_and_length() {
        assert!(constant_time_eq("abc123", "abc123"));
        assert!(!constant_time_eq("abc123", "abc124"));
        assert!(!constant_time_eq("abc123", "abc1234"));
        assert!(constant_time_eq("", ""));
    }

    #[tokio::test]
    async fn control_plane_rejects_cross_port_sec_fetch_site() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");
        state.set_bound_port(24190);

        let mut hdrs = HeaderMap::new();
        hdrs.insert(header::HOST, "127.0.0.1:24190".parse().expect("host"));
        hdrs.insert("sec-fetch-site", "same-site".parse().expect("sfs"));
        let denied = verify_control_plane(&state, &axum::http::Method::POST, &hdrs);
        assert_eq!(denied.expect("should deny").status(), StatusCode::FORBIDDEN);

        hdrs.insert("sec-fetch-site", "same-origin".parse().expect("sfs"));
        assert!(verify_control_plane(&state, &axum::http::Method::POST, &hdrs).is_none());
    }

    #[tokio::test]
    async fn serve_ui_returns_404_for_missing_asset_with_extension_and_security_headers() {
        let mut hdrs = HeaderMap::new();
        hdrs.insert(header::HOST, "127.0.0.1:24190".parse().expect("host"));

        let missing = serve_ui(hdrs.clone(), Some(Path("missing.js".to_owned()))).await;
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
        assert_eq!(missing.headers()[header::X_CONTENT_TYPE_OPTIONS], "nosniff");

        let index = serve_ui(hdrs, Some(Path("settings".to_owned()))).await;
        assert_eq!(index.status(), StatusCode::OK);
        assert_eq!(index.headers()[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(index.headers()[header::REFERRER_POLICY], "no-referrer");
        assert_eq!(
            index.headers()[header::CONTENT_SECURITY_POLICY],
            "frame-ancestors 'none'"
        );
        assert_eq!(ui_asset_mime("a.woff2"), "font/woff2");
        assert_eq!(ui_asset_mime("a.webp"), "image/webp");
        assert_eq!(ui_asset_mime("a.png"), "image/png");
        assert_eq!(ui_asset_mime("a.json"), "application/json; charset=utf-8");
    }

    #[test]
    fn parse_discovered_models_honors_explicit_false_thinking_and_modalities() {
        let body = json!({
            "models": [
                {
                    "name": "models/fake-thinker",
                    "thinking": false,
                    "supportedThinkingLevels": ["low", "high"],
                    "supportedOutputModalities": ["image"],
                    "supportedGenerationMethods": ["predict"]
                },
                {
                    "name": "models/embed-only",
                    "supportedGenerationMethods": ["embedContent"]
                }
            ]
        });
        let parsed = parse_discovered_models(&body);
        let fake = parsed.iter().find(|m| m.id == "fake-thinker").expect("fake");
        assert_eq!(fake.supports_thinking, Some(false));
        assert!(fake.thinking_levels.is_empty());
        assert!(fake.non_text_metadata);

        let embed = parsed.iter().find(|m| m.id == "embed-only").expect("embed");
        assert!(embed.non_text_metadata);

        let mut cfg = BridgeConfig::default();
        merge_discovered_models(&mut cfg, "cpa", &parsed, false);
        assert!(!cfg.models.iter().find(|m| m.upstream_model == "fake-thinker").expect("fake").supports_thinking);
        assert!(!cfg.models.iter().find(|m| m.upstream_model == "fake-thinker").expect("fake").show_in_picker);
        assert!(!cfg.models.iter().find(|m| m.upstream_model == "embed-only").expect("embed").show_in_picker);
    }

    #[tokio::test]
    async fn query_remote_models_reports_http_error_on_non_json_500_body() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let app = axum::Router::new().route(
            "/v1beta/models",
            axum::routing::get(|| async {
                (StatusCode::INTERNAL_SERVER_ERROR, "<html>boom</html>")
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let remote = RemoteConfig {
            id: "r".to_owned(),
            name: "R".to_owned(),
            enabled: true,
            base_url: format!("http://127.0.0.1:{port}/v1beta"),
            auth_style: crate::config::AuthStyle::GoogApiKey,
            api_key: String::new(),
            custom_headers: std::collections::BTreeMap::new(),
        };
        let err = query_remote_models(&reqwest::Client::new(), &remote, 24190)
            .await
            .expect_err("should fail");
        assert!(err.starts_with("HTTP 500:"), "got: {err}");
    }
}
