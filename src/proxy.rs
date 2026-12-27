//! Local Gemini-wire HTTP proxy for Cloud Code, AICode, and standard Gemini API traffic.

use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, Request, Response, StatusCode};
use flate2::read::GzDecoder;
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use url::Url;

use crate::{AppState, CLOUD_CODE_DAILY, CLOUD_CODE_PROD};
use crate::catalog::{
    extract_baic_native_slots, extract_native_catalog_models, extract_native_upstream_slots,
    is_background_model, merge_baic_config_catalog, merge_catalog_with_icons,
    merge_orchestrator_roles,
};
use crate::config::{AuthStyle, BridgeConfig, ModelDisableReason, RemoteConfig};
use crate::routing::{RemoteCandidate, RouteDecision, resolve_route, resolve_virtual_thinking_level};

const AICODE_ORIGIN: &str = "https://aicode.googleapis.com";
const BAICODE_ORIGIN: &str = "https://businessaicode.googleapis.com";
const GEMINI_PUBLIC_ORIGIN: &str = "https://generativelanguage.googleapis.com";
/// Maximum buffered JSON / SSE line payload (`32 MiB`).
pub const MAX_JSON_BODY: usize = 32 * 1024 * 1024;
const MAX_ERROR_BODY: usize = 1024 * 1024;
const BRIDGE_CLIENT_HEADER: &str = concat!("agy-bridge/", env!("CARGO_PKG_VERSION"));

#[derive(serde::Deserialize)]
struct EnvelopeProbe {
    #[serde(default)]
    response: Option<serde::de::IgnoredAny>,
}

/// Top-level fallback handler that routes Cloud Code, AICode, and Gemini wire requests.
pub async fn handle_proxy(State(state): State<Arc<AppState>>, req: Request<Body>) -> Response<Body> {
    if !is_loopback_host(req.headers()) {
        return json_error(StatusCode::FORBIDDEN, "forbidden host header");
    }

    let (parts, req_body) = req.into_parts();
    let method = parts.method;
    let uri = parts.uri;
    let headers = parts.headers;
    let path_and_query = uri
        .path_and_query()
        .map_or(uri.path(), axum::http::uri::PathAndQuery::as_str);
    let norm_path = normalize_route_path(uri.path());
    let path = norm_path.as_ref();

    let body_bytes = match tokio::time::timeout(
        Duration::from_secs(30),
        axum::body::to_bytes(req_body, MAX_JSON_BODY),
    )
    .await
    {
        Ok(Ok(b)) => b,
        Ok(Err(e)) => return json_error(StatusCode::PAYLOAD_TOO_LARGE, &format!("body read failed: {e}")),
        Err(_) => return json_error(StatusCode::REQUEST_TIMEOUT, "request body read timed out"),
    };

    let started = Instant::now();

    // 1. Cloud Code routes (/v1internal:...)
    if is_cloud_code_path(path) {
        if method == Method::POST && path == "/v1internal:fetchAvailableModels" {
            return handle_cloud_code_catalog(state, &method, path_and_query, &headers, body_bytes, started).await;
        }
        if method == Method::POST && path == "/v1internal:loadCodeAssist" {
            return handle_cloud_code_load_assist(state, &method, path_and_query, &headers, body_bytes, started).await;
        }
        if method == Method::POST && path == "/v1internal:countTokens" {
            return handle_count_tokens(state, path_and_query, None, &headers, body_bytes, true).await;
        }
        if method == Method::POST && path == "/v1internal:listExperiments" {
            state.traffic.set_detected_route("cloud_code");
            return handle_experiments_mutate(
                state,
                &method,
                path_and_query,
                &headers,
                body_bytes,
                &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD],
                true,
                false,
                started,
            )
            .await;
        }
        if method == Method::POST
            && (path == "/v1internal:streamGenerateContent" || path == "/v1internal:generateContent")
        {
            let is_stream = path.contains("streamGenerateContent")
                || query_has_alt_sse(uri.query());
            return handle_generation(
                state,
                path_and_query,
                None,
                &headers,
                body_bytes,
                is_stream,
                GenerationWire::CloudCode,
                started,
            )
            .await;
        }

        if method == Method::POST && body_has_synthetic_model(&state, &body_bytes) {
            return json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "custom remote model is not forwarded to native Google Cloud Code RPCs",
            );
        }

        return passthrough_upstreams(
            &state,
            &method,
            path_and_query,
            &headers,
            body_bytes,
            &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD],
            "cloud_code",
        )
        .await;
    }

    // 2. AICode routes (/v1alpha:..., /v1main:...)
    if is_aicode_path(path) {
        state.traffic.set_detected_route("aicode");
        let path_model = extract_path_model(path);
        if method == Method::POST
            && (path.ends_with(":streamGenerateContent") || path.ends_with(":generateContent"))
        {
            let is_stream = path.ends_with(":streamGenerateContent")
                || query_has_alt_sse(uri.query());
            return handle_generation(
                state,
                path_and_query,
                path_model.as_deref(),
                &headers,
                body_bytes,
                is_stream,
                GenerationWire::Aicode,
                started,
            )
            .await;
        }
        if method == Method::POST && is_config_experiments_path(path) {
            return handle_experiments_mutate(
                state,
                &method,
                path_and_query,
                &headers,
                body_bytes,
                &[AICODE_ORIGIN],
                false,
                false,
                started,
            )
            .await;
        }
        if path_model
            .as_deref()
            .is_some_and(|m| resolve_slot_and_synthetic(&state, m).2)
            || (method == Method::POST && body_has_synthetic_model(&state, &body_bytes))
        {
            return json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "custom remote model is not forwarded to native Google AICode RPCs",
            );
        }
        return passthrough_upstreams(
            &state,
            &method,
            path_and_query,
            &headers,
            body_bytes,
            &[AICODE_ORIGIN],
            "aicode",
        )
        .await;
    }

    // 2b. Business AI Code (BAIC) routes (/v1beta:fetchDefaultConfig, /v1beta/projects/...:{fetchConfig,generateContent,streamGenerateContent}, etc.)
    // Note: /v1beta/projects/*/locations/*/devToolsConfig:fetchExperiences passes through unchanged.
    if is_baic_path(path) {
        state.traffic.set_detected_route("baic");
        let path_model = extract_path_model(path);
        let owned_upstreams = baic_upstreams_for_path(path);
        let upstream_refs: Vec<&str> = owned_upstreams.iter().map(String::as_str).collect();
        if method == Method::POST
            && (path.ends_with(":streamGenerateContent") || path.ends_with(":generateContent"))
        {
            let is_stream = path.ends_with(":streamGenerateContent")
                || query_has_alt_sse(uri.query());
            return handle_generation(
                state,
                path_and_query,
                path_model.as_deref(),
                &headers,
                body_bytes,
                is_stream,
                GenerationWire::Baic,
                started,
            )
            .await;
        }
        if method == Method::POST && is_config_experiments_path(path) {
            return handle_experiments_mutate(
                state,
                &method,
                path_and_query,
                &headers,
                body_bytes,
                &upstream_refs,
                false,
                true,
                started,
            )
            .await;
        }
        if path_model
            .as_deref()
            .is_some_and(|m| resolve_slot_and_synthetic(&state, m).2)
            || (method == Method::POST && body_has_synthetic_model(&state, &body_bytes))
        {
            return json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "custom remote model is not forwarded to native Google BAIC RPCs",
            );
        }
        return passthrough_upstreams(
            &state,
            &method,
            path_and_query,
            &headers,
            body_bytes,
            &upstream_refs,
            "baic",
        )
        .await;
    }

    // 3. Standard Gemini API routes (/v1beta/models/...)
    if method == Method::POST
        && let Some((model_name, action)) = parse_standard_gemini_action(path)
    {
        if action == "countTokens" {
            return handle_count_tokens(
                state,
                path_and_query,
                Some(&model_name),
                &headers,
                body_bytes,
                false,
            )
            .await;
        }
        if action == "streamGenerateContent" || action == "generateContent" {
            let is_stream = action == "streamGenerateContent"
                || query_has_alt_sse(uri.query());
            return handle_generation(
                state,
                path_and_query,
                Some(&model_name),
                &headers,
                body_bytes,
                is_stream,
                GenerationWire::Gemini,
                started,
            )
            .await;
        }
    }

    if path.starts_with("/v1beta/") || path.starts_with("/v1/") {
        if path_has_synthetic_model(&state, path)
            || (method == Method::POST && body_has_synthetic_model(&state, &body_bytes))
        {
            return json_error(
                StatusCode::SERVICE_UNAVAILABLE,
                "custom remote model is not forwarded to native Google Gemini API",
            );
        }
        return passthrough_upstreams(
            &state,
            &method,
            path_and_query,
            &headers,
            body_bytes,
            &[GEMINI_PUBLIC_ORIGIN],
            "gemini",
        )
        .await;
    }

    json_error(StatusCode::NOT_FOUND, "not found")
}

async fn handle_cloud_code_catalog(
    state: Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    started: Instant,
) -> Response<Body> {
    let auth_key = authorization_fingerprint(headers);
    let upstreams = state.cloud_code_upstreams();
    let (upstream_res, _) = tokio::join!(
        send_upstream(
            &state.http,
            &upstreams,
            method,
            path_and_query,
            headers,
            &body,
            false,
            Some(Duration::from_secs(10)),
        ),
        state.sync_remotes_if_stale(
            "antigravity-catalog",
            crate::CATALOG_SYNC_COOLDOWN,
            Duration::from_secs(4),
        ),
    );
    let cfg = state.config_snapshot();
    let resp = match upstream_res {
        Ok((resp, origin)) => {
            if resp.status().is_success() {
                state.set_preferred_cloud_code(&origin);
            }
            resp
        }
        Err(err) => {
            warn!(error = %err, "cloud code catalog upstream failed, serving cached/remote fallback");
            return fallback_catalog_response(&state, &cfg, auth_key, method, path_and_query, started);
        }
    };

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let decoded = match read_decompressed(resp).await {
        Ok(d) => d,
        Err(err) => {
            if state.cached_native_catalog(auth_key).is_some()
                || cfg.master_mode == crate::config::MasterMode::Remote
            {
                warn!(error = %err, "catalog decode failed, serving cached/remote fallback");
                return fallback_catalog_response(&state, &cfg, auth_key, method, path_and_query, started);
            }
            return json_error(StatusCode::BAD_GATEWAY, &format!("catalog decode failed: {err}"));
        }
    };
    let encoding = decoded.encoding;
    let raw = decoded.bytes;

    if status.is_server_error() {
        warn!(status = status.as_u16(), "cloud code catalog returned 5xx, serving cached/remote fallback");
        if state.cached_native_catalog(auth_key).is_some()
            || cfg.master_mode == crate::config::MasterMode::Remote
        {
            return fallback_catalog_response(&state, &cfg, auth_key, method, path_and_query, started);
        }
        return build_passthrough_response(status, &resp_headers, raw, encoding, false);
    }

    if !status.is_success() {
        return build_passthrough_response(status, &resp_headers, raw, encoding, false);
    }

    if encoding == ContentEncodingKind::Unsupported {
        warn!(
            path = %redact_path_query(path_and_query),
            content_encoding = ?resp_headers.get_all(axum::http::header::CONTENT_ENCODING),
            "unsupported content-encoding on catalog response; passing through unmodified"
        );
        return build_passthrough_response(status, &resp_headers, raw, encoding, false);
    }

    let mut doc: Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(err) => {
            warn!(
                path = %redact_path_query(path_and_query),
                error = %err,
                "cloud code catalog JSON parse failed; passing through unmodified"
            );
            return build_passthrough_response(status, &resp_headers, raw, encoding, false);
        }
    };
    state.set_cached_native_catalog(auth_key, &raw);
    state.set_native_upstream_slots(extract_native_upstream_slots(&doc));
    let native_entries = extract_native_catalog_models(&doc);
    state.traffic.record_native_catalog(&native_entries);
    let cached_icons = state.catalog_icons();
    let saved_slots = state.catalog_slots();
    let (slots, live_icons) = merge_catalog_with_icons(&mut doc, &cfg, Some(&cached_icons), Some(&saved_slots));
    state.merge_catalog_icons(&live_icons);
    state.set_catalog_slots(slots);

    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        method.as_str(),
        path_and_query,
        "catalog",
        "system",
        "merged_catalog",
        None,
        status.as_u16(),
        elapsed,
        false,
        false,
        None,
    );

    let (out, mutated) = match serde_json::to_vec(&doc) {
        Ok(v) => (v, true),
        Err(err) => {
            warn!(error = %err, "catalog serialization failed; returning original body");
            (raw, false)
        }
    };
    build_passthrough_response(status, &resp_headers, out, encoding, mutated)
}

fn fallback_catalog_response(
    state: &AppState,
    cfg: &BridgeConfig,
    auth_key: u64,
    method: &Method,
    path_and_query: &str,
    started: Instant,
) -> Response<Body> {
    let mut doc = state
        .cached_native_catalog(auth_key)
        .and_then(|cached| serde_json::from_slice::<Value>(&cached).ok())
        .unwrap_or_else(|| json!({ "models": {}, "agentModelSorts": [] }));
    let cached_icons = state.catalog_icons();
    let saved_slots = state.catalog_slots();
    let (slots, _) = merge_catalog_with_icons(&mut doc, cfg, Some(&cached_icons), Some(&saved_slots));
    state.set_catalog_slots(slots);
    let bytes = serde_json::to_vec(&doc).unwrap_or_else(|_| b"{\"models\":{}}".to_vec());
    cached_json_response(
        state,
        method,
        path_and_query,
        "catalog",
        "cached_catalog",
        started,
        bytes,
    )
}

async fn handle_cloud_code_load_assist(
    state: Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    started: Instant,
) -> Response<Body> {
    let auth_key = authorization_fingerprint(headers);
    let upstreams = state.cloud_code_upstreams();
    match send_upstream(
        &state.http,
        &upstreams,
        method,
        path_and_query,
        headers,
        &body,
        false,
        Some(Duration::from_secs(10)),
    )
    .await
    {
        Ok((resp, origin)) => {
            let status = resp.status();
            let resp_headers = resp.headers().clone();
            if status.is_success() {
                state.set_preferred_cloud_code(&origin);
                let decoded = match read_decompressed(resp).await {
                    Ok(d) => d,
                    Err(err) => {
                        if let Some(cached) = state.cached_load_code_assist(auth_key) {
                            warn!(error = %err, "loadCodeAssist decode failed, serving cached response");
                            return cached_json_response(
                                &state,
                                method,
                                path_and_query,
                                "load_code_assist",
                                "cached_load_code_assist",
                                started,
                                cached,
                            );
                        }
                        return json_error(StatusCode::BAD_GATEWAY, &format!("loadCodeAssist decode failed: {err}"));
                    }
                };
                if decoded.encoding != ContentEncodingKind::Unsupported {
                    state.set_cached_load_code_assist(auth_key, &decoded.bytes);
                } else {
                    warn!(
                        path = %redact_path_query(path_and_query),
                        content_encoding = ?resp_headers.get_all(axum::http::header::CONTENT_ENCODING),
                        "unsupported content-encoding on loadCodeAssist response; skipping cache"
                    );
                }
                return build_passthrough_response(
                    status,
                    &resp_headers,
                    decoded.bytes,
                    decoded.encoding,
                    false,
                );
            }
            if status.is_server_error()
                && let Some(cached) = state.cached_load_code_assist(auth_key)
            {
                warn!(status = status.as_u16(), "loadCodeAssist returned 5xx, serving cached response");
                return cached_json_response(
                    &state,
                    method,
                    path_and_query,
                    "load_code_assist",
                    "cached_load_code_assist",
                    started,
                    cached,
                );
            }
            let decoded = match read_decompressed(resp).await {
                Ok(d) => d,
                Err(err) => {
                    return json_error(
                        StatusCode::BAD_GATEWAY,
                        &format!("loadCodeAssist decode failed: {err}"),
                    );
                }
            };
            build_passthrough_response(
                status,
                &resp_headers,
                decoded.bytes,
                decoded.encoding,
                false,
            )
        }
        Err(err) => {
            if let Some(cached) = state.cached_load_code_assist(auth_key) {
                warn!(error = %err, "loadCodeAssist upstream failed, serving cached response");
                return cached_json_response(
                    &state,
                    method,
                    path_and_query,
                    "load_code_assist",
                    "cached_load_code_assist",
                    started,
                    cached,
                );
            }
            json_error(StatusCode::BAD_GATEWAY, &format!("loadCodeAssist upstream error: {err}"))
        }
    }
}

fn cached_json_response(
    state: &AppState,
    method: &Method,
    path_and_query: &str,
    requested_model: &str,
    routed_to: &str,
    started: Instant,
    cached: Vec<u8>,
) -> Response<Body> {
    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        method.as_str(),
        path_and_query,
        requested_model,
        "system",
        routed_to,
        None,
        200,
        elapsed,
        false,
        false,
        None,
    );
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(Body::from(cached))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "cached response build failed"))
}

