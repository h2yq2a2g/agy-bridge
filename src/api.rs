//! Embedded Web UI serving and local control-plane JSON API (`/api/*`).

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, Response, StatusCode, header};
use axum::response::{IntoResponse, Redirect};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::AppState;
use crate::antigravity::{detect_status, launch_with_proxy_with_logs};
use crate::catalog::is_background_model;
use crate::config::{
    AuthStyle, BridgeConfig, ConfigStore, CustomModelConfig, MasterMode, RemoteConfig, RouteTarget,
};
use crate::proxy::is_loopback_host;
use crate::routing::{RouteDecision, resolve_route};

#[derive(RustEmbed)]
#[folder = "web/"]
struct WebAssets;

const SESSION_COOKIE: &str = "agy_bridge_session";

/// Query params for one-time `/auth?code=...` browser login.
#[derive(Debug, Deserialize)]
pub struct AuthQuery {
    pub code: String,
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

/// Discovered upstream model entry returned by `/api/remotes/{id}/fetch`.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoveredModel {
    pub id: String,
    pub display_name: String,
}

/// Lightweight health check endpoint (`GET /healthz`).
pub async fn healthz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    let cfg = state.config_snapshot();
    Json(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "port": cfg.server.port,
        "masterMode": cfg.master_mode
    }))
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
    let cookie = format!("{SESSION_COOKIE}={session_token}; HttpOnly; SameSite=Strict; Path=/");
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(header::SET_COOKIE, cookie)
        .header(header::LOCATION, "/ui/")
        .body(Body::empty())
        .unwrap_or_else(|_| Redirect::to("/ui/").into_response())
}

/// Redirect `/` to `/ui/`.
pub async fn root_redirect() -> Redirect {
    Redirect::to("/ui/")
}

/// Serve `/favicon.ico` directly from the embedded SVG icon so browser requests do not hit the proxy fallback.
pub async fn serve_favicon(headers: HeaderMap) -> Response<Body> {
    serve_ui(headers, Some(Path("icon.svg".to_owned()))).await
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
    let Some(file) = WebAssets::get(&asset_path).or_else(|| WebAssets::get("index.html")) else {
        return api_error(StatusCode::NOT_FOUND, "ui asset missing");
    };
    let mime = mime_guess::from_path(&asset_path).first_or_octet_stream();
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime.as_ref())
        .header(header::CACHE_CONTROL, "no-store")
        .body(Body::from(file.data.into_owned()))
        .unwrap_or_else(|_| api_error(StatusCode::INTERNAL_SERVER_ERROR, "asset response error"))
}

/// `GET /api/config` — return redacted config + current runtime status.
pub async fn get_config(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    Json(cfg.redacted()).into_response()
}