#[allow(clippy::too_many_arguments)]
async fn handle_experiments_mutate(
    state: Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    default_upstreams: &[&str],
    is_cloud_code: bool,
    is_baic: bool,
    started: Instant,
) -> Response<Body> {
    let cc_upstreams = state.cloud_code_upstreams();
    let upstreams: &[&str] = if is_cloud_code {
        &cc_upstreams
    } else {
        default_upstreams
    };
    let timeout = Some(Duration::from_secs(10));

    let (upstream_res, _) = if is_baic && state.config_snapshot().hook_baicode_prediction_endpoint {
        tokio::join!(
            send_upstream(&state.http, upstreams, method, path_and_query, headers, &body, false, timeout),
            state.sync_remotes_if_stale(
                "antigravity-baic-catalog",
                crate::CATALOG_SYNC_COOLDOWN,
                Duration::from_secs(4),
            ),
        )
    } else {
        (
            send_upstream(&state.http, upstreams, method, path_and_query, headers, &body, false, timeout).await,
            false,
        )
    };
    let cfg = state.config_snapshot();
    let (resp, origin) = match upstream_res {
        Ok(pair) => pair,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("experiments upstream error: {err}")),
    };
    if is_cloud_code && resp.status().is_success() {
        state.set_preferred_cloud_code(&origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let decoded = match read_decompressed(resp).await {
        Ok(d) => d,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("experiments decode failed: {err}")),
    };
    let encoding = decoded.encoding;
    let raw = decoded.bytes;
    if !status.is_success() {
        return build_passthrough_response(status, &resp_headers, raw, encoding, false);
    }
    if encoding == ContentEncodingKind::Unsupported {
        warn!(
            path = %redact_path_query(path_and_query),
            content_encoding = ?resp_headers.get_all(axum::http::header::CONTENT_ENCODING),
            "unsupported content-encoding on experiments response; passing through unmodified"
        );
        return build_passthrough_response(status, &resp_headers, raw, encoding, false);
    }

    let mut doc = match serde_json::from_slice::<Value>(&raw) {
        Ok(v) => v,
        Err(err) => {
            warn!(
                path = %redact_path_query(path_and_query),
                error = %err,
                "experiments JSON parse failed; passing through unmodified"
            );
            return build_passthrough_response(status, &resp_headers, raw, encoding, false);
        }
    };

    let baic_inject_custom = is_baic && cfg.hook_baicode_prediction_endpoint;
    if !is_cloud_code {
        if (!is_baic || baic_inject_custom)
            && let Some(obj) = doc.as_object_mut()
            && !obj.contains_key("experimentConfig")
            && !obj.contains_key("experiment_config")
        {
            obj.insert("experimentConfig".to_owned(), json!({}));
        }
    } else if let Some(obj) = doc.as_object_mut()
        && !obj.contains_key("flags")
    {
        obj.insert("flags".to_owned(), json!([]));
    }

    let mut modified = false;
    if is_baic {
        if baic_inject_custom {
            let native_baic_slots = extract_baic_native_slots(&doc);
            if !native_baic_slots.is_empty() {
                state.set_native_upstream_slots(native_baic_slots);
            }
            let cached_icons = state.catalog_icons();
            let saved_slots = state.catalog_slots();
            let (assigned_slots, live_icons, baic_cat_changed) =
                merge_baic_config_catalog(&mut doc, &cfg, Some(&cached_icons), Some(&saved_slots));
            state.merge_catalog_icons(&live_icons);
            if !assigned_slots.is_empty() {
                state.merge_catalog_slots(assigned_slots);
            }
            modified |= baic_cat_changed;
            if merge_orchestrator_roles(&mut doc, &cfg) {
                info!(path = %redact_path_query(path_and_query), "injected orchestrator/executor roles into experiments");
                modified = true;
            }
        } else {
            // Keep AICODE_ROUTING_FLAGS forced false without injecting custom models or roles
            // when BAIC prediction RPCs bypass agy-bridge.
            let mut flags_only_cfg = (*cfg).clone();
            flags_only_cfg.models.clear();
            flags_only_cfg.rules.clear();
            if merge_orchestrator_roles(&mut doc, &flags_only_cfg) {
                info!(path = %redact_path_query(path_and_query), "suppressed AICode routing flags (BAIC prediction hook disabled)");
                modified = true;
            }
        }
    } else if merge_orchestrator_roles(&mut doc, &cfg) {
        info!(path = %redact_path_query(path_and_query), "injected orchestrator/executor roles into experiments");
        modified = true;
    }

    let (out, body_mutated) = if modified {
        match serde_json::to_vec(&doc) {
            Ok(v) => (v, true),
            Err(err) => {
                warn!(path = %redact_path_query(path_and_query), error = %err, "experiments serialization failed; returning original body");
                (raw, false)
            }
        }
    } else {
        (raw, false)
    };

    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        method.as_str(),
        path_and_query,
        "experiments",
        "system",
        if body_mutated { "roles_sync" } else { "experiments_passthrough" },
        None,
        status.as_u16(),
        elapsed,
        false,
        false,
        None,
    );

    build_passthrough_response(status, &resp_headers, out, encoding, body_mutated)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GenerationWire {
    CloudCode,
    Aicode,
    Baic,
    Gemini,
}

#[allow(clippy::too_many_arguments)]
async fn handle_generation(
    state: Arc<AppState>,
    path_and_query: &str,
    path_model: Option<&str>,
    headers: &HeaderMap,
    body: Bytes,
    is_stream: bool,
    wire: GenerationWire,
    started: Instant,
) -> Response<Body> {
    let wrap_cloud_code = wire == GenerationWire::CloudCode;
    let mut parsed: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(err) => return json_error(StatusCode::BAD_REQUEST, &format!("invalid json body: {err}")),
    };

    let requested_model = path_model
        .map(ToOwned::to_owned)
        .or_else(|| extract_model_from_json(&parsed))
        .unwrap_or_else(|| "unknown".to_owned());

    let gen_guard = state.begin_generation();
    let is_web_search = detect_web_search(&parsed);
    let (slot_model, slot_thinking_level, is_synthetic) =
        resolve_slot_and_synthetic(&state, &requested_model);
    if !is_synthetic {
        state
            .traffic
            .record_native_hit(&requested_model, is_background_model(&requested_model));
    }
    let cfg = state.config_snapshot();
    if !is_synthetic && cfg.auto_map_native && !has_synced_model_for_native(&cfg, &requested_model) {
        state.trigger_auto_sync("unknown-native-model");
    }
    let route_model = slot_model.as_deref().unwrap_or(&requested_model);
    let is_bg_request = is_background_model(&requested_model) || is_background_model(route_model);
    let session = {
        let meta = extract_session_meta_with_state(
            &parsed,
            headers,
            if is_bg_request { None } else { Some(&state) },
        );
        if is_bg_request {
            meta.without_session_affinity()
        } else {
            meta
        }
    };
    let decision = resolve_route(&cfg, route_model, is_web_search);

    match decision {
        RouteDecision::Account { matched_rule } => {
            if is_synthetic {
                let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                let msg = "custom remote model is currently unavailable (disabled or remote offline)";
                state.traffic.record(
                    "POST",
                    path_and_query,
                    route_model,
                    "remote",
                    "synthetic_blocked",
                    matched_rule,
                    StatusCode::SERVICE_UNAVAILABLE.as_u16(),
                    elapsed,
                    is_stream,
                    is_web_search,
                    Some(msg.to_owned()),
                );
                return json_error(StatusCode::SERVICE_UNAVAILABLE, msg);
            }
            let outbound_body = if state.record_and_check_route_boundary(&session.boundary_keys(), "account")
                && scrub_cross_boundary_artifacts(&mut parsed)
            {
                serde_json::to_vec(&parsed).map(Bytes::from).unwrap_or(body)
            } else {
                body
            };
            drop(parsed);
            debug!(model = %requested_model, rule = ?matched_rule, "routing to native Google account");
            let cc_upstreams = state.cloud_code_upstreams();
            let owned_baic = if wire == GenerationWire::Baic {
                let raw_path = path_and_query.split('?').next().unwrap_or(path_and_query);
                let norm = normalize_route_path(raw_path);
                baic_upstreams_for_path(norm.as_ref())
            } else {
                Vec::new()
            };
            let baic_refs: Vec<&str> = owned_baic.iter().map(String::as_str).collect();
            let upstreams: &[&str] = match wire {
                GenerationWire::CloudCode => &cc_upstreams,
                GenerationWire::Aicode => &[AICODE_ORIGIN],
                GenerationWire::Baic => &baic_refs,
                GenerationWire::Gemini => &[GEMINI_PUBLIC_ORIGIN],
            };
            stream_account_passthrough(
                state,
                &cfg,
                upstreams,
                wire == GenerationWire::CloudCode,
                &Method::POST,
                path_and_query,
                headers,
                outbound_body,
                &requested_model,
                matched_rule,
                is_stream,
                is_web_search,
                started,
                gen_guard,
            )
            .await
        }
        RouteDecision::Remote { chain, matched_rule } => {
            drop(body);
            let mut gemini_payload = if wrap_cloud_code {
                unwrap_cloud_code_request(parsed, false)
            } else {
                sanitize_gemini_body(parsed, false)
            };
            let effective_thinking_level = slot_thinking_level
                .as_deref()
                .or_else(|| resolve_virtual_thinking_level(&cfg, route_model));
            if let Some(level) = effective_thinking_level
                && chain.first().is_none_or(|c| c.model.supports_thinking)
            {
                apply_thinking_level_override(&mut gemini_payload, level);
            }
            dispatch_remote_chain(
                state,
                &cfg,
                &chain,
                route_model,
                path_and_query,
                gemini_payload,
                session,
                is_stream,
                wrap_cloud_code,
                is_web_search,
                matched_rule,
                started,
                gen_guard,
            )
            .await
        }
    }
}

async fn handle_count_tokens(
    state: Arc<AppState>,
    path_and_query: &str,
    path_model: Option<&str>,
    headers: &HeaderMap,
    body: Bytes,
    wrap_cloud_code: bool,
) -> Response<Body> {
    let parsed = match serde_json::from_slice::<Value>(&body) {
        Ok(v) => v,
        Err(_) => {
            if let Some(pm) = path_model
                && resolve_slot_and_synthetic(&state, pm).2
            {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "invalid json body for custom remote countTokens",
                );
            }
            let origins: &[&str] = if wrap_cloud_code {
                &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD]
            } else {
                &[GEMINI_PUBLIC_ORIGIN]
            };
            let label = if wrap_cloud_code { "cloud_code" } else { "gemini" };
            return passthrough_upstreams(
                &state,
                &Method::POST,
                path_and_query,
                headers,
                body,
                origins,
                label,
            )
            .await;
        }
    };

    let requested_model = path_model
        .map(ToOwned::to_owned)
        .or_else(|| extract_model_from_json(&parsed))
        .unwrap_or_else(|| "unknown".to_owned());

    let cfg = state.config_snapshot();
    let (slot_model, _slot_thinking_level, is_synthetic) =
        resolve_slot_and_synthetic(&state, &requested_model);
    let route_model = slot_model.as_deref().unwrap_or(&requested_model);
    let decision = resolve_route(&cfg, route_model, detect_web_search(&parsed));

    let chain = match decision {
        RouteDecision::Account { .. } if !is_synthetic => {
            drop(parsed);
            let origins: &[&str] = if wrap_cloud_code {
                &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD]
            } else {
                &[GEMINI_PUBLIC_ORIGIN]
            };
            let label = if wrap_cloud_code { "cloud_code" } else { "gemini" };
            return passthrough_upstreams(
                &state,
                &Method::POST,
                path_and_query,
                headers,
                body,
                origins,
                label,
            )
            .await;
        }
        RouteDecision::Account { .. } => Vec::new(),
        RouteDecision::Remote { chain, .. } => chain,
    };

    drop(body);
    let is_bg_request = is_background_model(&requested_model)
        || is_background_model(route_model)
        || chain
            .first()
            .is_some_and(|c| is_background_model(&c.model.upstream_model));
    let session = {
        let meta = extract_session_meta_with_state(
            &parsed,
            headers,
            if is_bg_request { None } else { Some(&state) },
        );
        if is_bg_request {
            meta.without_session_affinity()
        } else {
            meta
        }
    };
    let mut gemini_payload = if wrap_cloud_code {
        unwrap_cloud_code_request(parsed, true)
    } else {
        sanitize_gemini_body(parsed, true)
    };
    let bound_port = state.bound_port();
    let boundary_keys = session.boundary_keys();
    let first_remote_id = chain.first().map(|c| c.remote.id.as_str()).unwrap_or("");
    if !first_remote_id.is_empty()
        && !is_bg_request
        && state.would_cross_route_boundary(&boundary_keys, &format!("remote:{first_remote_id}"))
    {
        scrub_cross_boundary_artifacts(&mut gemini_payload);
    }
    let has_wrapper = gemini_payload.get("generateContentRequest").is_some()
        || gemini_payload.get("generate_content_request").is_some();
    let base_bytes = serde_json::to_vec(&gemini_payload).ok().map(Bytes::from);

    if base_bytes.is_some() {
        for (idx, candidate) in chain.iter().enumerate() {
            let target_url = build_gemini_action_url(
                &candidate.remote,
                &candidate.model.upstream_model,
                "countTokens",
                None,
            );
            if is_self_loop_url(&target_url, bound_port) {
                continue;
            }
            let switched_remote = idx > 0
                && chain
                    .first()
                    .is_some_and(|first| first.remote.id != candidate.remote.id);
            let effective_session = session.for_remote_candidate(
                route_model,
                &candidate.model.upstream_model,
                switched_remote,
                &candidate.remote.id,
            );
            let candidate_bytes = if has_wrapper {
                let mut cloned = gemini_payload.clone();
                let clean_up = crate::routing::strip_models_prefix(&candidate.model.upstream_model);
                let model_path = format!("models/{clean_up}");
                for key in ["generateContentRequest", "generate_content_request"] {
                    if let Some(obj) = cloned.get_mut(key).and_then(Value::as_object_mut) {
                        obj.insert("model".to_owned(), Value::String(model_path.clone()));
                    }
                }
                if switched_remote {
                    scrub_cross_boundary_artifacts(&mut cloned);
                }
                serde_json::to_vec(&cloned).ok().map(Bytes::from)
            } else if switched_remote {
                let mut cloned = gemini_payload.clone();
                scrub_cross_boundary_artifacts(&mut cloned);
                serde_json::to_vec(&cloned).ok().map(Bytes::from)
            } else {
                base_bytes.clone()
            };
            let Some(body_bytes) = candidate_bytes else {
                continue;
            };
            let req = state
                .http
                .post(&target_url)
                .timeout(Duration::from_secs(5))
                .header("content-type", "application/json")
                .body(body_bytes);
            let req = apply_remote_headers(req, &candidate.remote, Some(&effective_session));
            if let Ok(resp) = req.send().await
                && resp.status().is_success()
                && let Ok(decoded) =
                    read_decompressed_with_timeout(resp, MAX_ERROR_BODY, Duration::from_secs(5)).await
                && decoded.encoding != ContentEncodingKind::Unsupported
                && let Ok(val) = serde_json::from_slice::<Value>(&decoded.bytes)
                && (val.get("totalTokens").is_some() || val.get("totalBillableCharacters").is_some())
            {
                return json_ok(&val);
            }
        }
    }

    let estimated = base_bytes
        .as_ref()
        .and_then(|bytes| u64::try_from(bytes.len() / 4).ok())
        .unwrap_or(1)
        .max(1);
    json_ok(&json!({ "totalTokens": estimated }))
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_remote_chain(
    state: Arc<AppState>,
    cfg: &BridgeConfig,
    chain: &[RemoteCandidate],
    requested_model: &str,
    path_and_query: &str,
    mut gemini_payload: Value,
    session: SessionMeta,
    is_stream: bool,
    wrap_cloud_code: bool,
    is_web_search: bool,
    matched_rule: Option<String>,
    started: Instant,
    gen_guard: crate::ActiveGenerationGuard,
) -> Response<Body> {
    let first_candidate = chain.first();
    let first_remote_id = first_candidate.map(|c| c.remote.id.as_str()).unwrap_or("");
    let primary_is_bg = is_background_model(requested_model)
        || first_candidate.is_some_and(|c| is_background_model(&c.model.upstream_model));
    let session = if primary_is_bg {
        session.without_session_affinity()
    } else {
        session
    };
    let initial_origin = format!("remote:{first_remote_id}");
    let boundary_keys = session.boundary_keys();
    let initial_crossed = !first_remote_id.is_empty()
        && !primary_is_bg
        && state.record_and_check_route_boundary(&boundary_keys, &initial_origin);
    if initial_crossed {
        scrub_cross_boundary_artifacts(&mut gemini_payload);
    }

    let primary_payload = match serde_json::to_vec(&gemini_payload) {
        Ok(b) => Bytes::from(b),
        Err(err) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("serialize failed: {err}")),
    };
    let has_distinct_fallback_remote = chain.iter().any(|c| c.remote.id != first_remote_id);
    let scrubbed_failover_payload = if has_distinct_fallback_remote && !initial_crossed {
        if scrub_cross_boundary_artifacts(&mut gemini_payload) {
            serde_json::to_vec(&gemini_payload).ok().map(Bytes::from)
        } else {
            None
        }
    } else {
        None
    };
    // Release the JSON AST before entering network I/O to avoid holding duplicate copies across retries.
    drop(gemini_payload);

    let ttfb_timeout = Duration::from_secs(cfg.server.upstream_timeout_sec.max(15));
    let bound_port = state.bound_port();
    let mut last_status = StatusCode::BAD_GATEWAY;
    let mut last_error = String::from("no remote candidates available");

    for (idx, candidate) in chain.iter().enumerate() {
        let target_url = build_gemini_url(&candidate.remote, &candidate.model.upstream_model, is_stream);
        if is_self_loop_url(&target_url, bound_port) {
            last_status = StatusCode::BAD_GATEWAY;
            last_error = "refused proxy self-loop targeting agy-bridge's own listening port".to_owned();
            warn!(remote = %candidate.remote.id, "refused remote self-loop");
            continue;
        }
        let is_bg_candidate =
            primary_is_bg || is_background_model(&candidate.model.upstream_model);
        let switched_remote = idx > 0 && candidate.remote.id != first_remote_id;
        if switched_remote && !is_bg_candidate {
            let _ = state.record_and_check_route_boundary(
                &boundary_keys,
                &format!("remote:{}", candidate.remote.id),
            );
        }
        let body_bytes = if switched_remote {
            scrubbed_failover_payload.as_ref().unwrap_or(&primary_payload)
        } else {
            &primary_payload
        };
        let effective_session = session.for_remote_candidate(
            requested_model,
            &candidate.model.upstream_model,
            switched_remote,
            &candidate.remote.id,
        );
        let max_attempts = if chain.len() == 1 { 2 } else { 1 };

        for attempt in 0..max_attempts {
            let req_builder = state
                .http
                .post(&target_url)
                .header("content-type", "application/json")
                .body(body_bytes.clone());
            let req_builder = apply_remote_headers(req_builder, &candidate.remote, Some(&effective_session));

            let send_res = tokio::time::timeout(ttfb_timeout, req_builder.send()).await;
            let resp = match send_res {
                Ok(Ok(r)) => r,
                Ok(Err(err)) => {
                    let clean_err = err.without_url().to_string();
                    last_status = StatusCode::BAD_GATEWAY;
                    last_error.clone_from(&clean_err);
                    warn!(
                        remote = %candidate.remote.id,
                        model = %candidate.model.upstream_model,
                        attempt = attempt + 1,
                        error = %clean_err,
                        "remote request failed"
                    );
                    if attempt + 1 < max_attempts {
                        tokio::time::sleep(jittered_retry_delay()).await;
                        continue;
                    }
                    break;
                }
                Err(_) => {
                    last_status = StatusCode::GATEWAY_TIMEOUT;
                    last_error = format!(
                        "upstream timed out waiting for response headers ({}s)",
                        ttfb_timeout.as_secs()
                    );
                    warn!(
                        remote = %candidate.remote.id,
                        model = %candidate.model.upstream_model,
                        attempt = attempt + 1,
                        "remote header timeout"
                    );
                    if attempt + 1 < max_attempts {
                        tokio::time::sleep(jittered_retry_delay()).await;
                        continue;
                    }
                    break;
                }
            };

            let status = resp.status();
            // Do not blindly retry the exact same credential on 401/403 (avoids double auth/ToS hits),
            // but still advance to a fallback candidate if one exists.
            if attempt + 1 < max_attempts && is_same_candidate_retryable_status(status) {
                last_status = status;
                last_error = format!("HTTP {} from {}", status.as_u16(), candidate.remote.name);
                warn!(
                    remote = %candidate.remote.id,
                    status = status.as_u16(),
                    attempt = attempt + 1,
                    "transient remote error, retrying same candidate"
                );
                tokio::time::sleep(jittered_retry_delay()).await;
                continue;
            }
            if idx + 1 < chain.len() && is_retryable_remote_status(status) {
                last_status = status;
                last_error = format!("HTTP {} from {}", status.as_u16(), candidate.remote.name);
                warn!(remote = %candidate.remote.id, status = status.as_u16(), "trying fallback model");
                break;
            }

            let routed_label = format!("{}/{}", candidate.remote.name, candidate.model.upstream_model);
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);

            if !status.is_success() {
                let err_bytes = tokio::time::timeout(
                    Duration::from_secs(15),
                    read_bounded_bytes(resp, MAX_ERROR_BODY),
                )
                .await
                .ok()
                .and_then(std::result::Result::ok)
                .unwrap_or_default();
                let err_preview = String::from_utf8_lossy(&err_bytes)
                    .chars()
                    .take(200)
                    .collect::<String>();
                state.traffic.record(
                    "POST",
                    path_and_query,
                    requested_model,
                    "remote",
                    &routed_label,
                    matched_rule,
                    status.as_u16(),
                    elapsed,
                    is_stream,
                    is_web_search,
                    Some(err_preview),
                );
                return Response::builder()
                    .status(status)
                    .header("content-type", "application/json")
                    .body(Body::from(err_bytes))
                    .unwrap_or_else(|_| json_error(status, "upstream error"));
            }

            if !is_stream {
                let resp_headers = resp.headers().clone();
                let decoded = match read_decompressed_with_timeout(resp, MAX_JSON_BODY, ttfb_timeout).await {
                    Ok(d) => d,
                    Err(ReadBodyError::Failed(err)) => {
                        let msg = format!("remote read failed: {err}");
                        let done_elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                        state.traffic.record(
                            "POST",
                            path_and_query,
                            requested_model,
                            "remote",
                            &routed_label,
                            matched_rule,
                            StatusCode::BAD_GATEWAY.as_u16(),
                            done_elapsed,
                            is_stream,
                            is_web_search,
                            Some(msg.clone()),
                        );
                        return json_error(StatusCode::BAD_GATEWAY, &msg);
                    }
                    Err(ReadBodyError::Timeout) => {
                        let msg = "remote response body timed out";
                        let done_elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                        state.traffic.record(
                            "POST",
                            path_and_query,
                            requested_model,
                            "remote",
                            &routed_label,
                            matched_rule,
                            StatusCode::GATEWAY_TIMEOUT.as_u16(),
                            done_elapsed,
                            is_stream,
                            is_web_search,
                            Some(msg.to_owned()),
                        );
                        return json_error(StatusCode::GATEWAY_TIMEOUT, msg);
                    }
                };
                let done_elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
                state.traffic.record(
                    "POST",
                    path_and_query,
                    requested_model,
                    "remote",
                    &routed_label,
                    matched_rule,
                    status.as_u16(),
                    done_elapsed,
                    is_stream,
                    is_web_search,
                    None,
                );
                if decoded.encoding == ContentEncodingKind::Unsupported {
                    warn!(
                        remote = %candidate.remote.id,
                        content_encoding = ?resp_headers.get_all(axum::http::header::CONTENT_ENCODING),
                        "unsupported content-encoding on remote response; passing through unmodified"
                    );
                    return build_passthrough_response(
                        status,
                        &resp_headers,
                        decoded.bytes,
                        decoded.encoding,
                        false,
                    );
                }
                let out = if wrap_cloud_code {
                    wrap_non_stream_cloud_code(&decoded.bytes)
                } else {
                    decoded.bytes
                };
                return Response::builder()
                    .status(status)
                    .header("content-type", "application/json")
                    .body(Body::from(out))
                    .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "response build failed"));
            }

            state.traffic.record(
                "POST",
                path_and_query,
                requested_model,
                "remote",
                &routed_label,
                matched_rule,
                status.as_u16(),
                elapsed,
                is_stream,
                is_web_search,
                None,
            );
            return stream_gemini_sse(resp, wrap_cloud_code, ttfb_timeout, gen_guard);
        }
    }

    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        "POST",
        path_and_query,
        requested_model,
        "remote",
        "fallback_exhausted",
        matched_rule,
        last_status.as_u16(),
        elapsed,
        is_stream,
        is_web_search,
        Some(last_error.clone()),
    );
    json_error(last_status, &last_error)
}

fn stream_gemini_sse(
    resp: reqwest::Response,
    wrap_cloud_code: bool,
    chunk_idle_timeout: Duration,
    gen_guard: crate::ActiveGenerationGuard,
) -> Response<Body> {
    // Passthrough SSE needs no extra background task or channel: stream directly inline.
    if !wrap_cloud_code {
        let stream = idle_timeout_stream(resp.bytes_stream(), chunk_idle_timeout, Some(gen_guard));
        return Response::builder()
            .status(StatusCode::OK)
            .header("content-type", "text/event-stream; charset=utf-8")
            .header("cache-control", "no-cache")
            .body(Body::from_stream(stream))
            .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "sse build failed"));
    }

    let (tx, rx) = mpsc::channel::<std::result::Result<Bytes, std::io::Error>>(32);
    let mut byte_stream = resp.bytes_stream();

    tokio::spawn(async move {
        let mut byte_buf: Vec<u8> = Vec::new();
        let mut pending_data: Vec<String> = Vec::new();
        let mut pending_data_bytes: usize = 0;
        loop {
            let next_item = tokio::select! {
                biased;
                () = tx.closed() => return,
                item = tokio::time::timeout(chunk_idle_timeout, byte_stream.next()) => item,
            };
            match next_item {
                Ok(Some(Ok(bytes))) => {
                    if byte_buf.len().saturating_add(bytes.len()) > MAX_JSON_BODY {
                        warn!("SSE line buffer exceeded 32 MiB limit");
                        let _ = tx
                            .send(Err(std::io::Error::other("SSE line buffer exceeded 32 MiB limit")))
                            .await;
                        return;
                    }
                    byte_buf.extend_from_slice(&bytes);
                    for raw_line in drain_sse_lines(&mut byte_buf) {
                        if let Some(rest) = raw_line.strip_prefix("data:") {
                            let part = rest.strip_prefix(' ').unwrap_or(rest);
                            if pending_data_bytes.saturating_add(part.len()) > MAX_JSON_BODY {
                                warn!("SSE event data buffer exceeded 32 MiB limit");
                                let _ = tx
                                    .send(Err(std::io::Error::other(
                                        "SSE event data buffer exceeded 32 MiB limit",
                                    )))
                                    .await;
                                return;
                            }
                            pending_data_bytes = pending_data_bytes.saturating_add(part.len());
                            pending_data.push(part.to_owned());
                            continue;
                        }
                        // Per WHATWG SSE spec, ONLY an empty line dispatches the accumulated event;
                        // comments (`:keepalive`), `event:`, `id:`, `retry:` do not prematurely flush `pending_data`.
                        if raw_line.is_empty() {
                            if !pending_data.is_empty() {
                                let mut out = transform_sse_event_data(&pending_data);
                                out.push('\n');
                                pending_data.clear();
                                pending_data_bytes = 0;
                                if tx.send(Ok(Bytes::from(out))).await.is_err() {
                                    return;
                                }
                            } else if tx.send(Ok(Bytes::from_static(b"\n"))).await.is_err() {
                                return;
                            }
                        } else if tx.send(Ok(Bytes::from(format!("{raw_line}\n")))).await.is_err() {
                            return;
                        }
                    }
                }
                Ok(Some(Err(err))) => {
                    let msg = err.without_url().to_string();
                    warn!(error = %msg, "SSE upstream stream terminated with error");
                    let _ = tx.send(Err(std::io::Error::other(msg))).await;
                    return;
                }
                Ok(None) => break,
                Err(_) => {
                    warn!("SSE upstream stream idle timeout");
                    let _ = tx
                        .send(Err(std::io::Error::new(
                            std::io::ErrorKind::TimedOut,
                            "upstream SSE stream idle timeout",
                        )))
                        .await;
                    return;
                }
            }
        }
        if !byte_buf.is_empty() {
            let decoded = String::from_utf8_lossy(&byte_buf);
            let line = decoded.trim_end_matches('\r');
            if let Some(rest) = line.strip_prefix("data:") {
                let part = rest.strip_prefix(' ').unwrap_or(rest);
                if pending_data_bytes.saturating_add(part.len()) <= MAX_JSON_BODY {
                    pending_data.push(part.to_owned());
                }
            } else if !line.trim().is_empty() {
                let _ = tx.send(Ok(Bytes::from(format!("{line}\n")))).await;
            }
        }
        if !pending_data.is_empty() {
            let mut out = transform_sse_event_data(&pending_data);
            // Terminate the final event with a blank line (`\n\n`) so SSE parsers dispatch it at EOF.
            out.push('\n');
            let _ = tx.send(Ok(Bytes::from(out))).await;
        }
    });

    let stream = futures_util::stream::unfold((rx, gen_guard), |(mut rx, guard)| async move {
        rx.recv().await.map(|item| (item, (rx, guard)))
    });

    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream; charset=utf-8")
        .header("cache-control", "no-cache")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "sse build failed"))
}

fn wrap_sse_json_value(val: Value, fallback_trimmed: &str) -> String {
    if val.get("response").is_some() {
        return match serde_json::to_string(&val) {
            Ok(s) => format!("data: {s}\n"),
            Err(_) => format!("data: {fallback_trimmed}\n"),
        };
    }
    let wrapped = json!({ "response": val });
    match serde_json::to_string(&wrapped) {
        Ok(s) => format!("data: {s}\n"),
        Err(_) => format!("data: {fallback_trimmed}\n"),
    }
}

/// Zero-DOM Cloud Code SSE wrapper for single-line JSON chunks: validates JSON and checks for
/// top-level `"response"` via `IgnoredAny`, then splices raw bytes directly with no AST allocation.
fn transform_single_sse_data(data: &str) -> String {
    let trimmed = data.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return format!("data: {trimmed}\n");
    }
    if trimmed.starts_with('{') {
        match serde_json::from_str::<EnvelopeProbe>(trimmed) {
            Ok(probe) if probe.response.is_some() => {
                let mut out = String::with_capacity(trimmed.len() + 7);
                out.push_str("data: ");
                out.push_str(trimmed);
                out.push('\n');
                return out;
            }
            Ok(_) => {
                let mut out = String::with_capacity(trimmed.len() + 20);
                out.push_str("data: {\"response\":");
                out.push_str(trimmed);
                out.push_str("}\n");
                return out;
            }
            Err(_) => return format!("data: {data}\n"),
        }
    }
    match serde_json::from_str::<serde::de::IgnoredAny>(trimmed) {
        Ok(_) => {
            let mut out = String::with_capacity(trimmed.len() + 20);
            out.push_str("data: {\"response\":");
            out.push_str(trimmed);
            out.push_str("}\n");
            out
        }
        Err(_) => format!("data: {data}\n"),
    }
}

/// Transform all `data:` lines belonging to a single SSE event:
/// - Single `data:` line: zero-DOM wrap into Cloud Code `{"response": ...}`.
/// - Multiple `data:` lines: first try parsing the `\n`-joined text as one multi-line JSON object;
///   if that fails (e.g. `data: {...}\ndata: [DONE]\n\n`), fall back to wrapping each line individually.
fn transform_sse_event_data(lines: &[String]) -> String {
    if lines.is_empty() {
        return String::new();
    }
    if lines.len() == 1 {
        return transform_single_sse_data(&lines[0]);
    }
    let joined = lines.join("\n");
    let trimmed = joined.trim();
    if !trimmed.is_empty()
        && trimmed != "[DONE]"
        && let Ok(val) = serde_json::from_str::<Value>(trimmed)
    {
        return wrap_sse_json_value(val, trimmed);
    }
    let mut out = String::with_capacity(joined.len() + lines.len() * 26);
    for (idx, seg) in lines.iter().enumerate() {
        if idx > 0 {
            // Separate distinct SSE events with a blank line per WHATWG SSE framing.
            out.push('\n');
        }
        out.push_str(&transform_single_sse_data(seg));
    }
    out
}

#[cfg(test)]
fn transform_sse_line(line: &str) -> String {
    let Some(data) = line.strip_prefix("data:") else {
        return format!("{line}\n");
    };
    let part = data.strip_prefix(' ').unwrap_or(data);
    transform_single_sse_data(part)
}

fn wrap_non_stream_cloud_code(raw: &[u8]) -> Vec<u8> {
    let Ok(text) = std::str::from_utf8(raw) else {
        return raw.to_vec();
    };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return raw.to_vec();
    }
    if trimmed.starts_with('{') {
        match serde_json::from_str::<EnvelopeProbe>(trimmed) {
            Ok(probe) if probe.response.is_some() => return raw.to_vec(),
            Ok(_) => {
                let mut out = Vec::with_capacity(trimmed.len() + 14);
                out.extend_from_slice(b"{\"response\":");
                out.extend_from_slice(trimmed.as_bytes());
                out.push(b'}');
                return out;
            }
            Err(_) => return raw.to_vec(),
        }
    }
    if serde_json::from_str::<serde::de::IgnoredAny>(trimmed).is_ok() {
        let mut out = Vec::with_capacity(trimmed.len() + 14);
        out.extend_from_slice(b"{\"response\":");
        out.extend_from_slice(trimmed.as_bytes());
        out.push(b'}');
        return out;
    }
    raw.to_vec()
}

#[allow(clippy::too_many_arguments)]
async fn stream_account_passthrough(
    state: Arc<AppState>,
    cfg: &BridgeConfig,
    upstreams: &[&str],
    is_cloud_code: bool,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    requested_model: &str,
    matched_rule: Option<String>,
    is_stream: bool,
    is_web_search: bool,
    started: Instant,
    gen_guard: crate::ActiveGenerationGuard,
) -> Response<Body> {
    let idle_timeout = Duration::from_secs(cfg.server.upstream_timeout_sec.max(15));
    let (resp, origin) = match send_upstream(
        &state.http,
        upstreams,
        method,
        path_and_query,
        headers,
        &body,
        true,
        Some(idle_timeout),
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => {
            let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
            state.traffic.record(
                method.as_str(),
                path_and_query,
                requested_model,
                "account",
                "google_account",
                matched_rule,
                502,
                elapsed,
                is_stream,
                is_web_search,
                Some(err.clone()),
            );
            return json_error(StatusCode::BAD_GATEWAY, &format!("google upstream error: {err}"));
        }
    };
    if is_cloud_code && resp.status().is_success() {
        state.set_preferred_cloud_code(&origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        method.as_str(),
        path_and_query,
        requested_model,
        "account",
        "google_account",
        matched_rule,
        status.as_u16(),
        elapsed,
        is_stream,
        is_web_search,
        if status.is_success() {
            None
        } else {
            Some(format!("HTTP {}", status.as_u16()))
        },
    );

    let stream = idle_timeout_stream(resp.bytes_stream(), idle_timeout, Some(gen_guard));
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), &resp_headers, false, false);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "stream build failed"))
}

async fn passthrough_upstreams(
    state: &Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    origins: &[&str],
    label: &str,
) -> Response<Body> {
    let cc_upstreams = state.cloud_code_upstreams();
    let is_cloud_code = label == "cloud_code";
    let upstreams: &[&str] = if is_cloud_code {
        &cc_upstreams
    } else {
        origins
    };
    let idle_timeout = Duration::from_secs(state.config_snapshot().server.upstream_timeout_sec.max(15));

    let (resp, origin) = match send_upstream(
        &state.http,
        upstreams,
        method,
        path_and_query,
        headers,
        &body,
        true,
        Some(idle_timeout),
    )
    .await
    {
        Ok(pair) => pair,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("{label} upstream error: {err}")),
    };
    if is_cloud_code && resp.status().is_success() {
        state.set_preferred_cloud_code(&origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let stream = idle_timeout_stream(resp.bytes_stream(), idle_timeout, None);
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), &resp_headers, false, false);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "passthrough build failed"))
}