/// `PUT /api/config` — validate, encrypt secrets, persist atomically, and hot-reload in memory.
pub async fn put_config(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(mut incoming): Json<BridgeConfig>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let existing = state.config_snapshot();
    ConfigStore::merge_preserved_secrets(&mut incoming, &existing);
    if let Err(err) = state.update_config(incoming) {
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    let saved = state.config_snapshot();
    Json(saved.redacted()).into_response()
}

/// `POST /api/mode` — instant global `Account` ↔ `Remote` toggle.
pub async fn set_mode(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Json(payload): Json<ModePayload>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let mut cfg = state.config_snapshot();
    cfg.master_mode = payload.master_mode;
    if let Err(err) = state.update_config(cfg) {
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    Json(json!({ "masterMode": payload.master_mode })).into_response()
}

/// `POST /api/rules/{id}/target` — instant per-rule `Account` ↔ `Remote` switch.
pub async fn set_rule_target(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(rule_id): Path<String>,
    Json(payload): Json<RuleTargetPayload>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let mut cfg = state.config_snapshot();
    let Some(rule) = cfg.rules.iter_mut().find(|r| r.id == rule_id) else {
        return api_error(StatusCode::NOT_FOUND, "rule not found");
    };
    rule.target = payload.target;
    if let Some(target_model_id) = payload.target_model_id {
        rule.target_model_id = if target_model_id.trim().is_empty() {
            None
        } else {
            Some(target_model_id)
        };
    }
    if let Some(enabled) = payload.enabled {
        rule.enabled = enabled;
    }
    if let Err(err) = state.update_config(cfg) {
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    Json(state.config_snapshot().redacted()).into_response()
}

/// `POST /api/remotes/{id}/fetch` — discover available Gemini models from a configured remote.
pub async fn fetch_remote_models(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(remote_id): Path<String>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    let Some(remote) = cfg.remotes.iter().find(|r| r.id == remote_id).cloned() else {
        return api_error(StatusCode::NOT_FOUND, "remote not found");
    };

    match query_remote_models(&state.http, &remote).await {
        Ok(models) => Json(json!({ "models": models })).into_response(),
        Err(err) => api_error(StatusCode::BAD_GATEWAY, &err),
    }
}

fn merge_discovered_models(next: &mut BridgeConfig, remote_id: &str, discovered: &[DiscoveredModel]) -> usize {
    let mut existing: std::collections::HashSet<String> = next
        .models
        .iter()
        .filter(|m| m.remote_id == remote_id)
        .map(|m| m.upstream_model.trim().trim_start_matches("models/").to_ascii_lowercase())
        .collect();

    let mut added = 0usize;
    for item in discovered {
        let clean_id = item.id.trim().trim_start_matches("models/");
        if clean_id.is_empty() || !existing.insert(clean_id.to_ascii_lowercase()) {
            continue;
        }
        next.models.push(CustomModelConfig {
            id: format!("{remote_id}/{clean_id}"),
            remote_id: remote_id.to_owned(),
            upstream_model: clean_id.to_owned(),
            display_name: item.display_name.clone(),
            enabled: true,
            show_in_picker: true,
            effort_group: None,
            native_roles: Vec::new(),
            fallback_models: Vec::new(),
            context_window: 200_000,
            max_output_tokens: 65_536,
            supports_images: true,
            supports_thinking: true,
        });
        added += 1;
    }
    added
}

/// Fetch and merge models from all enabled remotes without overwriting existing model settings.
pub async fn sync_all_enabled_remotes(state: &AppState, reason: &str) -> usize {
    let remotes: Vec<RemoteConfig> = state
        .config_snapshot()
        .remotes
        .into_iter()
        .filter(|r| r.enabled && !r.base_url.trim().is_empty())
        .collect();
    if remotes.is_empty() {
        return 0;
    }

    let mut batches = Vec::with_capacity(remotes.len());
    for remote in remotes {
        match query_remote_models(&state.http, &remote).await {
            Ok(discovered) => batches.push((remote.id, discovered)),
            Err(err) => {
                tracing::debug!(remote = %remote.id, reason, error = %err, "auto-sync remote failed");
            }
        }
    }
    if batches.is_empty() {
        return 0;
    }

    let mut next = state.config_snapshot();
    let mut added = 0usize;
    for (remote_id, discovered) in &batches {
        added += merge_discovered_models(&mut next, remote_id, discovered);
    }

    if added > 0 && state.update_config(next).is_ok() {
        tracing::info!(reason, added, "auto-synced remote models");
        state
            .logs
            .push("bridge", "INFO", &format!("auto-sync ({reason}) added {added} remote model(s)"));
    }
    added
}

/// `POST /api/remotes/{id}/sync` — fetch all remote models and merge them directly into config,
/// preserving existing enabled/picker/role/fallback settings for already-saved models.
pub async fn sync_remote_models(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(remote_id): Path<String>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    let Some(remote) = cfg.remotes.iter().find(|r| r.id == remote_id).cloned() else {
        return api_error(StatusCode::NOT_FOUND, "remote not found");
    };

    let discovered = match query_remote_models(&state.http, &remote).await {
        Ok(models) => models,
        Err(err) => return api_error(StatusCode::BAD_GATEWAY, &err),
    };

    let mut next = state.config_snapshot();
    let added = merge_discovered_models(&mut next, &remote_id, &discovered);

    if let Err(err) = state.update_config(next) {
        return api_error(StatusCode::BAD_REQUEST, &err.to_string());
    }
    let saved = state.config_snapshot();
    Json(json!({
        "config": saved.redacted(),
        "added": added,
        "total": discovered.len()
    }))
    .into_response()
}

/// `POST /api/remotes/{id}/test` — test connectivity and authentication against a remote.
pub async fn test_remote(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(remote_id): Path<String>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    let Some(remote) = cfg.remotes.iter().find(|r| r.id == remote_id).cloned() else {
        return api_error(StatusCode::NOT_FOUND, "remote not found");
    };
    match query_remote_models(&state.http, &remote).await {
        Ok(models) => Json(json!({ "ok": true, "modelCount": models.len() })).into_response(),
        Err(err) => Json(json!({ "ok": false, "error": err })).into_response(),
    }
}

/// `GET /api/native-models` — list native Antigravity models observed from catalog & traffic
/// along with their live resolved routing target (`Account` vs `Remote` + exact matched model).
pub async fn get_native_models(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    let observed = state.traffic.native_models_snapshot();
    let rows: Vec<Value> = observed
        .into_iter()
        .map(|item| {
            let decision = resolve_route(&cfg, &item.id, false);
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
pub async fn get_traffic(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let (stats, events) = state.traffic.snapshot();
    Json(json!({ "stats": stats, "events": events })).into_response()
}

/// `DELETE /api/traffic` — clear recent traffic rows.
pub async fn clear_traffic(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    state.traffic.clear();
    Json(json!({ "ok": true })).into_response()
}

/// Query params for `GET /api/logs`.
#[derive(Debug, Deserialize)]
pub struct LogsQuery {
    #[serde(default)]
    pub source: Option<String>,
}

/// `GET /api/logs` — return captured `agy-bridge` and `Antigravity` console log lines.
pub async fn get_logs(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(query): Query<LogsQuery>,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let entries = state.logs.snapshot(query.source.as_deref());
    Json(json!({ "entries": entries })).into_response()
}

/// `DELETE /api/logs` — clear captured runtime logs.
pub async fn clear_logs(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    state.logs.clear();
    Json(json!({ "ok": true })).into_response()
}

/// `GET /api/update` — return cached auto-update status.
pub async fn get_update_status(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    Json(state.updater.snapshot()).into_response()
}

/// `POST /api/update/check` — query GitHub Releases immediately for a newer version.
pub async fn check_update(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let status = state.updater.check_now(&state.http).await;
    Json(status).into_response()
}

/// `POST /api/update/install` — download and run the silent installer, then shut down for upgrade.
pub async fn install_update(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    match state
        .updater
        .install_latest(&state.http, state.shutdown_handle())
        .await
    {
        Ok(status) => Json(json!({ "ok": true, "status": status })).into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err),
    }
}

/// `GET /api/antigravity` — inspect local Antigravity Desktop install and proxy URL.
pub async fn get_antigravity(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    let status = detect_status(cfg.antigravity_resources.as_deref(), &state.proxy_url());
    Json(status).into_response()
}

/// `POST /api/antigravity/launch` — launch Antigravity Desktop with 0-patch proxy env vars.
pub async fn launch_antigravity(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    let cfg = state.config_snapshot();
    match launch_with_proxy_with_logs(
        cfg.antigravity_resources.as_deref(),
        &state.proxy_url(),
        Some(Arc::clone(&state.logs)),
    ) {
        Ok(exe) => Json(json!({ "ok": true, "executable": exe })).into_response(),
        Err(err) => api_error(StatusCode::BAD_REQUEST, &err.to_string()),
    }
}

/// `GET /api/export` — export configuration JSON with all API keys stripped.
pub async fn export_config(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response<Body> {
    if let Some(err) = verify_control_plane(&state, &headers) {
        return err;
    }
    Json(state.config_snapshot().export_safe()).into_response()
}

async fn query_remote_models(
    client: &reqwest::Client,
    remote: &RemoteConfig,
) -> std::result::Result<Vec<DiscoveredModel>, String> {
    let base = remote.base_url.trim().trim_end_matches('/');
    let list_url = if base.ends_with("/models") {
        base.to_owned()
    } else if base.ends_with("/v1beta") || base.ends_with("/v1") {
        format!("{base}/models")
    } else {
        format!("{base}/v1beta/models")
    };

    let mut req = client.get(&list_url).timeout(Duration::from_secs(15));
    if !remote.api_key.trim().is_empty() {
        match remote.auth_style {
            AuthStyle::GoogApiKey => req = req.header("x-goog-api-key", remote.api_key.trim()),
            AuthStyle::Bearer => {
                req = req.header("authorization", format!("Bearer {}", remote.api_key.trim()));
            }
        }
    }
    for (k, v) in &remote.custom_headers {
        if !k.trim().is_empty() {
            req = req.header(k.trim(), v.trim());
        }
    }

    let resp = req.send().await.map_err(|e| format!("request failed: {e}"))?;
    let status = resp.status();
    let body: Value = resp
        .json()
        .await
        .map_err(|e| format!("invalid json (HTTP {}): {e}", status.as_u16()))?;
    if !status.is_success() {
        let msg = body
            .pointer("/error/message")
            .and_then(Value::as_str)
            .unwrap_or("upstream rejected request");
        return Err(format!("HTTP {}: {msg}", status.as_u16()));
    }

    let mut out = Vec::new();
    if let Some(arr) = body.get("models").and_then(Value::as_array) {
        for item in arr {
            if let Some(raw_name) = item.get("name").and_then(Value::as_str) {
                let id = raw_name.trim().trim_start_matches("models/").to_owned();
                let display_name = item
                    .get("displayName")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(&id)
                    .to_owned();
                out.push(DiscoveredModel { id, display_name });
            }
        }
    } else if let Some(arr) = body.get("data").and_then(Value::as_array) {
        for item in arr {
            if let Some(id) = item.get("id").and_then(Value::as_str) {
                out.push(DiscoveredModel {
                    id: id.to_owned(),
                    display_name: id.to_owned(),
                });
            }
        }
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

fn verify_control_plane(state: &AppState, headers: &HeaderMap) -> Option<Response<Body>> {
    if !is_loopback_host(headers) {
        return Some(api_error(StatusCode::FORBIDDEN, "forbidden host"));
    }
    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        let expected_local = format!("http://127.0.0.1:{}", state.bound_port());
        let expected_localhost = format!("http://localhost:{}", state.bound_port());
        if origin != expected_local && origin != expected_localhost {
            return Some(api_error(StatusCode::FORBIDDEN, "forbidden origin"));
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
                    .strip_prefix(&format!("{SESSION_COOKIE}="))
                    .is_some_and(|tok| state.verify_session(tok))
            })
        });
    if !cookie_ok {
        return Some(api_error(
            StatusCode::UNAUTHORIZED,
            "open config from system tray or `agy-bridge open` to authenticate",
        ));
    }
    None
}

fn api_error(status: StatusCode, message: &str) -> Response<Body> {
    (status, Json(json!({ "error": message }))).into_response()
}