fn idle_timeout_stream<S>(
    inner: S,
    idle_timeout: Duration,
    gen_guard: Option<crate::ActiveGenerationGuard>,
) -> impl futures_util::Stream<Item = std::result::Result<Bytes, std::io::Error>> + Send + 'static
where
    S: futures_util::Stream<Item = std::result::Result<Bytes, reqwest::Error>> + Unpin + Send + 'static,
{
    futures_util::stream::unfold(
        (inner, idle_timeout, false, gen_guard),
        |(mut s, timeout, done, guard)| async move {
            if done {
                return None;
            }
            match tokio::time::timeout(timeout, s.next()).await {
                Ok(Some(Ok(bytes))) => Some((Ok(bytes), (s, timeout, false, guard))),
                Ok(Some(Err(err))) => Some((
                    Err(std::io::Error::other(err.without_url().to_string())),
                    (s, timeout, true, guard),
                )),
                Ok(None) => None,
                Err(_) => Some((
                    Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "upstream response stream idle timeout",
                    )),
                    (s, timeout, true, guard),
                )),
            }
        },
    )
}

fn collect_connection_hop_headers(headers: &HeaderMap) -> Vec<String> {
    let mut out = Vec::new();
    for val in headers.get_all(axum::http::header::CONNECTION) {
        if let Ok(raw) = val.to_str() {
            for token in raw.split(',') {
                let clean = token.trim().to_ascii_lowercase();
                if !clean.is_empty() {
                    out.push(clean);
                }
            }
        }
    }
    out
}

fn should_strip_upstream_header(lower: &str, connection_hops: &[String], preserve_encoding: bool) -> bool {
    if matches!(
        lower,
        "host"
            | "connection"
            | "content-length"
            | "transfer-encoding"
            | "keep-alive"
            | "upgrade"
            | "te"
            | "trailers"
            | "cookie"
            | "origin"
            | "referer"
            | "forwarded"
            | "via"
            | "x-real-ip"
            | "x-session-id"
            | "x-parent-session-id"
            | "x-conversation-id"
            | "x-agy-bridge"
    ) {
        return true;
    }
    if lower.starts_with("proxy-")
        || lower.starts_with("x-forwarded-")
        || lower.starts_with("x-agy-bridge-")
    {
        return true;
    }
    if !preserve_encoding && lower == "accept-encoding" {
        return true;
    }
    connection_hops.iter().any(|h| h == lower)
}

#[allow(clippy::too_many_arguments)]
async fn send_upstream(
    client: &reqwest::Client,
    upstreams: &[&str],
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: &Bytes,
    preserve_encoding: bool,
    header_timeout: Option<Duration>,
) -> std::result::Result<(reqwest::Response, String), String> {
    let mut last_err = String::from("no upstream configured");
    let mut last_resp: Option<(reqwest::Response, String)> = None;
    let connection_hops = collect_connection_hop_headers(headers);

    for (idx, origin) in upstreams.iter().enumerate() {
        let target = format!("{}{}", origin.trim_end_matches('/'), path_and_query);
        let mut req_builder = client.request(method.clone(), &target);

        for (name, value) in headers {
            // `http::HeaderName::as_str()` is always lowercase by invariant.
            let lower = name.as_str();
            if should_strip_upstream_header(lower, &connection_hops, preserve_encoding) {
                continue;
            }
            req_builder = req_builder.header(name, value);
        }
        if !body.is_empty() {
            req_builder = req_builder.body(body.clone());
        }

        let send_result = match header_timeout {
            Some(t) => match tokio::time::timeout(t, req_builder.send()).await {
                Ok(res) => res,
                Err(_) => {
                    last_err = format!("upstream timed out after {}s", t.as_secs());
                    continue;
                }
            },
            None => req_builder.send().await,
        };

        match send_result {
            Ok(resp) => {
                let status = resp.status();
                let retryable = idx + 1 < upstreams.len()
                    && (status == StatusCode::UNAUTHORIZED
                        || status == StatusCode::FORBIDDEN
                        || status == StatusCode::NOT_FOUND
                        || status.is_server_error());
                if retryable {
                    last_resp = Some((resp, (*origin).to_owned()));
                    continue;
                }
                return Ok((resp, (*origin).to_owned()));
            }
            Err(err) => {
                last_err = err.without_url().to_string();
            }
        }
    }

    if let Some(pair) = last_resp {
        return Ok(pair);
    }
    Err(last_err)
}

/// Read an HTTP response body while enforcing a strict upper byte limit to prevent OOM.
///
/// # Errors
/// Returns an error string if the response exceeds `max_bytes` or encounters a transport error.
pub async fn read_bounded_bytes(
    resp: reqwest::Response,
    max_bytes: usize,
) -> std::result::Result<Vec<u8>, String> {
    let initial_cap = if let Some(len) = resp.content_length() {
        if len > max_bytes as u64 {
            return Err(format!("response exceeded {max_bytes} byte limit"));
        }
        usize::try_from(len).unwrap_or(0).min(1024 * 1024)
    } else {
        0
    };
    let mut stream = resp.bytes_stream();
    let mut out = Vec::with_capacity(initial_cap);
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| e.without_url().to_string())?;
        if out.len().saturating_add(bytes.len()) > max_bytes {
            return Err(format!("response exceeded {max_bytes} byte limit"));
        }
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContentEncodingKind {
    NoneOrIdentity,
    Gzip,
    Unsupported,
}

fn classify_content_encoding(headers: &reqwest::header::HeaderMap) -> ContentEncodingKind {
    let mut saw_gzip = false;
    for val in headers.get_all(axum::http::header::CONTENT_ENCODING) {
        let Ok(raw) = val.to_str() else {
            return ContentEncodingKind::Unsupported;
        };
        for token in raw.split(',') {
            let clean = token.trim();
            if clean.is_empty() || clean.eq_ignore_ascii_case("identity") {
                continue;
            }
            if clean.eq_ignore_ascii_case("gzip") && !saw_gzip {
                saw_gzip = true;
            } else {
                return ContentEncodingKind::Unsupported;
            }
        }
    }
    if saw_gzip {
        ContentEncodingKind::Gzip
    } else {
        ContentEncodingKind::NoneOrIdentity
    }
}

struct DecodedBody {
    bytes: Vec<u8>,
    encoding: ContentEncodingKind,
}

enum ReadBodyError {
    Timeout,
    Failed(String),
}

async fn read_decompressed_with_timeout(
    resp: reqwest::Response,
    max_bytes: usize,
    timeout: Duration,
) -> std::result::Result<DecodedBody, ReadBodyError> {
    let encoding = classify_content_encoding(resp.headers());
    let bytes = tokio::time::timeout(timeout, read_bounded_bytes(resp, max_bytes))
        .await
        .map_err(|_| ReadBodyError::Timeout)?
        .map_err(ReadBodyError::Failed)?;
    if encoding != ContentEncodingKind::Gzip {
        return Ok(DecodedBody { bytes, encoding });
    }
    let decoded = tokio::task::spawn_blocking(move || -> std::result::Result<Vec<u8>, String> {
        let mut decoder = GzDecoder::new(bytes.as_slice()).take((max_bytes + 1) as u64);
        let mut out = Vec::new();
        decoder.read_to_end(&mut out).map_err(|e| e.to_string())?;
        if out.len() > max_bytes {
            return Err(format!("decompressed response exceeded {max_bytes} byte limit"));
        }
        Ok(out)
    })
    .await
    .map_err(|e| ReadBodyError::Failed(format!("gzip task failed: {e}")))?
    .map_err(ReadBodyError::Failed)?;
    Ok(DecodedBody {
        bytes: decoded,
        encoding: ContentEncodingKind::Gzip,
    })
}

async fn read_decompressed(resp: reqwest::Response) -> std::result::Result<DecodedBody, String> {
    read_decompressed_with_timeout(resp, MAX_JSON_BODY, Duration::from_secs(30))
        .await
        .map_err(|err| match err {
            ReadBodyError::Timeout => "upstream response body read timed out".to_owned(),
            ReadBodyError::Failed(msg) => msg,
        })
}

fn build_passthrough_response(
    status: StatusCode,
    upstream_headers: &reqwest::header::HeaderMap,
    body: Vec<u8>,
    encoding: ContentEncodingKind,
    body_mutated: bool,
) -> Response<Body> {
    let preserve_encoding = encoding == ContentEncodingKind::Unsupported;
    let strip_encoding = !preserve_encoding;
    let strip_body_hashes = body_mutated || encoding == ContentEncodingKind::Gzip;
    let mut builder = Response::builder().status(status);
    copy_response_headers(
        builder.headers_mut(),
        upstream_headers,
        strip_encoding,
        strip_body_hashes,
    );
    if let Some(hdrs) = builder.headers_mut()
        && !preserve_encoding
        && (body_mutated || !hdrs.contains_key(axum::http::header::CONTENT_TYPE))
    {
        hdrs.insert(
            HeaderName::from_static("content-type"),
            HeaderValue::from_static("application/json"),
        );
    }
    builder
        .body(Body::from(body))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "response error"))
}

fn copy_response_headers(
    dst: Option<&mut HeaderMap>,
    src: &reqwest::header::HeaderMap,
    strip_encoding: bool,
    strip_body_hashes: bool,
) {
    let Some(dst) = dst else {
        return;
    };
    let conn_hops = collect_connection_hop_headers(src);
    for (name, value) in src {
        // `http::HeaderName::as_str()` is always lowercase by invariant.
        let lower = name.as_str();
        if matches!(
            lower,
            "connection"
                | "content-length"
                | "transfer-encoding"
                | "keep-alive"
                | "upgrade"
                | "te"
                | "trailers"
        ) || lower.starts_with("proxy-")
            || conn_hops.iter().any(|h| h == lower)
        {
            continue;
        }
        if strip_encoding && lower == "content-encoding" {
            continue;
        }
        if strip_body_hashes
            && matches!(
                lower,
                "etag"
                    | "content-md5"
                    | "digest"
                    | "content-digest"
                    | "x-goog-hash"
                    | "alt-svc"
            )
        {
            continue;
        }
        dst.append(name.clone(), value.clone());
    }
}

/// Build a remote Gemini REST action URL (`/v1beta/models/<model>:<action>[?<query>]`).
#[must_use]
pub fn build_gemini_action_url(
    remote: &RemoteConfig,
    upstream_model: &str,
    action: &str,
    query: Option<&str>,
) -> String {
    let base = remote.base_url.trim().trim_end_matches('/');
    let prefix = if base.ends_with("/models") {
        base.trim_end_matches("/models").to_owned()
    } else if base.ends_with("/v1beta") || base.ends_with("/v1") {
        base.to_owned()
    } else {
        format!("{base}/v1beta")
    };
    let model = upstream_model.trim().trim_start_matches("models/");
    match query.filter(|q| !q.is_empty()) {
        Some(q) => format!("{prefix}/models/{model}:{action}?{q}"),
        None => format!("{prefix}/models/{model}:{action}"),
    }
}

/// Build the exact Gemini `/v1beta/models/<model>:streamGenerateContent?alt=sse` URL for a remote.
#[must_use]
pub fn build_gemini_url(remote: &RemoteConfig, upstream_model: &str, is_stream: bool) -> String {
    if is_stream {
        build_gemini_action_url(remote, upstream_model, "streamGenerateContent", Some("alt=sse"))
    } else {
        build_gemini_action_url(remote, upstream_model, "generateContent", None)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SessionMeta {
    session_id: Option<String>,
    parent_session_id: Option<String>,
    conversation_id: Option<String>,
    request_type: Option<String>,
    goog_request_reason: Option<String>,
    vertex_shared_request_type: Option<String>,
}

impl SessionMeta {
    fn boundary_keys(&self) -> Vec<&str> {
        let mut keys = Vec::with_capacity(3);
        if let Some(ref s) = self.session_id {
            keys.push(s.as_str());
        }
        if let Some(ref c) = self.conversation_id
            && !keys.contains(&c.as_str())
        {
            keys.push(c.as_str());
        }
        if let Some(ref p) = self.parent_session_id
            && !keys.contains(&p.as_str())
        {
            keys.push(p.as_str());
        }
        keys
    }

    /// Strip session/conversation affinity identifiers (used for background utility models
    /// tagged `bg` such as `flash-lite`, `tab_*`, `-tiered`, etc.) so ephemeral background
    /// calls never bind or poison the main chat session's upstream CPA auth affinity.
    fn without_session_affinity(&self) -> Self {
        Self {
            session_id: None,
            parent_session_id: None,
            conversation_id: None,
            request_type: self.request_type.clone(),
            goog_request_reason: self.goog_request_reason.clone(),
            vertex_shared_request_type: self.vertex_shared_request_type.clone(),
        }
    }

    /// Derive the effective session metadata for a remote candidate:
    /// - Background-tagged models omit `x-session-id`, `x-parent-session-id`, and `x-conversation-id`.
    /// - Cross-remote failovers derive a remote-scoped session identity.
    /// - Primary chat/agent models keep their full session metadata intact.
    fn for_remote_candidate(
        &self,
        requested_model: &str,
        candidate_upstream_model: &str,
        switched_remote: bool,
        remote_id: &str,
    ) -> Self {
        if is_background_model(requested_model) || is_background_model(candidate_upstream_model) {
            self.without_session_affinity()
        } else if switched_remote {
            self.scoped_for_remote(remote_id)
        } else {
            self.clone()
        }
    }

    /// Derive a remote-scoped session identity when failing over across distinct remotes
    /// so Remote B never receives Remote A's raw session/conversation identifiers.
    fn scoped_for_remote(&self, remote_id: &str) -> Self {
        let derive = |raw: &str| -> String {
            let h = fnv1a_64(&[remote_id.as_bytes(), b"|", raw.as_bytes()]);
            format!("r-{h:016x}")
        };
        Self {
            session_id: self.session_id.as_deref().map(derive),
            parent_session_id: self.parent_session_id.as_deref().map(derive),
            conversation_id: self.conversation_id.as_deref().map(derive),
            request_type: self.request_type.clone(),
            goog_request_reason: self.goog_request_reason.clone(),
            vertex_shared_request_type: self.vertex_shared_request_type.clone(),
        }
    }
}

fn sanitize_header_id(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 128 {
        return None;
    }
    if trimmed.bytes().all(|b| (0x21..=0x7E).contains(&b)) {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn sanitize_header_value(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 256 {
        return None;
    }
    if trimmed.bytes().all(|b| (0x20..=0x7E).contains(&b)) {
        Some(trimmed.to_owned())
    } else {
        None
    }
}

fn hash_antigravity_cascade_session_id(cascade_id: &str) -> String {
    (fnv1a_64(&[cascade_id.as_bytes()]) as i64).to_string()
}

fn is_verified_antigravity_fnv_alias(cascade_id: &str, candidate_session_id: &str) -> bool {
    if cascade_id.is_empty()
        || candidate_session_id.is_empty()
        || cascade_id == candidate_session_id
    {
        return false;
    }
    if hash_antigravity_cascade_session_id(cascade_id) == candidate_session_id {
        return true;
    }
    if cascade_id.contains(':') {
        let sanitized = cascade_id.replace(':', "-");
        return hash_antigravity_cascade_session_id(&sanitized) == candidate_session_id;
    }
    false
}

fn looks_like_signed_i64(raw: &str) -> bool {
    let digits = raw.strip_prefix('-').unwrap_or(raw);
    !digits.is_empty() && digits.len() <= 20 && digits.bytes().all(|b| b.is_ascii_digit())
}

#[cfg(test)]
fn extract_session_meta(parsed: &Value, headers: &HeaderMap) -> SessionMeta {
    extract_session_meta_with_state(parsed, headers, None)
}

fn extract_session_meta_with_state(
    parsed: &Value,
    headers: &HeaderMap,
    state: Option<&AppState>,
) -> SessionMeta {
    let lookup_str = |key: &str| -> Option<String> {
        parsed
            .get(key)
            .and_then(Value::as_str)
            .or_else(|| {
                parsed
                    .get("request")
                    .and_then(|r| r.get(key))
                    .and_then(Value::as_str)
            })
            .and_then(sanitize_header_id)
    };
    let lookup_label = |key: &str| -> Option<String> {
        parsed
            .get("request")
            .and_then(|r| r.get("labels"))
            .and_then(|l| l.get(key))
            .and_then(Value::as_str)
            .or_else(|| {
                parsed
                    .get("labels")
                    .and_then(|l| l.get(key))
                    .and_then(Value::as_str)
            })
            .and_then(sanitize_header_id)
    };
    let header_id = |name: &str| -> Option<String> {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(sanitize_header_id)
    };
    let header_val = |name: &str| -> Option<String> {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .and_then(sanitize_header_value)
    };

    let cascade_id = lookup_label("cascade_id");
    let root_cascade_id = lookup_label("root_cascade_id");
    let parent_cascade_id = lookup_label("parent_cascade_id");
    let body_session_id = lookup_str("sessionId")
        .or_else(|| lookup_str("session_id"))
        .or_else(|| lookup_str("sessionID"));

    if let (Some(st), Some(casc), Some(sid)) =
        (state, cascade_id.as_deref(), body_session_id.as_deref())
        && is_verified_antigravity_fnv_alias(casc, sid)
    {
        st.record_cascade_fnv_alias(sid, casc);
    }

    // Never use per-turn `userPromptId` as `conversation_id` — it mutates every turn and
    // breaks CPA session affinity across multi-turn conversations.
    let conversation_id = lookup_str("conversationId")
        .or_else(|| lookup_str("conversation_id"))
        .or_else(|| lookup_str("conversationID"))
        .or_else(|| root_cascade_id.clone())
        .or_else(|| header_id("x-conversation-id"));

    let explicit_header_session = header_id("x-http-session-id")
        .or_else(|| header_id("x-session-id"))
        .or_else(|| header_id("x-session-affinity"))
        .or_else(|| header_id("x-antigravity-session-id"));

    let resolved_body_session = body_session_id.map(|sid| {
        if let Some(root) = root_cascade_id.as_deref()
            && is_verified_antigravity_fnv_alias(root, &sid)
        {
            return root.to_owned();
        }
        if let Some(st) = state
            && looks_like_signed_i64(&sid)
            && let Some(canonical) = st.resolve_cascade_fnv_alias(&sid)
        {
            return canonical;
        }
        sid
    });

    // Prefer explicit session headers, then canonical Antigravity `labels.cascade_id` BEFORE
    // numeric FNV-1a64 `sessionId` (matching CLIProxyAPI), so root turns never self-parent
    // against `root_cascade_id` and subagent `parent_cascade_id` matches the parent's UUID.
    let root_as_parent = root_cascade_id
        .as_deref()
        .filter(|root| {
            cascade_id.as_deref() != Some(*root)
                && resolved_body_session.as_deref() != Some(*root)
        })
        .map(ToOwned::to_owned);
    let session_id = explicit_header_session
        .or(cascade_id)
        .or(resolved_body_session)
        .or_else(|| conversation_id.clone());
    let parent_session_id = header_id("x-parent-session-id")
        .or_else(|| header_id("x-parent-id"))
        .or_else(|| lookup_str("parentSessionId"))
        .or_else(|| lookup_str("parent_session_id"))
        .or_else(|| lookup_str("parentSessionID"))
        .or(parent_cascade_id)
        .or(root_as_parent)
        .filter(|parent| session_id.as_deref() != Some(parent.as_str()));
    let request_type = parsed
        .get("requestType")
        .or_else(|| parsed.get("request_type"))
        .and_then(Value::as_str)
        .and_then(sanitize_header_id);
    let goog_request_reason = header_val("x-goog-request-reason");
    let vertex_shared_request_type = header_val("x-vertex-ai-llm-shared-request-type");

    SessionMeta {
        session_id,
        parent_session_id,
        conversation_id,
        request_type,
        goog_request_reason,
        vertex_shared_request_type,
    }
}

/// Return `true` when `raw_url` targets a Google API host (`googleapis.com` or `*.googleapis.com`).
#[must_use]
pub fn is_google_api_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    lower == "googleapis.com" || lower.ends_with(".googleapis.com")
}

fn is_loopback_host_name(raw_host: &str) -> bool {
    let clean_host = raw_host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    clean_host.eq_ignore_ascii_case("127.0.0.1")
        || clean_host.eq_ignore_ascii_case("localhost")
        || clean_host == "::1"
}

/// Return `true` when `raw_url` points back at `agy-bridge`'s own loopback listening port.
#[must_use]
pub fn is_self_loop_url(raw_url: &str, bound_port: u16) -> bool {
    if bound_port == 0 {
        return false;
    }
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let clean = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .trim_end_matches('.');
    let is_loopback = is_loopback_host_name(host)
        || clean.parse::<std::net::IpAddr>().is_ok_and(|ip| match ip {
            std::net::IpAddr::V4(v4) => v4.is_loopback() || v4.is_unspecified(),
            std::net::IpAddr::V6(v6) => {
                if v6.is_loopback() || v6.is_unspecified() {
                    return true;
                }
                if let [0, 0, 0, 0, 0, 0xffff, hi, lo] = v6.segments() {
                    let [a, b] = hi.to_be_bytes();
                    let [c, d] = lo.to_be_bytes();
                    let v4 = std::net::Ipv4Addr::new(a, b, c, d);
                    return v4.is_loopback() || v4.is_unspecified();
                }
                false
            }
        });
    is_loopback && parsed.port_or_known_default() == Some(bound_port)
}

/// Redact credential-bearing query parameters (`key`, `api_key`, `token`, `access_token`, etc.)
/// before writing a request path to telemetry or runtime logs.
#[must_use]
pub fn redact_path_query(path_and_query: &str) -> String {
    let Some((path, query)) = path_and_query.split_once('?') else {
        return path_and_query.to_owned();
    };
    let mut parts = Vec::new();
    for pair in query.split('&') {
        if let Some((k, _)) = pair.split_once('=') {
            let lower = k.trim().to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "key" | "api_key" | "apikey" | "token" | "access_token" | "auth" | "secret" | "code" | "k"
            ) {
                parts.push(format!("{k}=[redacted]"));
                continue;
            }
        }
        parts.push(pair.to_owned());
    }
    format!("{path}?{}", parts.join("&"))
}

fn fnv1a_64(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for &b in *part {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

fn authorization_fingerprint(headers: &HeaderMap) -> u64 {
    let Some(val) = headers.get(axum::http::header::AUTHORIZATION) else {
        return 0;
    };
    fnv1a_64(&[val.as_bytes()])
}

fn non_empty_trimmed_str(val: Option<&Value>) -> Option<&str> {
    val.and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn extract_model_from_json(parsed: &Value) -> Option<String> {
    let candidates = [
        parsed.get("model"),
        parsed.get("modelId"),
        parsed.get("model_id"),
        parsed.get("aicode").and_then(|a| a.get("experience")),
        parsed.get("request").and_then(|r| r.get("model")),
        parsed.get("request").and_then(|r| r.get("modelId")),
        parsed.get("request").and_then(|r| r.get("model_id")),
        parsed
            .get("request")
            .and_then(|r| r.get("aicode"))
            .and_then(|a| a.get("experience")),
        parsed
            .get("generateContentRequest")
            .and_then(|r| r.get("model")),
        parsed
            .get("generateContentRequest")
            .and_then(|r| r.get("aicode"))
            .and_then(|a| a.get("experience")),
        parsed
            .get("generate_content_request")
            .and_then(|r| r.get("model")),
        parsed
            .get("generate_content_request")
            .and_then(|r| r.get("aicode"))
            .and_then(|a| a.get("experience")),
    ];
    candidates
        .into_iter()
        .find_map(non_empty_trimmed_str)
        .map(ToOwned::to_owned)
}

fn body_has_synthetic_model(state: &AppState, body: &[u8]) -> bool {
    if body.is_empty() {
        return false;
    }
    let Ok(val) = serde_json::from_slice::<Value>(body) else {
        return false;
    };
    let Some(model) = extract_model_from_json(&val) else {
        return false;
    };
    resolve_slot_and_synthetic(state, &model).2
}

fn path_has_synthetic_model(state: &AppState, path: &str) -> bool {
    let norm = normalize_route_path(path);
    let rest = norm
        .strip_prefix("/v1beta/models/")
        .or_else(|| norm.strip_prefix("/v1/models/"))
        .or_else(|| norm.rsplit_once("/models/").map(|(_, after)| after));
    let Some(rest) = rest else {
        return false;
    };
    let raw_model = rest
        .rsplit_once(':')
        .map_or(rest, |(m, _)| m)
        .split('/')
        .next()
        .unwrap_or("");
    let decoded = percent_decode_once(raw_model);
    let model = decoded.trim();
    !model.is_empty() && resolve_slot_and_synthetic(state, model).2
}

fn is_bridge_synthetic_placeholder_id(requested: &str, is_native_upstream: bool) -> bool {
    let clean = crate::routing::strip_models_prefix(requested);
    let lower = clean.to_ascii_lowercase();
    if lower.starts_with("custom-") {
        return true;
    }
    if !is_native_upstream
        && let Some(num_str) = lower.strip_prefix("model_placeholder_m")
        && let Ok(num) = num_str.parse::<u32>()
        && crate::catalog::PLACEHOLDER_RANGES
            .iter()
            .any(|&(lo, hi)| (lo..=hi).contains(&num))
    {
        return true;
    }
    false
}

/// Resolve the placeholder slot target `(base_model_id, optional_thinking_level, is_synthetic)`
/// under a single read lock.
fn resolve_slot_and_synthetic(
    state: &AppState,
    requested: &str,
) -> (Option<String>, Option<String>, bool) {
    let (raw_target, ever_assigned, is_native_upstream) = state.resolve_slot_info(requested);
    let is_synthetic = raw_target.is_some()
        || ever_assigned
        || is_bridge_synthetic_placeholder_id(requested, is_native_upstream);
    let (base_model, thinking_level) = match raw_target {
        Some(raw) => {
            let (base, level) = crate::catalog::decode_slot_target(&raw);
            (Some(base.to_owned()), level.map(ToOwned::to_owned))
        }
        None => (None, None),
    };
    (base_model, thinking_level, is_synthetic)
}

/// Ensure `generationConfig.thinkingConfig.thinkingLevel` matches the synthetic effort slot
/// selected by the user in Antigravity before forwarding to CLIProxyAPI / Gemini remotes.
fn apply_thinking_level_override(gemini_payload: &mut Value, level: &str) {
    let Some(root) = gemini_payload.as_object_mut() else {
        return;
    };
    if !root.contains_key("generationConfig")
        && let Some(snake) = root.remove("generation_config")
    {
        root.insert("generationConfig".to_owned(), snake);
    } else {
        root.remove("generation_config");
    }
    let gen_cfg = root
        .entry("generationConfig")
        .or_insert_with(|| json!({}));
    if !gen_cfg.is_object() {
        *gen_cfg = json!({});
    }
    let Some(gen_obj) = gen_cfg.as_object_mut() else {
        return;
    };
    if !gen_obj.contains_key("thinkingConfig")
        && let Some(snake) = gen_obj.remove("thinking_config")
    {
        gen_obj.insert("thinkingConfig".to_owned(), snake);
    } else {
        gen_obj.remove("thinking_config");
    }
    let tc = gen_obj
        .entry("thinkingConfig")
        .or_insert_with(|| json!({}));
    if !tc.is_object() {
        *tc = json!({});
    }
    if let Some(tc_obj) = tc.as_object_mut() {
        tc_obj.remove("thinkingBudget");
        tc_obj.remove("thinking_budget");
        tc_obj.remove("thinking_level");
        tc_obj.insert(
            "thinkingLevel".to_owned(),
            Value::String(level.trim().to_ascii_uppercase()),
        );
        if !tc_obj.contains_key("includeThoughts") && !tc_obj.contains_key("include_thoughts") {
            tc_obj.insert("includeThoughts".to_owned(), Value::Bool(true));
        }
    }
}

pub(crate) fn apply_remote_headers(
    mut req_builder: reqwest::RequestBuilder,
    remote: &RemoteConfig,
    session: Option<&SessionMeta>,
) -> reqwest::RequestBuilder {
    let is_google = is_google_api_url(&remote.base_url);
    let mut has_goog_api_key_hdr = false;
    let mut has_auth_hdr = false;
    let mut has_session_hdr = false;
    let mut has_parent_session_hdr = false;
    let mut has_conv_hdr = false;
    let mut has_bridge_client_hdr = false;
    let mut has_bridge_req_type_hdr = false;
    let mut has_goog_reason_hdr = false;
    let mut has_vertex_shared_hdr = false;
    for (k, v) in &remote.custom_headers {
        let key = k.trim();
        if key.is_empty()
            || key.eq_ignore_ascii_case("host")
            || key.eq_ignore_ascii_case("content-length")
            || key.eq_ignore_ascii_case("content-type")
            || key.eq_ignore_ascii_case("accept-encoding")
        {
            continue;
        }
        if key.eq_ignore_ascii_case("x-goog-api-key") {
            has_goog_api_key_hdr = true;
        } else if key.eq_ignore_ascii_case("authorization") {
            has_auth_hdr = true;
        } else if key.eq_ignore_ascii_case("x-session-id") {
            has_session_hdr = true;
        } else if key.eq_ignore_ascii_case("x-parent-session-id") {
            has_parent_session_hdr = true;
        } else if key.eq_ignore_ascii_case("x-conversation-id") {
            has_conv_hdr = true;
        } else if key.eq_ignore_ascii_case("x-agy-bridge-client") {
            has_bridge_client_hdr = true;
        } else if key.eq_ignore_ascii_case("x-agy-bridge-request-type") {
            has_bridge_req_type_hdr = true;
        } else if key.eq_ignore_ascii_case("x-goog-request-reason") {
            has_goog_reason_hdr = true;
        } else if key.eq_ignore_ascii_case("x-vertex-ai-llm-shared-request-type") {
            has_vertex_shared_hdr = true;
        }
        req_builder = req_builder.header(key, v.trim());
    }
    if !remote.api_key.trim().is_empty() {
        match remote.auth_style {
            AuthStyle::GoogApiKey if !has_goog_api_key_hdr => {
                req_builder = req_builder.header("x-goog-api-key", remote.api_key.trim());
            }
            AuthStyle::Bearer if !has_auth_hdr => {
                req_builder = req_builder.header(
                    "authorization",
                    format!("Bearer {}", remote.api_key.trim()),
                );
            }
            _ => {}
        }
    }
    if !is_google && !has_bridge_client_hdr {
        req_builder = req_builder.header("x-agy-bridge-client", BRIDGE_CLIENT_HEADER);
    }
    if let Some(meta) = session
        && !is_google
    {
        if !has_session_hdr
            && let Some(ref sid) = meta.session_id
        {
            req_builder = req_builder.header("x-session-id", sid);
        }
        if !has_parent_session_hdr
            && let Some(ref psid) = meta.parent_session_id
        {
            req_builder = req_builder.header("x-parent-session-id", psid);
        }
        if !has_conv_hdr
            && let Some(ref cid) = meta.conversation_id
        {
            req_builder = req_builder.header("x-conversation-id", cid);
        }
        if !has_bridge_req_type_hdr
            && let Some(ref rtype) = meta.request_type
        {
            req_builder = req_builder.header("x-agy-bridge-request-type", rtype);
        }
        if !has_goog_reason_hdr
            && let Some(ref reason) = meta.goog_request_reason
        {
            req_builder = req_builder.header("x-goog-request-reason", reason);
        }
        if !has_vertex_shared_hdr
            && let Some(ref shared_type) = meta.vertex_shared_request_type
        {
            req_builder = req_builder.header("x-vertex-ai-llm-shared-request-type", shared_type);
        }
    }
    req_builder
}

fn jittered_retry_delay() -> Duration {
    Duration::from_millis(150 + (rand::random::<u64>() % 200))
}

fn is_same_candidate_retryable_status(status: StatusCode) -> bool {
    status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error()
}

fn is_retryable_remote_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    ) || status.is_server_error()
}

fn drain_sse_lines(buf: &mut Vec<u8>) -> Vec<String> {
    let mut lines = Vec::new();
    let mut start = 0usize;
    while let Some(rel) = buf[start..].iter().position(|&b| b == b'\n') {
        let end = start + rel;
        let line_end = if end > start && buf[end - 1] == b'\r' {
            end - 1
        } else {
            end
        };
        lines.push(String::from_utf8_lossy(&buf[start..line_end]).into_owned());
        start = end + 1;
    }
    if start > 0 {
        buf.drain(..start);
        if buf.is_empty() && buf.capacity() > 64 * 1024 {
            buf.shrink_to(16 * 1024);
        }
    }
    lines
}

/// Detect whether a Cloud Code or Gemini request represents a Web Search grounding turn.
#[must_use]
pub fn detect_web_search(body: &Value) -> bool {
    if body
        .get("requestType")
        .or_else(|| body.get("request_type"))
        .and_then(Value::as_str)
        .is_some_and(|t| t.eq_ignore_ascii_case("web_search"))
    {
        return true;
    }
    let inner = body.get("request").unwrap_or(body);
    let Some(tools) = inner.get("tools").and_then(Value::as_array) else {
        return false;
    };
    tools.iter().any(|tool| {
        tool.get("googleSearch").is_some()
            || tool.get("google_search").is_some()
            || tool.get("googleSearchRetrieval").is_some()
            || tool.get("google_search_retrieval").is_some()
    })
}

fn has_synced_model_for_native(cfg: &BridgeConfig, native_id: &str) -> bool {
    let clean = native_id.trim().trim_start_matches("models/");
    if clean.is_empty()
        || clean.eq_ignore_ascii_case("unknown")
        || clean.to_ascii_lowercase().starts_with("custom-")
    {
        return true;
    }
    cfg.models.iter().any(|m| {
        (m.enabled || m.disabled_reason == Some(ModelDisableReason::User))
            && cfg.remotes.iter().any(|r| r.enabled && r.id == m.remote_id)
            && m.upstream_model
                .trim()
                .trim_start_matches("models/")
                .eq_ignore_ascii_case(clean)
    })
}

/// Scrub cryptographic `thoughtSignature` / `thought_signature` tokens and Google-account-owned
/// `fileData.fileUri` references when a conversation crosses a trust boundary (`Account <-> Remote`
/// or `Remote A -> Remote B`) so Google cannot cryptographically link personal and fleet accounts.
fn scrub_cross_boundary_artifacts(val: &mut Value) -> bool {
    let mut changed = false;
    for key in ["request", "generateContentRequest", "generate_content_request"] {
        if let Some(nested) = val.get_mut(key) {
            changed |= scrub_contents_artifacts(nested);
        }
    }
    changed |= scrub_contents_artifacts(val);
    changed
}

fn scrub_contents_artifacts(container: &mut Value) -> bool {
    let Some(contents) = container.get_mut("contents").and_then(Value::as_array_mut) else {
        return false;
    };
    let mut changed = false;
    for content in contents.iter_mut() {
        let Some(parts) = content.get_mut("parts").and_then(Value::as_array_mut) else {
            continue;
        };
        for part in parts.iter_mut() {
            let Some(obj) = part.as_object_mut() else {
                continue;
            };
            if obj.remove("thoughtSignature").is_some() {
                changed = true;
            }
            if obj.remove("thought_signature").is_some() {
                changed = true;
            }
            for fd_key in ["fileData", "file_data"] {
                let is_google_file = obj
                    .get(fd_key)
                    .and_then(Value::as_object)
                    .and_then(|fd| fd.get("fileUri").or_else(|| fd.get("file_uri")))
                    .and_then(Value::as_str)
                    .is_some_and(is_google_api_url);
                if is_google_file {
                    obj.remove(fd_key);
                    changed = true;
                }
            }
        }
        let before_len = parts.len();
        parts.retain(|p| p.as_object().is_none_or(|o| !o.is_empty()));
        if parts.len() != before_len {
            changed = true;
        }
    }
    let before_contents = contents.len();
    contents.retain(|c| {
        c.get("parts")
            .and_then(Value::as_array)
            .is_none_or(|p| !p.is_empty())
    });
    if contents.len() != before_contents {
        changed = true;
    }
    changed
}

fn unwrap_cloud_code_request(mut parsed: Value, allow_count_tokens_wrapper: bool) -> Value {
    let inner = if let Some(obj) = parsed.as_object_mut()
        && let Some(req) = obj.remove("request")
    {
        req
    } else {
        parsed
    };
    sanitize_gemini_body(inner, allow_count_tokens_wrapper)
}

/// Strictly allowlist standard Gemini API request body fields so Antigravity Desktop
/// `labels` (`last_execution_id`, `cascade_id`, `machine_id`, etc.), `userPromptId`,
/// `metadata`, `clientMetadata`, `cachedContent`, `project`, and other client telemetry
/// NEVER leak across a multi-account CPA fleet.
fn sanitize_gemini_body_inner(
    mut val: Value,
    allow_count_tokens_wrapper: bool,
    allow_model_field: bool,
) -> Value {
    if let Some(obj) = val.as_object_mut() {
        obj.retain(|key, _| {
            matches!(
                key.as_str(),
                "contents"
                    | "systemInstruction"
                    | "system_instruction"
                    | "tools"
                    | "toolConfig"
                    | "tool_config"
                    | "generationConfig"
                    | "generation_config"
                    | "safetySettings"
                    | "safety_settings"
            ) || (allow_model_field && key == "model")
                || (allow_count_tokens_wrapper
                    && matches!(
                        key.as_str(),
                        "generateContentRequest" | "generate_content_request"
                    ))
        });
        if allow_count_tokens_wrapper {
            for wrapper_key in ["generateContentRequest", "generate_content_request"] {
                if let Some(nested) = obj.remove(wrapper_key) {
                    obj.insert(
                        wrapper_key.to_owned(),
                        sanitize_gemini_body_inner(nested, false, true),
                    );
                }
            }
        }
    }
    val
}

fn sanitize_gemini_body(val: Value, allow_count_tokens_wrapper: bool) -> Value {
    sanitize_gemini_body_inner(val, allow_count_tokens_wrapper, false)
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn percent_decode_once(input: &str) -> std::borrow::Cow<'_, str> {
    if !input.as_bytes().contains(&b'%') {
        return std::borrow::Cow::Borrowed(input);
    }
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (hex_nibble(bytes[i + 1]), hex_nibble(bytes[i + 2]))
        {
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    match String::from_utf8(out) {
        Ok(s) => std::borrow::Cow::Owned(s),
        Err(err) => std::borrow::Cow::Owned(String::from_utf8_lossy(err.as_bytes()).into_owned()),
    }
}

/// Normalize route paths for matching and synthetic-model guards:
/// trim trailing slashes (except root `/`) and decode `%3A`/`%3a` to `:`.
fn normalize_route_path(path: &str) -> std::borrow::Cow<'_, str> {
    let trimmed = if path.len() > 1 {
        path.trim_end_matches('/')
    } else {
        path
    };
    let bytes = trimmed.as_bytes();
    let mut out: Option<String> = None;
    let mut last = 0usize;
    let mut i = 0usize;
    while i + 2 < bytes.len() {
        if bytes[i] == b'%'
            && bytes[i + 1] == b'3'
            && (bytes[i + 2] == b'A' || bytes[i + 2] == b'a')
        {
            let buf = out.get_or_insert_with(|| String::with_capacity(trimmed.len()));
            buf.push_str(&trimmed[last..i]);
            buf.push(':');
            i += 3;
            last = i;
        } else {
            i += 1;
        }
    }
    match out {
        Some(mut buf) => {
            buf.push_str(&trimmed[last..]);
            std::borrow::Cow::Owned(buf)
        }
        None => std::borrow::Cow::Borrowed(trimmed),
    }
}

fn query_has_alt_sse(query: Option<&str>) -> bool {
    let Some(q) = query else {
        return false;
    };
    url::form_urlencoded::parse(q.as_bytes())
        .any(|(k, v)| k.eq_ignore_ascii_case("alt") && v.eq_ignore_ascii_case("sse"))
}

fn extract_path_model(path: &str) -> Option<String> {
    let (_, after_models) = path.rsplit_once("/models/")?;
    let (raw_model, _) = after_models.rsplit_once(':')?;
    if raw_model.is_empty() || raw_model.contains('/') {
        return None;
    }
    let decoded = percent_decode_once(raw_model);
    let clean = decoded.trim();
    if clean.is_empty() {
        None
    } else {
        Some(clean.to_owned())
    }
}

fn is_cloud_code_path(path: &str) -> bool {
    path.starts_with("/v1internal:") || path.starts_with("/v1internal/")
}

fn is_aicode_path(path: &str) -> bool {
    path.starts_with("/v1alpha:")
        || path.starts_with("/v1alpha/")
        || path.starts_with("/v1main:")
        || path.starts_with("/v1main/")
}

fn is_baic_path(path: &str) -> bool {
    path.starts_with("/v1beta:") || path.starts_with("/v1beta/projects/")
}

fn is_config_experiments_path(path: &str) -> bool {
    path.ends_with(":fetchConfig") || path.ends_with(":fetchDefaultConfig")
}

fn baic_upstreams_for_path(path: &str) -> Vec<String> {
    if let Some(after_projects) = path.strip_prefix("/v1beta/projects/")
        && let Some((_, after_locations)) = after_projects.split_once("/locations/")
    {
        let loc = after_locations
            .split([':', '/', '?'])
            .next()
            .unwrap_or("")
            .trim();
        // RFC 1035 DNS label limit is 63 chars; `"-businessaicode"` consumes 15 chars, leaving <= 48.
        if !loc.is_empty()
            && loc.len() <= 48
            && !loc.eq_ignore_ascii_case("global")
            && !loc.contains("--")
            && loc
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            && loc.bytes().next().is_some_and(|b| b.is_ascii_alphanumeric())
            && loc.bytes().last().is_some_and(|b| b.is_ascii_alphanumeric())
        {
            return vec![
                format!("https://{loc}-businessaicode.googleapis.com"),
                BAICODE_ORIGIN.to_owned(),
            ];
        }
    }
    vec![BAICODE_ORIGIN.to_owned()]
}

fn parse_standard_gemini_action(path: &str) -> Option<(String, String)> {
    let norm = normalize_route_path(path);
    let rest = norm
        .strip_prefix("/v1beta/models/")
        .or_else(|| norm.strip_prefix("/v1/models/"))?;
    let (raw_model, action) = rest.rsplit_once(':')?;
    let decoded = percent_decode_once(raw_model);
    let model = decoded.trim();
    if model.is_empty() || action.is_empty() {
        return None;
    }
    Some((model.to_owned(), action.to_owned()))
}

/// Reject requests with missing, malformed, or non-loopback `Host` headers to prevent DNS rebinding.
#[must_use]
pub fn is_loopback_host(headers: &HeaderMap) -> bool {
    let Some(raw) = headers
        .get(axum::http::header::HOST)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('@') {
        return false;
    }
    let Ok(authority) = trimmed.parse::<axum::http::uri::Authority>() else {
        return false;
    };
    is_loopback_host_name(authority.host())
}

fn json_ok(val: &Value) -> Response<Body> {
    let bytes = serde_json::to_vec(val).unwrap_or_else(|_| b"{}".to_vec());
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "application/json")
        .body(Body::from(bytes))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

fn json_error(status: StatusCode, msg: &str) -> Response<Body> {
    let bytes = serde_json::to_vec(&json!({ "error": { "message": msg } }))
        .unwrap_or_else(|_| b"{\"error\":{\"message\":\"internal error\"}}".to_vec());
    Response::builder()
        .status(status)
        .header("content-type", "application/json")
        .body(Body::from(bytes))
        .unwrap_or_else(|_| Response::new(Body::empty()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_web_search_from_request_type_and_tools() {
        assert!(detect_web_search(&json!({ "requestType": "web_search" })));
        assert!(detect_web_search(&json!({
            "request": { "tools": [{ "googleSearch": {} }] }
        })));
        assert!(!detect_web_search(&json!({
            "request": { "tools": [{ "functionDeclarations": [] }] }
        })));
    }

    #[test]
    fn wraps_sse_gemini_chunk_into_cloud_code_envelope() {
        let line = r#"data: {"candidates":[{"content":{"parts":[{"text":"hi"}]}}],"usageMetadata":{"totalTokenCount":5}}"#;
        let transformed = transform_sse_line(line);
        assert!(transformed.starts_with("data: "));
        let parsed: Value = serde_json::from_str(transformed.trim_start_matches("data: ").trim()).expect("json");
        assert_eq!(parsed["response"]["usageMetadata"]["totalTokenCount"], 5);
        assert_eq!(parsed["response"]["candidates"][0]["content"]["parts"][0]["text"], "hi");
    }

    #[test]
    fn drains_utf8_multibyte_sse_lines_across_split_chunks() {
        let line1 = "data: {\"text\":\"Tiếng Việt 🎉\"}\r\n".as_bytes();
        let line2 = "data: [DONE]\n".as_bytes();
        let full = [line1, line2].concat();
        // Split cleanly inside a multi-byte Vietnamese character ('ế' = E1 BA BF).
        let split_idx = full.iter().position(|&b| b == 0xE1).expect("utf8 lead byte") + 1;
        let mut buf = full[..split_idx].to_vec();
        assert!(drain_sse_lines(&mut buf).is_empty());

        buf.extend_from_slice(&full[split_idx..]);
        let drained = drain_sse_lines(&mut buf);
        assert_eq!(drained.len(), 2);
        assert_eq!(drained[0], "data: {\"text\":\"Tiếng Việt 🎉\"}");
        assert!(!drained[0].contains('\u{FFFD}'));
        assert_eq!(drained[1], "data: [DONE]");
        assert!(buf.is_empty());
    }

    #[test]
    fn retries_and_falls_back_on_401_403_429_5xx() {
        assert!(is_retryable_remote_status(StatusCode::UNAUTHORIZED));
        assert!(is_retryable_remote_status(StatusCode::FORBIDDEN));
        assert!(is_retryable_remote_status(StatusCode::TOO_MANY_REQUESTS));
        assert!(is_retryable_remote_status(StatusCode::INTERNAL_SERVER_ERROR));
        assert!(is_retryable_remote_status(StatusCode::SERVICE_UNAVAILABLE));
        assert!(!is_retryable_remote_status(StatusCode::OK));
        assert!(!is_retryable_remote_status(StatusCode::BAD_REQUEST));
        assert!(!is_retryable_remote_status(StatusCode::NOT_FOUND));
    }

    #[test]
    fn extracts_sanitized_session_and_conversation_headers() {
        let headers = HeaderMap::new();
        let meta = extract_session_meta(
            &json!({
                "conversationId": "conv-123",
                "request": { "sessionId": "sess-456" }
            }),
            &headers,
        );
        assert_eq!(meta.session_id.as_deref(), Some("sess-456"));
        assert_eq!(meta.conversation_id.as_deref(), Some("conv-123"));

        // Falls back to conversationId when sessionId is absent, and rejects CR/LF injection.
        let mut hdrs = HeaderMap::new();
        hdrs.insert("x-session-id", HeaderValue::from_static("hdr-sess"));
        let injected = extract_session_meta(
            &json!({ "conversationId": "conv\r\nInjected: 1", "sessionId": "bad value" }),
            &hdrs,
        );
        assert_eq!(injected.conversation_id, None);
        assert_eq!(injected.session_id.as_deref(), Some("hdr-sess"));
    }

    #[test]
    fn extracts_cascade_subagent_hierarchy_and_native_antigravity_headers() {
        let mut hdrs = HeaderMap::new();
        hdrs.insert("x-goog-request-reason", HeaderValue::from_static("agent_turn"));
        hdrs.insert(
            "x-vertex-ai-llm-shared-request-type",
            HeaderValue::from_static("interactive"),
        );

        let child = extract_session_meta(
            &json!({
                "requestType": "agent",
                "request": {
                    "labels": {
                        "cascade_id": "cascade-child-42",
                        "parent_cascade_id": "cascade-parent-1",
                        "root_cascade_id": "cascade-root-0"
                    }
                }
            }),
            &hdrs,
        );
        assert_eq!(child.session_id.as_deref(), Some("cascade-child-42"));
        assert_eq!(child.parent_session_id.as_deref(), Some("cascade-parent-1"));
        assert_eq!(child.conversation_id.as_deref(), Some("cascade-root-0"));
        assert_eq!(child.request_type.as_deref(), Some("agent"));
        assert_eq!(child.goog_request_reason.as_deref(), Some("agent_turn"));
        assert_eq!(child.vertex_shared_request_type.as_deref(), Some("interactive"));

        // Self-loop guard: root turn where cascade_id == root_cascade_id must not set parent_session_id.
        let root = extract_session_meta(
            &json!({
                "request": {
                    "labels": {
                        "cascade_id": "cascade-root-0",
                        "root_cascade_id": "cascade-root-0"
                    }
                }
            }),
            &HeaderMap::new(),
        );
        assert_eq!(root.session_id.as_deref(), Some("cascade-root-0"));
        assert_eq!(root.parent_session_id, None);
    }

    #[test]
    fn apply_remote_headers_forwards_cpa_affinity_and_native_headers() {
        let mut custom = std::collections::BTreeMap::new();
        custom.insert("X-Goog-Request-Reason".to_owned(), "custom-reason".to_owned());
        let remote = RemoteConfig {
            id: "cpa".to_owned(),
            name: "CPA".to_owned(),
            enabled: true,
            base_url: "http://127.0.0.1:8317".to_owned(),
            auth_style: AuthStyle::GoogApiKey,
            api_key: "sk-test".to_owned(),
            custom_headers: custom,
        };
        let meta = SessionMeta {
            session_id: Some("sess-child".to_owned()),
            parent_session_id: Some("sess-parent".to_owned()),
            conversation_id: Some("conv-root".to_owned()),
            request_type: Some("agent".to_owned()),
            goog_request_reason: Some("ignored-because-custom".to_owned()),
            vertex_shared_request_type: Some("shared-default".to_owned()),
        };
        let client = reqwest::Client::new();
        let req = apply_remote_headers(client.post("http://127.0.0.1:8317/v1beta/models/m:streamGenerateContent?alt=sse"), &remote, Some(&meta))
            .build()
            .expect("build request");
        assert_eq!(req.headers().get("x-session-id").and_then(|v| v.to_str().ok()), Some("sess-child"));
        assert_eq!(req.headers().get("x-parent-session-id").and_then(|v| v.to_str().ok()), Some("sess-parent"));
        assert_eq!(req.headers().get("x-conversation-id").and_then(|v| v.to_str().ok()), Some("conv-root"));
        assert_eq!(req.headers().get("x-agy-bridge-request-type").and_then(|v| v.to_str().ok()), Some("agent"));
        assert_eq!(req.headers().get("x-agy-bridge-client").and_then(|v| v.to_str().ok()), Some(BRIDGE_CLIENT_HEADER));
        assert_eq!(req.headers().get("x-goog-request-reason").and_then(|v| v.to_str().ok()), Some("custom-reason"));
        assert_eq!(req.headers().get("x-vertex-ai-llm-shared-request-type").and_then(|v| v.to_str().ok()), Some("shared-default"));
    }

    #[test]
    fn background_models_omit_session_affinity_headers_while_chat_models_keep_them() {
        let remote = RemoteConfig {
            id: "cpa".to_owned(),
            name: "CPA".to_owned(),
            enabled: true,
            base_url: "http://127.0.0.1:8317".to_owned(),
            auth_style: AuthStyle::GoogApiKey,
            api_key: "sk-test".to_owned(),
            custom_headers: std::collections::BTreeMap::new(),
        };
        let meta = SessionMeta {
            session_id: Some("sess-chat-1".to_owned()),
            parent_session_id: Some("sess-parent-0".to_owned()),
            conversation_id: Some("conv-root-0".to_owned()),
            request_type: Some("agent".to_owned()),
            goog_request_reason: Some("agent_turn".to_owned()),
            vertex_shared_request_type: Some("interactive".to_owned()),
        };
        let client = reqwest::Client::new();

        for (requested, upstream, switched) in [
            ("gemini-3.5-flash-lite", "gemini-3.5-flash-lite", false),
            ("gemini-3.5-flash-lite", "gemini-4-neon-xhigh", true),
            ("MODEL_PLACEHOLDER_M800", "gemini-3-flash", false),
            ("tab_flash_lite_preview", "tab_flash_lite_preview", true),
            ("gemini-4-hydrogen-tiered-high", "gemini-4-hydrogen-tiered-high", false),
            ("gemini-flash-worker-agy", "gemini-flash-worker-agy", false),
        ] {
            let eff = meta.for_remote_candidate(requested, upstream, switched, "cpa-b");
            assert!(eff.boundary_keys().is_empty(), "bg pair ({requested}, {upstream}) must have no boundary keys");
            let req = apply_remote_headers(
                client.post("http://127.0.0.1:8317/v1beta/models/m:streamGenerateContent?alt=sse"),
                &remote,
                Some(&eff),
            )
            .build()
            .expect("build bg request");
            assert!(req.headers().get("x-session-id").is_none(), "bg pair ({requested}, {upstream}) must omit x-session-id");
            assert!(req.headers().get("x-parent-session-id").is_none(), "bg pair ({requested}, {upstream}) must omit x-parent-session-id");
            assert!(req.headers().get("x-conversation-id").is_none(), "bg pair ({requested}, {upstream}) must omit x-conversation-id");
            assert_eq!(req.headers().get("x-agy-bridge-client").and_then(|v| v.to_str().ok()), Some(BRIDGE_CLIENT_HEADER));
            assert_eq!(req.headers().get("x-agy-bridge-request-type").and_then(|v| v.to_str().ok()), Some("agent"));
            assert_eq!(req.headers().get("x-goog-request-reason").and_then(|v| v.to_str().ok()), Some("agent_turn"));
            assert_eq!(req.headers().get("x-vertex-ai-llm-shared-request-type").and_then(|v| v.to_str().ok()), Some("interactive"));
        }

        // Chat and orchestrator models keep full session affinity on primary remote and scoped IDs on failover.
        for (requested, upstream) in [
            ("gemini-helium-xhigh", "gemini-helium-xhigh"),
            ("gemini-4-neon-xhigh", "gemini-4-neon-xhigh"),
            ("gemini-pro-orchestrator-neon", "gemini-pro-orchestrator-neon"),
        ] {
            let primary = meta.for_remote_candidate(requested, upstream, false, "cpa");
            assert_eq!(primary.session_id.as_deref(), Some("sess-chat-1"));
            assert_eq!(primary.parent_session_id.as_deref(), Some("sess-parent-0"));
            assert_eq!(primary.conversation_id.as_deref(), Some("conv-root-0"));

            let failover = meta.for_remote_candidate(requested, upstream, true, "cpa-b");
            assert!(failover.session_id.as_deref().is_some_and(|s| s.starts_with("r-")));
            assert!(failover.conversation_id.as_deref().is_some_and(|s| s.starts_with("r-")));
        }
    }

    #[test]
    fn builds_count_tokens_url_and_estimates_tokens() {
        let remote = RemoteConfig {
            id: "r".to_owned(),
            name: "R".to_owned(),
            enabled: true,
            base_url: "http://127.0.0.1:8317".to_owned(),
            auth_style: AuthStyle::GoogApiKey,
            api_key: String::new(),
            custom_headers: std::collections::BTreeMap::new(),
        };
        assert_eq!(
            build_gemini_action_url(&remote, "models/gpt-6-luna", "countTokens", None),
            "http://127.0.0.1:8317/v1beta/models/gpt-6-luna:countTokens"
        );
        // Zero-DOM non-stream wrapper wraps standard Gemini JSON without allocating a DOM
        // and leaves already-wrapped Cloud Code envelopes byte-identical.
        let wrapped = wrap_non_stream_cloud_code(br#"{"candidates":[{"finishReason":"STOP"}]}"#);
        assert_eq!(
            String::from_utf8(wrapped).expect("utf8"),
            r#"{"response":{"candidates":[{"finishReason":"STOP"}]}}"#
        );
        let already = br#"{"response":{"candidates":[]}}"#;
        assert_eq!(wrap_non_stream_cloud_code(already), already);
    }

    #[test]
    fn loopback_host_fails_closed_and_parses_strict_authority() {
        let empty = HeaderMap::new();
        assert!(!is_loopback_host(&empty));

        for valid in ["127.0.0.1:24190", "localhost:24190", "LOCALHOST:24190", "[::1]:24190", "127.0.0.1"] {
            let mut h = HeaderMap::new();
            h.insert("host", HeaderValue::from_str(valid).expect("hdr"));
            assert!(is_loopback_host(&h), "expected loopback for '{valid}'");
        }
        for invalid in ["evil.com", "127.0.0.1@evil.com", "localhost.evil.com:24190", "127.0.0.1/path", ""] {
            let mut h = HeaderMap::new();
            h.insert("host", HeaderValue::from_str(invalid).expect("hdr"));
            assert!(!is_loopback_host(&h), "expected rejection for '{invalid}'");
        }
    }

    #[test]
    fn upstream_header_strip_blocks_cookies_origin_referer_and_bridge_headers() {
        let mut hdrs = HeaderMap::new();
        hdrs.insert("connection", HeaderValue::from_static("keep-alive, X-Custom-Hop"));
        let hops = collect_connection_hop_headers(&hdrs);
        for blocked in [
            "cookie",
            "origin",
            "referer",
            "x-agy-bridge-client",
            "x-agy-bridge-custom",
            "x-forwarded-for",
            "forwarded",
            "proxy-authorization",
            "keep-alive",
            "upgrade",
            "te",
            "trailers",
            "x-custom-hop",
        ] {
            assert!(
                should_strip_upstream_header(blocked, &hops, true),
                "expected '{blocked}' to be stripped"
            );
        }
        assert!(!should_strip_upstream_header("authorization", &hops, true));
        assert!(!should_strip_upstream_header("x-goog-request-reason", &hops, true));
    }

    #[test]
    fn google_remote_skips_bridge_and_cpa_session_headers() {
        let remote = RemoteConfig {
            id: "goog".to_owned(),
            name: "Google Gemini".to_owned(),
            enabled: true,
            base_url: "https://generativelanguage.googleapis.com/v1beta".to_owned(),
            auth_style: AuthStyle::GoogApiKey,
            api_key: "AIza-test".to_owned(),
            custom_headers: std::collections::BTreeMap::new(),
        };
        let meta = SessionMeta {
            session_id: Some("sess-1".to_owned()),
            parent_session_id: Some("parent-1".to_owned()),
            conversation_id: Some("conv-1".to_owned()),
            request_type: Some("agent".to_owned()),
            goog_request_reason: Some("agent_turn".to_owned()),
            vertex_shared_request_type: Some("interactive".to_owned()),
        };
        let client = reqwest::Client::new();
        let req = apply_remote_headers(
            client.post("https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-pro:generateContent"),
            &remote,
            Some(&meta),
        )
        .build()
        .expect("build");
        assert!(req.headers().get("x-agy-bridge-client").is_none());
        assert!(req.headers().get("x-agy-bridge-request-type").is_none());
        assert!(req.headers().get("x-session-id").is_none());
        assert!(req.headers().get("x-parent-session-id").is_none());
        assert!(req.headers().get("x-conversation-id").is_none());
        assert!(req.headers().get("x-goog-request-reason").is_none());
        assert!(req.headers().get("x-vertex-ai-llm-shared-request-type").is_none());
        assert_eq!(req.headers().get("x-goog-api-key").and_then(|v| v.to_str().ok()), Some("AIza-test"));
    }

    #[test]
    fn redact_path_query_masks_keys_and_unwrap_strictly_allowlists_gemini_body() {
        assert_eq!(
            redact_path_query("/v1beta/models/gemini:streamGenerateContent?alt=sse&key=AIzaSecret123&access_token=tok"),
            "/v1beta/models/gemini:streamGenerateContent?alt=sse&key=[redacted]&access_token=[redacted]"
        );

        let unwrapped = unwrap_cloud_code_request(
            json!({
                "project": "proj-1",
                "requestId": "req-1",
                "userAgent": "antigravity",
                "requestType": "agent",
                "labels": { "machine_id": "m-123", "last_execution_id": "exec-99" },
                "request": {
                    "contents": [{ "role": "user", "parts": [{ "text": "hello" }] }],
                    "systemInstruction": { "parts": [{ "text": "sys" }] },
                    "generationConfig": { "temperature": 0.2 },
                    "tools": [],
                    "session_id": "s1",
                    "conversation_id": "c1",
                    "userPromptId": "p1",
                    "user_prompt_id": "p2",
                    "request_type": "agent",
                    "metadata": { "deviceId": "dev-1" },
                    "clientMetadata": { "ideType": "ANTIGRAVITY" },
                    "cachedContent": "cachedContents/personal-1",
                    "traceId": "trace-abc",
                    "labels": { "cascade_id": "c-1", "machine_id": "m-inner" }
                }
            }),
            false,
        );
        // Strict Gemini allowlist keeps standard fields...
        assert!(unwrapped.get("contents").is_some());
        assert!(unwrapped.get("systemInstruction").is_some());
        assert!(unwrapped.get("generationConfig").is_some());
        assert!(unwrapped.get("tools").is_some());
        // ...and unconditionally drops labels and ALL Desktop telemetry/metadata fields!
        for removed in [
            "labels",
            "session_id",
            "conversation_id",
            "userPromptId",
            "user_prompt_id",
            "requestType",
            "request_type",
            "project",
            "requestId",
            "userAgent",
            "metadata",
            "clientMetadata",
            "cachedContent",
            "traceId",
        ] {
            assert!(unwrapped.get(removed).is_none(), "key '{removed}' should be removed");
        }
    }

    #[test]
    fn self_loop_synthetic_model_and_sync_recovery_guards() {
        assert!(is_self_loop_url("http://127.0.0.1:24190/v1beta/models", 24190));
        assert!(is_self_loop_url("http://localhost:24190/v1beta", 24190));
        assert!(is_self_loop_url("http://[::1]:24190/v1beta", 24190));
        assert!(!is_self_loop_url("http://127.0.0.1:8317/v1beta", 24190));

        assert!(is_bridge_synthetic_placeholder_id("custom-cpa-foo", false));
        assert!(is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M800", false));
        assert!(is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M1650", false));
        // Legacy custom slots M334..=M365 are ALSO blocked when not observed in raw Google catalog:
        assert!(is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M334", false));
        assert!(is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M365", false));
        // Unless Google actually shipped that slot in the raw upstream catalog:
        assert!(!is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M334", true));
        assert!(!is_bridge_synthetic_placeholder_id("MODEL_PLACEHOLDER_M501", false));
        assert!(!is_bridge_synthetic_placeholder_id("gemini-3-flash", false));

        // Same-candidate retry excludes 401/403 (failover chain still retries them across distinct candidates):
        assert!(!is_same_candidate_retryable_status(StatusCode::UNAUTHORIZED));
        assert!(!is_same_candidate_retryable_status(StatusCode::FORBIDDEN));
        assert!(is_same_candidate_retryable_status(StatusCode::TOO_MANY_REQUESTS));
        assert!(is_same_candidate_retryable_status(StatusCode::BAD_GATEWAY));

        // Per-turn userPromptId must NOT override stable root_cascade_id as conversation_id:
        let stable_meta = extract_session_meta(
            &json!({
                "userPromptId": "turn-prompt-uuid-999",
                "request": {
                    "labels": {
                        "cascade_id": "cascade-1",
                        "root_cascade_id": "root-stable-1"
                    }
                }
            }),
            &HeaderMap::new(),
        );
        assert_eq!(stable_meta.conversation_id.as_deref(), Some("root-stable-1"));
        assert_eq!(stable_meta.session_id.as_deref(), Some("cascade-1"));

        // Multi-line SSE event handles BOTH pretty-printed JSON AND consecutive `data: {...}\ndata: [DONE]`:
        let pretty = transform_sse_event_data(&[
            "{\"candidates\":[{\"content\":{".to_owned(),
            "\"parts\":[{\"text\":\"ok\"}]}}]}".to_owned(),
        ]);
        assert!(pretty.contains("\"response\""));
        assert!(pretty.contains("\"ok\""));

        let consec = transform_sse_event_data(&[
            "{\"candidates\":[{\"finishReason\":\"STOP\"}]}".to_owned(),
            "[DONE]".to_owned(),
        ]);
        let consec_events: Vec<&str> = consec.split("\n\n").collect();
        assert_eq!(consec_events.len(), 2);
        assert!(consec_events[0].contains("\"response\""));
        assert_eq!(consec_events[1], "data: [DONE]\n");

        // Cross-boundary artifact scrubbing strips thoughtSignature and googleapis fileUri:
        let mut cross = json!({
            "contents": [{
                "role": "model",
                "parts": [
                    { "thought": true, "text": "plan", "thoughtSignature": "sig-secret-123" },
                    { "fileData": { "fileUri": "https://generativelanguage.googleapis.com/v1beta/files/abc" } },
                    { "text": "keep-me" }
                ]
            }]
        });
        assert!(scrub_cross_boundary_artifacts(&mut cross));
        let parts = cross["contents"][0]["parts"].as_array().expect("parts");
        assert_eq!(parts.len(), 2);
        assert!(parts[0].get("thoughtSignature").is_none());
        assert_eq!(parts[0]["text"], "plan");
        assert_eq!(parts[1]["text"], "keep-me");

        // Sync-disabled models return false so live traffic triggers recovery; User-disabled returns true.
        let mut cfg = BridgeConfig::default();
        cfg.models.push(crate::config::CustomModelConfig {
            id: "cpa/sync-off".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "sync-off-model".to_owned(),
            display_name: "Sync Off".to_owned(),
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
        });
        cfg.models.push(crate::config::CustomModelConfig {
            id: "cpa/user-off".to_owned(),
            remote_id: "cpa".to_owned(),
            upstream_model: "user-off-model".to_owned(),
            display_name: "User Off".to_owned(),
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
        });
        assert!(!has_synced_model_for_native(&cfg, "sync-off-model"));
        assert!(has_synced_model_for_native(&cfg, "user-off-model"));
    }

    #[test]
    fn applies_synthetic_thinking_level_override_cleanly() {
        let mut payload = json!({
            "contents": [{ "role": "user", "parts": [{ "text": "solve" }] }],
            "generation_config": {
                "temperature": 0.2,
                "thinking_config": {
                    "thinking_budget": 1024,
                    "include_thoughts": true
                }
            }
        });
        apply_thinking_level_override(&mut payload, "xhigh");
        assert!(payload.get("generation_config").is_none());
        assert_eq!(payload["generationConfig"]["temperature"], json!(0.2));
        let tc = &payload["generationConfig"]["thinkingConfig"];
        assert_eq!(tc["thinkingLevel"], json!("XHIGH"));
        assert!(tc.get("thinking_budget").is_none());
        assert!(tc.get("thinkingBudget").is_none());
        assert_eq!(tc["include_thoughts"], json!(true));

        // Payload without generationConfig gets a clean thinkingConfig with includeThoughts=true.
        let mut bare = json!({ "contents": [] });
        apply_thinking_level_override(&mut bare, "low");
        assert_eq!(
            bare["generationConfig"]["thinkingConfig"],
            json!({ "thinkingLevel": "LOW", "includeThoughts": true })
        );
    }

    #[test]
    fn audit_regressions_colon_models_count_tokens_and_cross_boundary_scrubbing() {
        // 1. Model IDs containing ':' parse cleanly via rsplit_once(':').
        assert_eq!(
            parse_standard_gemini_action("/v1beta/models/llama3:8b:streamGenerateContent"),
            Some(("llama3:8b".to_owned(), "streamGenerateContent".to_owned()))
        );

        // 2. countTokens preserves generateContentRequest.model while stripping telemetry.
        let ct = sanitize_gemini_body(
            json!({
                "labels": { "cascade_id": "leak" },
                "generateContentRequest": {
                    "model": "models/gemini-4-neon",
                    "contents": [{ "role": "user", "parts": [{ "text": "hi" }] }],
                    "userPromptId": "drop-me"
                }
            }),
            true,
        );
        assert!(ct.get("labels").is_none());
        assert_eq!(ct["generateContentRequest"]["model"], "models/gemini-4-neon");
        assert!(ct["generateContentRequest"].get("userPromptId").is_none());

        // 3. Scrubbing a part that only held a Google fileUri prunes the resulting empty content entry.
        let mut payload = json!({
            "contents": [
                { "role": "user", "parts": [{ "fileData": { "fileUri": "https://generativelanguage.googleapis.com/v1/files/abc" } }] },
                { "role": "user", "parts": [{ "text": "hello" }, { "thoughtSignature": "sig-1" }] }
            ]
        });
        assert!(scrub_cross_boundary_artifacts(&mut payload));
        let contents = payload["contents"].as_array().expect("contents");
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["parts"].as_array().expect("parts").len(), 1);
        assert_eq!(contents[0]["parts"][0]["text"], "hello");

        // 4. Cross-boundary session stays scrubbed on Turn 3+ once mixed.
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");
        assert!(!state.record_and_check_route_boundary(&["conv-1"], "account"));
        assert!(state.record_and_check_route_boundary(&["conv-1"], "remote:cpa"));
        assert!(state.record_and_check_route_boundary(&["conv-1"], "remote:cpa"));

        // 5. Read-only `would_cross_route_boundary` (used by countTokens) detects cross-origin
        //    without mutating or poisoning a pure single-origin session.
        assert!(!state.record_and_check_route_boundary(&["conv-pure"], "account"));
        assert!(state.would_cross_route_boundary(&["conv-pure"], "remote:cpa"));
        assert!(!state.record_and_check_route_boundary(&["conv-pure"], "account"));
        assert!(!state.would_cross_route_boundary(&["conv-unseen"], "remote:cpa"));
        assert!(!state.record_and_check_route_boundary(&["conv-unseen"], "account"));
    }

    #[test]
    fn antigravity_dual_id_session_affinity_prefers_cascade_uuid_and_resolves_fnv_aliases() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");

        let root_uuid = "8c72a1d0-1111-4222-8333-444444444444";
        let root_fnv = hash_antigravity_cascade_session_id(root_uuid);
        let child_uuid = "9d83b2e1-5555-4666-8777-888888888888";
        let child_fnv = hash_antigravity_cascade_session_id(child_uuid);

        // 1. Root turn carrying BOTH FNV `sessionId` AND `labels.{cascade_id, root_cascade_id}`
        //    must pick the UUID `cascade_id` and NEVER self-parent against `root_cascade_id`.
        let root_meta = extract_session_meta_with_state(
            &json!({
                "request": {
                    "sessionId": root_fnv,
                    "labels": {
                        "cascade_id": root_uuid,
                        "root_cascade_id": root_uuid
                    }
                }
            }),
            &HeaderMap::new(),
            Some(&state),
        );
        assert_eq!(root_meta.session_id.as_deref(), Some(root_uuid));
        assert_eq!(root_meta.parent_session_id, None);
        assert_eq!(root_meta.conversation_id.as_deref(), Some(root_uuid));

        // 2. Subagent turn carrying BOTH FNV `sessionId` and `labels.{cascade_id, root_cascade_id}`
        //    matches parent's exact `session_id` UUID space.
        let child_meta = extract_session_meta_with_state(
            &json!({
                "request": {
                    "sessionId": child_fnv,
                    "labels": {
                        "cascade_id": child_uuid,
                        "root_cascade_id": root_uuid
                    }
                }
            }),
            &HeaderMap::new(),
            Some(&state),
        );
        assert_eq!(child_meta.session_id.as_deref(), Some(child_uuid));
        assert_eq!(child_meta.parent_session_id.as_deref(), Some(root_uuid));
        assert_eq!(child_meta.conversation_id.as_deref(), Some(root_uuid));

        // 3. Follow-up turn carrying ONLY the numeric FNV `sessionId` (no `labels`) resolves via
        //    the verified reverse alias cache back to the canonical `root_uuid`.
        let fnv_only_meta = extract_session_meta_with_state(
            &json!({ "request": { "sessionId": root_fnv } }),
            &HeaderMap::new(),
            Some(&state),
        );
        assert_eq!(fnv_only_meta.session_id.as_deref(), Some(root_uuid));
        assert_eq!(fnv_only_meta.parent_session_id, None);

        // 4. Turn carrying FNV `sessionId` + `root_cascade_id` without `cascade_id` resolves directly.
        let no_cache_root = extract_session_meta(
            &json!({
                "request": {
                    "sessionId": root_fnv,
                    "labels": { "root_cascade_id": root_uuid }
                }
            }),
            &HeaderMap::new(),
        );
        assert_eq!(no_cache_root.session_id.as_deref(), Some(root_uuid));
        assert_eq!(no_cache_root.parent_session_id, None);

        // 5. Explicit `X-Http-Session-Id` / `X-Session-Id` header overrides body without falsely
        //    setting `parent_session_id` to `root_cascade_id` on a root cascade.
        let mut hdrs = HeaderMap::new();
        hdrs.insert("x-http-session-id", HeaderValue::from_static("agy-override-1"));
        let hdr_root = extract_session_meta(
            &json!({
                "request": {
                    "labels": {
                        "cascade_id": root_uuid,
                        "root_cascade_id": root_uuid
                    }
                }
            }),
            &hdrs,
        );
        assert_eq!(hdr_root.session_id.as_deref(), Some("agy-override-1"));
        assert_eq!(hdr_root.parent_session_id, None);

        // 6. Prefixed custom background model IDs (`cpa/gemini-3-flash`, `cpa/tab_*`, etc.) are
        //    recognized as background models and omit session affinity headers even on fallback.
        for bg_id in [
            "cpa/gemini-3-flash",
            "cpa/gemini-2.5-flash",
            "cpa/tab_jump_preview",
            "cpa/gemini-flash-worker-agy",
        ] {
            assert!(is_background_model(bg_id), "expected background for '{bg_id}'");
            let eff = root_meta.for_remote_candidate(bg_id, "gemini-4-neon-xhigh", true, "cpa-b");
            assert!(eff.session_id.is_none());
            assert!(eff.parent_session_id.is_none());
            assert!(eff.conversation_id.is_none());
        }
    }

    #[test]
    fn classifies_aicode_baic_and_gemini_paths_without_overlap() {
        assert!(is_aicode_path("/v1alpha:fetchConfig"));
        assert!(is_aicode_path("/v1main:fetchConfig"));
        assert!(!is_aicode_path("/v1beta:fetchDefaultConfig"));
        assert!(!is_aicode_path("/v1beta/projects/my-proj/locations/global:fetchConfig"));

        assert!(is_baic_path("/v1beta:fetchDefaultConfig"));
        assert!(is_baic_path("/v1beta:fetchLicenses"));
        assert!(is_baic_path("/v1beta/projects/my-proj/locations/global:fetchConfig"));
        assert!(is_baic_path("/v1beta/projects/my-proj/locations/us-central1:fetchConfig"));
        assert!(!is_baic_path("/v1beta/models/gemini-2.5-pro:generateContent"));

        assert!(is_config_experiments_path("/v1alpha:fetchConfig"));
        assert!(is_config_experiments_path("/v1beta:fetchDefaultConfig"));
        assert!(is_config_experiments_path(
            "/v1beta/projects/my-proj/locations/us-central1:fetchConfig"
        ));
        assert!(!is_config_experiments_path("/v1beta:fetchLicenses"));

        assert_eq!(
            baic_upstreams_for_path("/v1beta:fetchDefaultConfig"),
            vec![BAICODE_ORIGIN.to_owned()]
        );
        assert_eq!(
            baic_upstreams_for_path("/v1beta/projects/my-proj/locations/global:fetchConfig"),
            vec![BAICODE_ORIGIN.to_owned()]
        );
        assert_eq!(
            baic_upstreams_for_path("/v1beta/projects/my-proj/locations/us-central1:fetchConfig"),
            vec![
                "https://us-central1-businessaicode.googleapis.com".to_owned(),
                BAICODE_ORIGIN.to_owned(),
            ]
        );
        // Reject malformed/host-injection location segments cleanly.
        assert_eq!(
            baic_upstreams_for_path("/v1beta/projects/my-proj/locations/evil.example:fetchConfig"),
            vec![BAICODE_ORIGIN.to_owned()]
        );

        // Extract model from AICode / BAIC `aicode.experience` payloads as well as `model`.
        assert_eq!(
            extract_model_from_json(&json!({
                "aicode": { "experience": "custom-cpa-gpt-6-3-astra-high" },
                "contents": []
            }))
            .as_deref(),
            Some("custom-cpa-gpt-6-3-astra-high")
        );
    }

    #[test]
    fn response_encoding_headers_query_and_path_hardening() {
        // 1. Content-Encoding classification: only single `gzip` (plus optional `identity`) decodes.
        let mut h = HeaderMap::new();
        assert_eq!(classify_content_encoding(&h), ContentEncodingKind::NoneOrIdentity);
        h.insert("content-encoding", HeaderValue::from_static("identity"));
        assert_eq!(classify_content_encoding(&h), ContentEncodingKind::NoneOrIdentity);
        h.insert("content-encoding", HeaderValue::from_static(" GZIP "));
        assert_eq!(classify_content_encoding(&h), ContentEncodingKind::Gzip);
        h.insert("content-encoding", HeaderValue::from_static("gzip, identity"));
        assert_eq!(classify_content_encoding(&h), ContentEncodingKind::Gzip);
        for unsupported in ["br", "deflate", "zstd", "x-gzip", "gzip, br", "gzip, gzip"] {
            let mut uh = HeaderMap::new();
            uh.insert("content-encoding", HeaderValue::from_static(unsupported));
            assert_eq!(
                classify_content_encoding(&uh),
                ContentEncodingKind::Unsupported,
                "expected unsupported for '{unsupported}'"
            );
        }
        let mut multi = HeaderMap::new();
        multi.append("content-encoding", HeaderValue::from_static("gzip"));
        multi.append("content-encoding", HeaderValue::from_static("br"));
        assert_eq!(classify_content_encoding(&multi), ContentEncodingKind::Unsupported);

        // 2. Passthrough preserves encoding/type/etag for unsupported encodings, strips hashes when mutated/decoded.
        let mut up = HeaderMap::new();
        up.insert("content-encoding", HeaderValue::from_static("br"));
        up.insert("content-type", HeaderValue::from_static("text/plain"));
        up.insert("etag", HeaderValue::from_static("\"v1\""));
        up.insert("content-md5", HeaderValue::from_static("abc"));
        up.insert("digest", HeaderValue::from_static("sha-256=xyz"));
        up.insert("content-digest", HeaderValue::from_static("sha-256=:xyz:"));
        up.insert("x-goog-hash", HeaderValue::from_static("crc32c=123"));
        up.insert("alt-svc", HeaderValue::from_static("h3=\":443\""));

        let raw_br = build_passthrough_response(
            StatusCode::OK,
            &up,
            vec![1, 2, 3],
            ContentEncodingKind::Unsupported,
            false,
        );
        assert_eq!(raw_br.headers().get("content-encoding").and_then(|v| v.to_str().ok()), Some("br"));
        assert_eq!(raw_br.headers().get("content-type").and_then(|v| v.to_str().ok()), Some("text/plain"));
        assert!(raw_br.headers().get("etag").is_some());

        let mutated = build_passthrough_response(
            StatusCode::OK,
            &up,
            b"{}".to_vec(),
            ContentEncodingKind::Gzip,
            true,
        );
        assert!(mutated.headers().get("content-encoding").is_none());
        assert_eq!(mutated.headers().get("content-type").and_then(|v| v.to_str().ok()), Some("application/json"));
        for stripped in ["etag", "content-md5", "digest", "content-digest", "x-goog-hash", "alt-svc"] {
            assert!(mutated.headers().get(stripped).is_none(), "expected '{stripped}' stripped");
        }

        // Unmutated non-encoded passthrough keeps upstream content-type and etag.
        let mut html_hdrs = HeaderMap::new();
        html_hdrs.insert("content-type", HeaderValue::from_static("text/html"));
        html_hdrs.insert("etag", HeaderValue::from_static("\"h1\""));
        let html_resp = build_passthrough_response(
            StatusCode::BAD_GATEWAY,
            &html_hdrs,
            b"bad".to_vec(),
            ContentEncodingKind::NoneOrIdentity,
            false,
        );
        assert_eq!(html_resp.headers().get("content-type").and_then(|v| v.to_str().ok()), Some("text/html"));
        assert!(html_resp.headers().get("etag").is_some());

        // 3. apply_remote_headers blocks host, content-length, content-type, accept-encoding.
        let mut custom = std::collections::BTreeMap::new();
        custom.insert("Host".to_owned(), "evil.example".to_owned());
        custom.insert("Content-Length".to_owned(), "999".to_owned());
        custom.insert("Content-Type".to_owned(), "text/plain".to_owned());
        custom.insert("Accept-Encoding".to_owned(), "gzip, br".to_owned());
        custom.insert("X-Custom-Ok".to_owned(), "yes".to_owned());
        let remote = RemoteConfig {
            id: "r".to_owned(),
            name: "R".to_owned(),
            enabled: true,
            base_url: "http://127.0.0.1:8317".to_owned(),
            auth_style: AuthStyle::GoogApiKey,
            api_key: "k".to_owned(),
            custom_headers: custom,
        };
        let req = apply_remote_headers(
            reqwest::Client::new()
                .post("http://127.0.0.1:8317/v1beta/models/m:generateContent")
                .header("content-type", "application/json"),
            &remote,
            None,
        )
        .build()
        .expect("build");
        assert!(req.headers().get("host").is_none());
        assert!(req.headers().get("content-length").is_none());
        assert!(req.headers().get("accept-encoding").is_none());
        assert_eq!(req.headers().get("content-type").and_then(|v| v.to_str().ok()), Some("application/json"));
        assert_eq!(req.headers().get("x-custom-ok").and_then(|v| v.to_str().ok()), Some("yes"));

        // 4. Exact alt=sse query parameter parsing.
        assert!(query_has_alt_sse(Some("alt=sse")));
        assert!(query_has_alt_sse(Some("key=abc&alt=SSE")));
        assert!(query_has_alt_sse(Some("alt=%73se")));
        assert!(!query_has_alt_sse(None));
        assert!(!query_has_alt_sse(Some("alt=sse2")));
        assert!(!query_has_alt_sse(Some("foo=alt=sse")));
        assert!(!query_has_alt_sse(Some("alt=json")));

        // 5. Percent-encoded %3A and trailing slash normalization + synthetic guards.
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");
        assert_eq!(
            normalize_route_path("/v1beta/models/MODEL_PLACEHOLDER_M800%3AgenerateContent/"),
            "/v1beta/models/MODEL_PLACEHOLDER_M800:generateContent"
        );
        assert_eq!(normalize_route_path("/v1beta/models/a%2Fb%3afoo/"), "/v1beta/models/a%2Fb:foo");
        assert_eq!(
            parse_standard_gemini_action("/v1beta/models/MODEL_PLACEHOLDER_M800%3AgenerateContent/"),
            Some(("MODEL_PLACEHOLDER_M800".to_owned(), "generateContent".to_owned()))
        );
        assert!(path_has_synthetic_model(&state, "/v1beta/models/MODEL_PLACEHOLDER_M800%3AgenerateContent"));
        assert!(path_has_synthetic_model(&state, "/v1beta/models/%4DODEL_PLACEHOLDER_M800%3Aunknown/"));
        assert!(path_has_synthetic_model(&state, "/v1beta/models/custom%2Dcpa%2Dfoo/"));
        assert!(!path_has_synthetic_model(&state, "/v1beta/models/gemini-2.5-pro%3AgenerateContent"));
        assert_eq!(
            extract_path_model("/v1beta/projects/p/locations/us-central1/models/MODEL_PLACEHOLDER_M800:streamGenerateContent"),
            Some("MODEL_PLACEHOLDER_M800".to_owned())
        );
        assert_eq!(
            extract_path_model("/v1beta/projects/p/locations/us-central1:generateContent"),
            None
        );

        // 6. extract_model_from_json skips empty/whitespace/null/non-string per candidate.
        assert_eq!(
            extract_model_from_json(&json!({
                "model": "   ",
                "modelId": null,
                "model_id": 42,
                "aicode": { "experience": "custom-exp" }
            }))
            .as_deref(),
            Some("custom-exp")
        );
        assert_eq!(
            extract_model_from_json(&json!({
                "model": "",
                "request": { "model": null, "modelId": "custom-req-id" }
            }))
            .as_deref(),
            Some("custom-req-id")
        );
        assert_eq!(
            extract_model_from_json(&json!({
                "generateContentRequest": { "model": "", "aicode": { "experience": "custom-gcr" } }
            }))
            .as_deref(),
            Some("custom-gcr")
        );

        // 7. BAIC DNS label length <= 48 and no consecutive/leading/trailing hyphens.
        let loc_48 = "a".repeat(48);
        let loc_49 = "a".repeat(49);
        assert_eq!(
            baic_upstreams_for_path(&format!("/v1beta/projects/p/locations/{loc_48}:fetchConfig")),
            vec![
                format!("https://{loc_48}-businessaicode.googleapis.com"),
                BAICODE_ORIGIN.to_owned(),
            ]
        );
        assert_eq!(
            baic_upstreams_for_path(&format!("/v1beta/projects/p/locations/{loc_49}:fetchConfig")),
            vec![BAICODE_ORIGIN.to_owned()]
        );
        for bad_loc in ["us--central1", "-us-central1", "us-central1-"] {
            assert_eq!(
                baic_upstreams_for_path(&format!("/v1beta/projects/p/locations/{bad_loc}:fetchConfig")),
                vec![BAICODE_ORIGIN.to_owned()],
                "expected bad loc rejected: {bad_loc}"
            );
        }
        let norm_loc = normalize_route_path("/v1beta/projects/p/locations/us-central1%3AfetchConfig");
        assert_eq!(
            baic_upstreams_for_path(norm_loc.as_ref()),
            vec![
                "https://us-central1-businessaicode.googleapis.com".to_owned(),
                BAICODE_ORIGIN.to_owned(),
            ]
        );

        // 8. Loopback trailing-dot & extended self-loop checks (without allowing 0.0.0.0 as Host).
        assert!(is_self_loop_url("http://localhost.:24190/v1beta", 24190));
        assert!(is_self_loop_url("http://127.0.0.2:24190/v1beta", 24190));
        assert!(is_self_loop_url("http://0.0.0.0:24190/v1beta", 24190));
        assert!(is_self_loop_url("http://[::ffff:127.0.0.1]:24190/v1beta", 24190));
        let mut dot_host = HeaderMap::new();
        dot_host.insert("host", HeaderValue::from_static("localhost.:24190"));
        assert!(is_loopback_host(&dot_host));
        let mut any_host = HeaderMap::new();
        any_host.insert("host", HeaderValue::from_static("0.0.0.0:24190"));
        assert!(!is_loopback_host(&any_host));
    }

    #[tokio::test]
    async fn handle_proxy_blocks_percent_encoded_and_trailing_slash_synthetic_paths() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = Arc::new(AppState::new(store, false).expect("state"));

        for (method, uri) in [
            (Method::POST, "/v1beta/models/MODEL_PLACEHOLDER_M800%3AgenerateContent"),
            (Method::POST, "/v1beta/models/MODEL_PLACEHOLDER_M800%3AgenerateContent/"),
            (Method::POST, "/v1beta/models/%4DODEL_PLACEHOLDER_M800%3AunknownRpc/"),
            (Method::POST, "/v1beta/projects/p/locations/us-central1/models/MODEL_PLACEHOLDER_M800%3AcountTokens"),
        ] {
            let req = Request::builder()
                .method(method)
                .uri(uri)
                .header("host", "127.0.0.1:24190")
                .body(Body::from("{}"))
                .expect("req");
            let resp = handle_proxy(State(Arc::clone(&state)), req).await;
            assert_eq!(
                resp.status(),
                StatusCode::SERVICE_UNAVAILABLE,
                "expected 503 synthetic block for {uri}"
            );
        }
    }
}
