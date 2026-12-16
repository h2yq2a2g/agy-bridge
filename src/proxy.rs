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

use crate::AppState;
use crate::catalog::{
    extract_native_catalog_models, is_background_model, merge_catalog_with_icons,
    merge_orchestrator_roles,
};
use crate::config::{AuthStyle, BridgeConfig, ModelDisableReason, RemoteConfig};
use crate::routing::{RemoteCandidate, RouteDecision, resolve_route};

const CLOUD_CODE_DAILY: &str = "https://daily-cloudcode-pa.googleapis.com";
const CLOUD_CODE_PROD: &str = "https://cloudcode-pa.googleapis.com";
const AICODE_ORIGIN: &str = "https://aicode.googleapis.com";
const GEMINI_PUBLIC_ORIGIN: &str = "https://generativelanguage.googleapis.com";
/// Maximum buffered JSON / SSE line payload (`32 MiB`).
pub const MAX_JSON_BODY: usize = 32 * 1024 * 1024;
const MAX_ERROR_BODY: usize = 1024 * 1024;
const BRIDGE_CLIENT_HEADER: &str = concat!("agy-bridge/", env!("CARGO_PKG_VERSION"));

/// Top-level fallback handler that routes Cloud Code, AICode, and Gemini wire requests.
pub async fn handle_proxy(State(state): State<Arc<AppState>>, req: Request<Body>) -> Response<Body> {
    if !is_loopback_host(req.headers()) {
        return json_error(StatusCode::FORBIDDEN, "forbidden host header");
    }

    let method = req.method().clone();
    let uri = req.uri().clone();
    let path = uri.path().to_owned();
    let path_and_query = uri
        .path_and_query()
        .map_or_else(|| path.clone(), |pq| pq.as_str().to_owned());
    let headers = req.headers().clone();

    let body_bytes = match axum::body::to_bytes(req.into_body(), MAX_JSON_BODY).await {
        Ok(b) => b,
        Err(e) => return json_error(StatusCode::PAYLOAD_TOO_LARGE, &format!("body read failed: {e}")),
    };

    let started = Instant::now();

    // 1. Cloud Code routes (/v1internal:...)
    if is_cloud_code_path(&path) {
        if method == Method::POST && path == "/v1internal:fetchAvailableModels" {
            return handle_cloud_code_catalog(state, &method, &path_and_query, &headers, body_bytes, started).await;
        }
        if method == Method::POST && path == "/v1internal:loadCodeAssist" {
            return handle_cloud_code_load_assist(state, &method, &path_and_query, &headers, body_bytes, started).await;
        }
        if method == Method::POST && path == "/v1internal:countTokens" {
            return handle_count_tokens(state, &path_and_query, None, &headers, body_bytes, true, started).await;
        }
        if method == Method::POST && path == "/v1internal:listExperiments" {
            state.traffic.set_detected_route("cloud_code");
            return handle_experiments_mutate(
                state,
                &method,
                &path_and_query,
                &headers,
                body_bytes,
                &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD],
                started,
            )
            .await;
        }
        if method == Method::POST
            && (path == "/v1internal:streamGenerateContent" || path == "/v1internal:generateContent")
        {
            let is_stream = path.contains("streamGenerateContent")
                || uri.query().is_some_and(|q| q.contains("alt=sse"));
            return handle_cloud_code_generation(
                state,
                &path_and_query,
                &headers,
                body_bytes,
                is_stream,
                started,
            )
            .await;
        }

        return passthrough_upstreams(
            &state,
            &method,
            &path_and_query,
            &headers,
            body_bytes,
            &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD],
            started,
            "cloud_code",
        )
        .await;
    }

    // 2. AICode routes (/v1alpha:..., /v1main:..., /v1beta:...)
    if is_aicode_path(&path) {
        state.traffic.set_detected_route("aicode");
        if path.ends_with(":fetchConfig") {
            return handle_experiments_mutate(
                state,
                &method,
                &path_and_query,
                &headers,
                body_bytes,
                &[AICODE_ORIGIN],
                started,
            )
            .await;
        }
        return passthrough_upstreams(
            &state,
            &method,
            &path_and_query,
            &headers,
            body_bytes,
            &[AICODE_ORIGIN],
            started,
            "aicode",
        )
        .await;
    }

    // 3. Standard Gemini API routes (/v1beta/models/...)
    if method == Method::POST
        && let Some((model_name, action)) = parse_standard_gemini_action(&path)
    {
        if action == "countTokens" {
            return handle_count_tokens(
                state,
                &path_and_query,
                Some(&model_name),
                &headers,
                body_bytes,
                false,
                started,
            )
            .await;
        }
        if action == "streamGenerateContent" || action == "generateContent" {
            let is_stream = action == "streamGenerateContent"
                || uri.query().is_some_and(|q| q.contains("alt=sse"));
            return handle_standard_gemini_generation(
                state,
                &path_and_query,
                &model_name,
                &headers,
                body_bytes,
                is_stream,
                started,
            )
            .await;
        }
    }

    if path.starts_with("/v1beta/") || path.starts_with("/v1/") {
        return passthrough_upstreams(
            &state,
            &method,
            &path_and_query,
            &headers,
            body_bytes,
            &[GEMINI_PUBLIC_ORIGIN],
            started,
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
                state.set_preferred_cloud_code(origin);
            }
            resp
        }
        Err(err) => {
            warn!(error = %err, "cloud code catalog upstream failed, serving cached/remote fallback");
            return fallback_catalog_response(&state, &cfg, method, path_and_query, started);
        }
    };

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let raw = match read_decompressed(resp).await {
        Ok(b) => b,
        Err(err) => {
            if let Some(cached) = state.cached_native_catalog()
                && let Ok(mut doc) = serde_json::from_slice::<Value>(&cached)
            {
                warn!(error = %err, "catalog decode failed, serving cached catalog + remote models");
                let cached_icons = state.catalog_icons();
                let saved_slots = state.catalog_slots();
                let (slots, _) = merge_catalog_with_icons(&mut doc, &cfg, Some(&cached_icons), Some(&saved_slots));
                state.set_catalog_slots(slots);
                return cached_json_response(
                    &state,
                    method,
                    path_and_query,
                    "catalog",
                    "cached_catalog",
                    started,
                    serde_json::to_vec(&doc).unwrap_or(cached),
                );
            }
            return json_error(StatusCode::BAD_GATEWAY, &format!("catalog decode failed: {err}"));
        }
    };

    if status.is_server_error() {
        warn!(status = status.as_u16(), "cloud code catalog returned 5xx, serving cached/remote fallback");
        if state.cached_native_catalog().is_some()
            || cfg.master_mode == crate::config::MasterMode::Remote
        {
            return fallback_catalog_response(&state, &cfg, method, path_and_query, started);
        }
        return build_passthrough_response(status, &resp_headers, raw, true);
    }

    if !status.is_success() {
        return build_passthrough_response(status, &resp_headers, raw, true);
    }

    let mut doc: Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(_) => return build_passthrough_response(status, &resp_headers, raw, true),
    };
    state.set_cached_native_catalog(&raw);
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

    let out = serde_json::to_vec(&doc).unwrap_or(raw);
    build_passthrough_response(status, &resp_headers, out, true)
}

fn fallback_catalog_response(
    state: &AppState,
    cfg: &BridgeConfig,
    method: &Method,
    path_and_query: &str,
    started: Instant,
) -> Response<Body> {
    let mut doc = state
        .cached_native_catalog()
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
                state.set_preferred_cloud_code(origin);
                let raw = match read_decompressed(resp).await {
                    Ok(b) => b,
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
                state.set_cached_load_code_assist(auth_key, &raw);
                return build_passthrough_response(status, &resp_headers, raw, true);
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
            let raw = read_decompressed(resp).await.unwrap_or_default();
            build_passthrough_response(status, &resp_headers, raw, true)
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

async fn handle_experiments_mutate(
    state: Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    default_upstreams: &[&str],
    started: Instant,
) -> Response<Body> {
    let cfg = state.config_snapshot();
    let upstreams: Vec<String> = if default_upstreams.len() > 1 {
        state.cloud_code_upstreams()
    } else {
        default_upstreams.iter().map(|s| (*s).to_owned()).collect()
    };
    let timeout = if default_upstreams.len() == 1 {
        Some(Duration::from_secs(2))
    } else {
        Some(Duration::from_secs(10))
    };

    let (resp, origin) = match send_upstream(&state.http, &upstreams, method, path_and_query, headers, &body, false, timeout).await {
        Ok(pair) => pair,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("experiments upstream error: {err}")),
    };
    if default_upstreams.len() > 1 && resp.status().is_success() {
        state.set_preferred_cloud_code(origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let raw = match read_decompressed(resp).await {
        Ok(b) => b,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("experiments decode failed: {err}")),
    };
    if !status.is_success() {
        return build_passthrough_response(status, &resp_headers, raw, true);
    }

    let out = if let Ok(mut doc) = serde_json::from_slice::<Value>(&raw) {
        if default_upstreams.len() == 1 {
            if let Some(obj) = doc.as_object_mut()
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
        if merge_orchestrator_roles(&mut doc, &cfg) {
            info!(path = %redact_path_query(path_and_query), "injected orchestrator/executor roles into experiments");
            serde_json::to_vec(&doc).unwrap_or(raw)
        } else {
            raw
        }
    } else {
        raw
    };

    let elapsed = u64::try_from(started.elapsed().as_millis()).unwrap_or(0);
    state.traffic.record(
        method.as_str(),
        path_and_query,
        "experiments",
        "system",
        "roles_sync",
        None,
        status.as_u16(),
        elapsed,
        false,
        false,
        None,
    );

    build_passthrough_response(status, &resp_headers, out, true)
}

async fn handle_cloud_code_generation(
    state: Arc<AppState>,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    is_stream: bool,
    started: Instant,
) -> Response<Body> {
    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(err) => return json_error(StatusCode::BAD_REQUEST, &format!("invalid json body: {err}")),
    };

    let requested_model = parsed
        .get("model")
        .and_then(Value::as_str)
        .or_else(|| parsed.get("modelId").and_then(Value::as_str))
        .or_else(|| parsed.get("model_id").and_then(Value::as_str))
        .unwrap_or("unknown")
        .to_owned();

    let is_web_search = detect_web_search(&parsed);
    let slot_model = state.resolve_catalog_slot(&requested_model);
    let is_synthetic = is_bridge_synthetic_model(&requested_model, slot_model.as_deref());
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
            drop(parsed);
            debug!(model = %requested_model, rule = ?matched_rule, "routing to native Google account");
            let upstreams = state.cloud_code_upstreams();
            stream_account_passthrough(
                state,
                &cfg,
                &upstreams,
                &Method::POST,
                path_and_query,
                headers,
                body,
                &requested_model,
                matched_rule,
                is_stream,
                is_web_search,
                started,
            )
            .await
        }
        RouteDecision::Remote { chain, matched_rule } => {
            drop(body);
            let session = extract_session_meta(&parsed, headers);
            let gemini_payload = unwrap_cloud_code_request(parsed);
            dispatch_remote_chain(
                state,
                &cfg,
                &chain,
                route_model,
                path_and_query,
                gemini_payload,
                session,
                is_stream,
                true,
                is_web_search,
                matched_rule,
                started,
            )
            .await
        }
    }
}

async fn handle_standard_gemini_generation(
    state: Arc<AppState>,
    path_and_query: &str,
    model_name: &str,
    headers: &HeaderMap,
    body: Bytes,
    is_stream: bool,
    started: Instant,
) -> Response<Body> {
    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(v) => v,
        Err(err) => return json_error(StatusCode::BAD_REQUEST, &format!("invalid json body: {err}")),
    };
    let is_web_search = detect_web_search(&parsed);
    let slot_model = state.resolve_catalog_slot(model_name);
    let is_synthetic = is_bridge_synthetic_model(model_name, slot_model.as_deref());
    if !is_synthetic {
        state
            .traffic
            .record_native_hit(model_name, is_background_model(model_name));
    }
    let cfg = state.config_snapshot();
    if !is_synthetic && cfg.auto_map_native && !has_synced_model_for_native(&cfg, model_name) {
        state.trigger_auto_sync("unknown-native-model");
    }
    let route_model = slot_model.as_deref().unwrap_or(model_name);

    match resolve_route(&cfg, route_model, is_web_search) {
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
            drop(parsed);
            stream_account_passthrough(
                state,
                &cfg,
                &[GEMINI_PUBLIC_ORIGIN.to_owned()],
                &Method::POST,
                path_and_query,
                headers,
                body,
                model_name,
                matched_rule,
                is_stream,
                is_web_search,
                started,
            )
            .await
        }
        RouteDecision::Remote { chain, matched_rule } => {
            drop(body);
            let session = extract_session_meta(&parsed, headers);
            let payload = sanitize_gemini_body(parsed);
            dispatch_remote_chain(
                state,
                &cfg,
                &chain,
                route_model,
                path_and_query,
                payload,
                session,
                is_stream,
                false,
                is_web_search,
                matched_rule,
                started,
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
    started: Instant,
) -> Response<Body> {
    let Ok(parsed) = serde_json::from_slice::<Value>(&body) else {
        let origins: &[&str] = if wrap_cloud_code {
            &[CLOUD_CODE_DAILY, CLOUD_CODE_PROD]
        } else {
            &[GEMINI_PUBLIC_ORIGIN]
        };
        let label = if wrap_cloud_code { "cloud_code" } else { "gemini" };
        return passthrough_upstreams(&state, &Method::POST, path_and_query, headers, body, origins, started, label).await;
    };

    let requested_model = path_model
        .map(ToOwned::to_owned)
        .or_else(|| {
            parsed
                .get("model")
                .and_then(Value::as_str)
                .or_else(|| parsed.get("modelId").and_then(Value::as_str))
                .or_else(|| parsed.get("model_id").and_then(Value::as_str))
                .or_else(|| {
                    parsed
                        .get("request")
                        .and_then(|r| r.get("model"))
                        .and_then(Value::as_str)
                })
                .map(ToOwned::to_owned)
        })
        .unwrap_or_else(|| "unknown".to_owned());

    let cfg = state.config_snapshot();
    let slot_model = state.resolve_catalog_slot(&requested_model);
    let is_synthetic = is_bridge_synthetic_model(&requested_model, slot_model.as_deref());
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
                started,
                label,
            )
            .await;
        }
        RouteDecision::Account { .. } => Vec::new(),
        RouteDecision::Remote { chain, .. } => chain,
    };

    drop(body);
    let session = extract_session_meta(&parsed, headers);
    let mut gemini_payload = if wrap_cloud_code {
        unwrap_cloud_code_request(parsed)
    } else {
        sanitize_gemini_body(parsed)
    };
    let bound_port = state.bound_port();
    let has_google_remote = chain.iter().any(|c| is_google_api_url(&c.remote.base_url));
    let default_bytes = serde_json::to_vec(&gemini_payload).ok().map(Bytes::from);
    let google_bytes = if has_google_remote {
        let mut copy = gemini_payload.clone();
        if let Some(obj) = copy.as_object_mut() {
            obj.remove("labels");
        }
        serde_json::to_vec(&copy).ok().map(Bytes::from)
    } else {
        None
    };

    if let Some(ref payload_bytes) = default_bytes {
        for candidate in &chain {
            let target_url = build_gemini_action_url(
                &candidate.remote,
                &candidate.model.upstream_model,
                "countTokens",
                None,
            );
            if is_self_loop_url(&target_url, bound_port) {
                continue;
            }
            let body_for_remote = if is_google_api_url(&candidate.remote.base_url) {
                google_bytes.as_ref().unwrap_or(payload_bytes)
            } else {
                payload_bytes
            };
            let req = state
                .http
                .post(&target_url)
                .timeout(Duration::from_secs(5))
                .header("content-type", "application/json")
                .body(body_for_remote.clone());
            let req = apply_remote_headers(req, &candidate.remote, Some(&session));
            if let Ok(resp) = req.send().await
                && resp.status().is_success()
                && let Ok(raw) = read_bounded_bytes(resp, MAX_ERROR_BODY).await
                && let Ok(val) = serde_json::from_slice::<Value>(&raw)
                && (val.get("totalTokens").is_some() || val.get("totalBillableCharacters").is_some())
            {
                return json_ok(&val);
            }
        }
    }

    let estimated = if let Some(ref bytes) = default_bytes {
        u64::try_from(bytes.len() / 4).unwrap_or(1).max(1)
    } else {
        estimate_tokens_from_gemini_body(&gemini_payload)
    };
    let _ = &mut gemini_payload;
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
) -> Response<Body> {
    let default_payload = match serde_json::to_vec(&gemini_payload) {
        Ok(b) => Bytes::from(b),
        Err(err) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("serialize failed: {err}")),
    };
    let google_payload = if chain.iter().any(|c| is_google_api_url(&c.remote.base_url)) {
        if let Some(obj) = gemini_payload.as_object_mut() {
            obj.remove("labels");
        }
        serde_json::to_vec(&gemini_payload).ok().map(Bytes::from)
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
        let body_bytes = if is_google_api_url(&candidate.remote.base_url) {
            google_payload.as_ref().unwrap_or(&default_payload)
        } else {
            &default_payload
        };
        let max_attempts = if chain.len() == 1 { 2 } else { 1 };

        for attempt in 0..max_attempts {
            let req_builder = state
                .http
                .post(&target_url)
                .header("content-type", "application/json")
                .body(body_bytes.clone());
            let req_builder = apply_remote_headers(req_builder, &candidate.remote, Some(&session));

            let send_res = tokio::time::timeout(ttfb_timeout, req_builder.send()).await;
            let resp = match send_res {
                Ok(Ok(r)) => r,
                Ok(Err(err)) => {
                    let clean_err = err.without_url().to_string();
                    last_error.clone_from(&clean_err);
                    warn!(
                        remote = %candidate.remote.id,
                        model = %candidate.model.upstream_model,
                        attempt = attempt + 1,
                        error = %clean_err,
                        "remote request failed"
                    );
                    if attempt + 1 < max_attempts {
                        tokio::time::sleep(Duration::from_millis(250)).await;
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
                        tokio::time::sleep(Duration::from_millis(250)).await;
                        continue;
                    }
                    break;
                }
            };

            let status = resp.status();
            if is_retryable_remote_status(status) {
                if attempt + 1 < max_attempts {
                    last_status = status;
                    last_error = format!("HTTP {} from {}", status.as_u16(), candidate.remote.name);
                    warn!(
                        remote = %candidate.remote.id,
                        status = status.as_u16(),
                        attempt = attempt + 1,
                        "transient remote error, retrying same candidate"
                    );
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    continue;
                }
                if idx + 1 < chain.len() {
                    last_status = status;
                    last_error = format!("HTTP {} from {}", status.as_u16(), candidate.remote.name);
                    warn!(remote = %candidate.remote.id, status = status.as_u16(), "trying fallback model");
                    break;
                }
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

            if !is_stream {
                let raw = match tokio::time::timeout(
                    ttfb_timeout,
                    read_bounded_bytes(resp, MAX_JSON_BODY),
                )
                .await
                {
                    Ok(Ok(b)) => b,
                    Ok(Err(err)) => {
                        return json_error(StatusCode::BAD_GATEWAY, &format!("remote read failed: {err}"));
                    }
                    Err(_) => {
                        return json_error(StatusCode::GATEWAY_TIMEOUT, "remote response body timed out");
                    }
                };
                let out = if wrap_cloud_code {
                    wrap_non_stream_cloud_code(&raw)
                } else {
                    raw
                };
                return Response::builder()
                    .status(status)
                    .header("content-type", "application/json")
                    .body(Body::from(out))
                    .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "response build failed"));
            }

            return stream_gemini_sse(resp, wrap_cloud_code, ttfb_timeout);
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
) -> Response<Body> {
    let (tx, rx) = mpsc::channel::<std::result::Result<Bytes, std::io::Error>>(32);
    let mut byte_stream = resp.bytes_stream();

    tokio::spawn(async move {
        if !wrap_cloud_code {
            loop {
                let next_item = tokio::select! {
                    biased;
                    () = tx.closed() => return,
                    item = tokio::time::timeout(chunk_idle_timeout, byte_stream.next()) => item,
                };
                match next_item {
                    Ok(Some(Ok(bytes))) => {
                        if tx.send(Ok(bytes)).await.is_err() {
                            return;
                        }
                    }
                    Ok(Some(Err(err))) => {
                        let msg = err.without_url().to_string();
                        warn!(error = %msg, "SSE passthrough stream error");
                        let _ = tx.send(Err(std::io::Error::other(msg))).await;
                        return;
                    }
                    Ok(None) => return,
                    Err(_) => {
                        warn!("SSE passthrough stream idle timeout");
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
        }

        let mut byte_buf: Vec<u8> = Vec::new();
        let mut pending_data: Vec<String> = Vec::new();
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
                            let pending_bytes: usize = pending_data.iter().map(String::len).sum();
                            if pending_bytes.saturating_add(part.len()) > MAX_JSON_BODY {
                                warn!("SSE event data buffer exceeded 32 MiB limit");
                                let _ = tx
                                    .send(Err(std::io::Error::other(
                                        "SSE event data buffer exceeded 32 MiB limit",
                                    )))
                                    .await;
                                return;
                            }
                            pending_data.push(part.to_owned());
                            continue;
                        }
                        if !pending_data.is_empty() {
                            let joined = pending_data.join("\n");
                            pending_data.clear();
                            let out = transform_sse_data_payload(&joined);
                            if tx.send(Ok(Bytes::from(out))).await.is_err() {
                                return;
                            }
                        }
                        if tx.send(Ok(Bytes::from(format!("{raw_line}\n")))).await.is_err() {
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
                pending_data.push(part.to_owned());
            } else {
                if !pending_data.is_empty() {
                    let joined = pending_data.join("\n");
                    pending_data.clear();
                    let _ = tx.send(Ok(Bytes::from(transform_sse_data_payload(&joined)))).await;
                }
                if !line.trim().is_empty() {
                    let _ = tx.send(Ok(Bytes::from(format!("{line}\n")))).await;
                }
            }
        }
        if !pending_data.is_empty() {
            let joined = pending_data.join("\n");
            let _ = tx.send(Ok(Bytes::from(transform_sse_data_payload(&joined)))).await;
        }
    });

    let stream = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    });

    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", "text/event-stream; charset=utf-8")
        .header("cache-control", "no-cache")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "sse build failed"))
}

fn transform_sse_data_payload(data: &str) -> String {
    let trimmed = data.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return format!("data: {trimmed}\n");
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        let mut out = String::new();
        for seg in data.split('\n') {
            out.push_str("data: ");
            out.push_str(seg);
            out.push('\n');
        }
        return out;
    };
    if val.get("response").is_some() {
        return match serde_json::to_string(&val) {
            Ok(s) => format!("data: {s}\n"),
            Err(_) => format!("data: {trimmed}\n"),
        };
    }
    let wrapped = json!({ "response": val });
    match serde_json::to_string(&wrapped) {
        Ok(s) => format!("data: {s}\n"),
        Err(_) => format!("data: {trimmed}\n"),
    }
}

#[cfg(test)]
fn transform_sse_line(line: &str) -> String {
    let Some(data) = line.strip_prefix("data:") else {
        return format!("{line}\n");
    };
    transform_sse_data_payload(data)
}

fn wrap_non_stream_cloud_code(raw: &[u8]) -> Vec<u8> {
    let Ok(val) = serde_json::from_slice::<Value>(raw) else {
        return raw.to_vec();
    };
    if val.get("response").is_some() {
        return raw.to_vec();
    }
    serde_json::to_vec(&json!({ "response": val })).unwrap_or_else(|_| raw.to_vec())
}

#[allow(clippy::too_many_arguments)]
async fn stream_account_passthrough(
    state: Arc<AppState>,
    cfg: &BridgeConfig,
    upstreams: &[String],
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    requested_model: &str,
    matched_rule: Option<String>,
    is_stream: bool,
    is_web_search: bool,
    started: Instant,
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
    if upstreams.len() > 1 && resp.status().is_success() {
        state.set_preferred_cloud_code(origin);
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

    let stream = idle_timeout_stream(resp.bytes_stream(), idle_timeout);
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), &resp_headers, false);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "stream build failed"))
}

#[allow(clippy::too_many_arguments)]
async fn passthrough_upstreams(
    state: &Arc<AppState>,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: Bytes,
    origins: &[&str],
    started: Instant,
    label: &str,
) -> Response<Body> {
    let upstreams: Vec<String> = if origins.len() > 1 {
        state.cloud_code_upstreams()
    } else {
        origins.iter().map(|s| (*s).to_owned()).collect()
    };
    let idle_timeout = Duration::from_secs(state.config_snapshot().server.upstream_timeout_sec.max(15));

    let (resp, origin) = match send_upstream(
        &state.http,
        &upstreams,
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
    if origins.len() > 1 && resp.status().is_success() {
        state.set_preferred_cloud_code(origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let _ = started.elapsed();
    let stream = idle_timeout_stream(resp.bytes_stream(), idle_timeout);
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), &resp_headers, false);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "passthrough build failed"))
}

fn idle_timeout_stream<S>(
    inner: S,
    idle_timeout: Duration,
) -> impl futures_util::Stream<Item = std::result::Result<Bytes, std::io::Error>> + Send + 'static
where
    S: futures_util::Stream<Item = std::result::Result<Bytes, reqwest::Error>> + Unpin + Send + 'static,
{
    futures_util::stream::unfold(
        (inner, idle_timeout, false),
        |(mut s, timeout, done)| async move {
            if done {
                return None;
            }
            match tokio::time::timeout(timeout, s.next()).await {
                Ok(Some(Ok(bytes))) => Some((Ok(bytes), (s, timeout, false))),
                Ok(Some(Err(err))) => Some((
                    Err(std::io::Error::other(err.without_url().to_string())),
                    (s, timeout, true),
                )),
                Ok(None) => None,
                Err(_) => Some((
                    Err(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        "upstream response stream idle timeout",
                    )),
                    (s, timeout, true),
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
            | "x-session-id"
            | "x-parent-session-id"
            | "x-conversation-id"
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
    upstreams: &[String],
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
        let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes())
            .map_err(|e| format!("invalid method: {e}"))?;
        let mut req_builder = client.request(req_method, &target);

        for (name, value) in headers {
            let lower = name.as_str().to_ascii_lowercase();
            if should_strip_upstream_header(&lower, &connection_hops, preserve_encoding) {
                continue;
            }
            req_builder = req_builder.header(name.as_str(), value.as_bytes());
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
                    last_resp = Some((resp, origin.clone()));
                    continue;
                }
                return Ok((resp, origin.clone()));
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
    if let Some(len) = resp.content_length()
        && len > max_bytes as u64
    {
        return Err(format!("response exceeded {max_bytes} byte limit"));
    }
    let mut stream = resp.bytes_stream();
    let mut out = Vec::new();
    while let Some(chunk) = stream.next().await {
        let bytes = chunk.map_err(|e| e.without_url().to_string())?;
        if out.len().saturating_add(bytes.len()) > max_bytes {
            return Err(format!("response exceeded {max_bytes} byte limit"));
        }
        out.extend_from_slice(&bytes);
    }
    Ok(out)
}

async fn read_decompressed(resp: reqwest::Response) -> std::result::Result<Vec<u8>, String> {
    let is_gzip = resp
        .headers()
        .get("content-encoding")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("gzip"));
    let bytes = tokio::time::timeout(
        Duration::from_secs(30),
        read_bounded_bytes(resp, MAX_JSON_BODY),
    )
    .await
    .map_err(|_| "upstream response body read timed out".to_owned())??;
    if !is_gzip {
        return Ok(bytes);
    }
    let mut decoder = GzDecoder::new(bytes.as_slice()).take((MAX_JSON_BODY + 1) as u64);
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| e.to_string())?;
    if out.len() > MAX_JSON_BODY {
        return Err(format!("decompressed response exceeded {MAX_JSON_BODY} byte limit"));
    }
    Ok(out)
}

fn build_passthrough_response(
    status: StatusCode,
    upstream_headers: &reqwest::header::HeaderMap,
    body: Vec<u8>,
    strip_encoding: bool,
) -> Response<Body> {
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), upstream_headers, strip_encoding);
    if let Some(hdrs) = builder.headers_mut() {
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
) {
    let Some(dst) = dst else {
        return;
    };
    for (name, value) in src {
        let lower = name.as_str().to_ascii_lowercase();
        if matches!(lower.as_str(), "connection" | "content-length" | "transfer-encoding") {
            continue;
        }
        if strip_encoding && lower == "content-encoding" {
            continue;
        }
        if let (Ok(hn), Ok(hv)) = (
            HeaderName::from_bytes(name.as_str().as_bytes()),
            HeaderValue::from_bytes(value.as_bytes()),
        ) {
            dst.append(hn, hv);
        }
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
struct SessionMeta {
    session_id: Option<String>,
    parent_session_id: Option<String>,
    conversation_id: Option<String>,
    request_type: Option<String>,
    goog_request_reason: Option<String>,
    vertex_shared_request_type: Option<String>,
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

fn extract_session_meta(parsed: &Value, headers: &HeaderMap) -> SessionMeta {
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

    let conversation_id = lookup_str("conversationId")
        .or_else(|| lookup_str("conversation_id"))
        .or_else(|| lookup_str("userPromptId"))
        .or_else(|| lookup_label("root_cascade_id"))
        .or_else(|| header_id("x-conversation-id"));
    let session_id = lookup_str("sessionId")
        .or_else(|| lookup_str("session_id"))
        .or_else(|| lookup_label("cascade_id"))
        .or_else(|| header_id("x-session-id"))
        .or_else(|| header_id("x-antigravity-session-id"))
        .or_else(|| conversation_id.clone());
    let parent_session_id = lookup_str("parentSessionId")
        .or_else(|| lookup_str("parent_session_id"))
        .or_else(|| lookup_label("parent_cascade_id"))
        .or_else(|| lookup_label("root_cascade_id"))
        .or_else(|| header_id("x-parent-session-id"))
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
    let clean_host = host.trim_start_matches('[').trim_end_matches(']');
    let is_loopback = clean_host.eq_ignore_ascii_case("127.0.0.1")
        || clean_host.eq_ignore_ascii_case("localhost")
        || clean_host == "::1";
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

fn authorization_fingerprint(headers: &HeaderMap) -> u64 {
    let Some(val) = headers.get(axum::http::header::AUTHORIZATION) else {
        return 0;
    };
    // 64-bit FNV-1a hash so we can key per-account caches without retaining the bearer token.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in val.as_bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn is_bridge_synthetic_model(requested: &str, slot_model: Option<&str>) -> bool {
    if slot_model.is_some() {
        return true;
    }
    let clean = requested.trim().trim_start_matches("models/");
    let lower = clean.to_ascii_lowercase();
    if lower.starts_with("custom-") {
        return true;
    }
    if let Some(num_str) = lower.strip_prefix("model_placeholder_m")
        && let Ok(num) = num_str.parse::<u32>()
        && (800..=1650).contains(&num)
    {
        return true;
    }
    false
}

fn apply_remote_headers(
    mut req_builder: reqwest::RequestBuilder,
    remote: &RemoteConfig,
    session: Option<&SessionMeta>,
) -> reqwest::RequestBuilder {
    let is_google = is_google_api_url(&remote.base_url);
    if !remote.api_key.trim().is_empty() {
        match remote.auth_style {
            AuthStyle::GoogApiKey => {
                req_builder = req_builder.header("x-goog-api-key", remote.api_key.trim());
            }
            AuthStyle::Bearer => {
                req_builder = req_builder.header(
                    "authorization",
                    format!("Bearer {}", remote.api_key.trim()),
                );
            }
        }
    }
    let mut has_session_hdr = false;
    let mut has_parent_session_hdr = false;
    let mut has_conv_hdr = false;
    let mut has_bridge_client_hdr = false;
    let mut has_bridge_req_type_hdr = false;
    let mut has_goog_reason_hdr = false;
    let mut has_vertex_shared_hdr = false;
    for (k, v) in &remote.custom_headers {
        let key = k.trim();
        if !key.is_empty() {
            if key.eq_ignore_ascii_case("x-session-id") {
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
    }
    if !is_google && !has_bridge_client_hdr {
        req_builder = req_builder.header("x-agy-bridge-client", BRIDGE_CLIENT_HEADER);
    }
    if let Some(meta) = session {
        if !is_google {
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

fn estimate_tokens_from_gemini_body(payload: &Value) -> u64 {
    let serialized = serde_json::to_vec(payload).unwrap_or_default();
    u64::try_from(serialized.len() / 4).unwrap_or(1).max(1)
}

/// Detect whether a Cloud Code or Gemini request represents a Web Search grounding turn.
#[must_use]
pub fn detect_web_search(body: &Value) -> bool {
    if body
        .get("requestType")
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

fn unwrap_cloud_code_request(mut parsed: Value) -> Value {
    let (mut inner, outer_labels) = if let Some(obj) = parsed.as_object_mut()
        && let Some(req) = obj.remove("request")
    {
        let outer_labels = obj
            .remove("labels")
            .and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            });
        (req, outer_labels)
    } else {
        (parsed, None)
    };

    if let Some(outer) = outer_labels
        && let Some(inner_obj) = inner.as_object_mut()
    {
        match inner_obj.get_mut("labels").and_then(Value::as_object_mut) {
            Some(inner_labels) => {
                for (k, v) in outer {
                    inner_labels.entry(k).or_insert(v);
                }
            }
            None => {
                inner_obj.insert("labels".to_owned(), Value::Object(outer));
            }
        }
    }

    sanitize_gemini_body(inner)
}

fn sanitize_gemini_body(mut val: Value) -> Value {
    if let Some(obj) = val.as_object_mut() {
        for key in [
            "model",
            "modelId",
            "model_id",
            "stream",
            "sessionId",
            "session_id",
            "conversationId",
            "conversation_id",
            "parentSessionId",
            "parent_session_id",
            "userPromptId",
            "requestType",
            "request_type",
            "project",
            "requestId",
            "userAgent",
        ] {
            obj.remove(key);
        }
    }
    val
}

fn is_cloud_code_path(path: &str) -> bool {
    path.starts_with("/v1internal:") || path.starts_with("/v1internal/")
}

fn is_aicode_path(path: &str) -> bool {
    path.starts_with("/v1alpha:")
        || path.starts_with("/v1alpha/")
        || path.starts_with("/v1main:")
        || path.starts_with("/v1main/")
        || path.starts_with("/v1beta:")
}

fn parse_standard_gemini_action(path: &str) -> Option<(String, String)> {
    let rest = path
        .strip_prefix("/v1beta/models/")
        .or_else(|| path.strip_prefix("/v1/models/"))?;
    let (model, action) = rest.split_once(':')?;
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
    let host = authority.host().trim_start_matches('[').trim_end_matches(']');
    host.eq_ignore_ascii_case("127.0.0.1")
        || host.eq_ignore_ascii_case("localhost")
        || host == "::1"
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
        let tokens = estimate_tokens_from_gemini_body(&json!({
            "contents": [{ "role": "user", "parts": [{ "text": "hello world" }] }]
        }));
        assert!(tokens >= 10);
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
        assert_eq!(req.headers().get("x-goog-api-key").and_then(|v| v.to_str().ok()), Some("AIza-test"));
        assert_eq!(
            req.headers().get("x-goog-request-reason").and_then(|v| v.to_str().ok()),
            Some("agent_turn")
        );
    }

    #[test]
    fn redact_path_query_masks_keys_and_unwrap_merges_labels_and_strips_internal_keys() {
        assert_eq!(
            redact_path_query("/v1beta/models/gemini:streamGenerateContent?alt=sse&key=AIzaSecret123&access_token=tok"),
            "/v1beta/models/gemini:streamGenerateContent?alt=sse&key=[redacted]&access_token=[redacted]"
        );

        let unwrapped = unwrap_cloud_code_request(json!({
            "project": "proj-1",
            "requestId": "req-1",
            "userAgent": "antigravity",
            "requestType": "agent",
            "labels": { "outer_only": "v1", "shared": "outer" },
            "request": {
                "contents": [],
                "session_id": "s1",
                "conversation_id": "c1",
                "userPromptId": "p1",
                "request_type": "agent",
                "labels": { "shared": "inner", "inner_only": "v2" }
            }
        }));
        assert_eq!(unwrapped["labels"]["outer_only"], "v1");
        assert_eq!(unwrapped["labels"]["shared"], "inner");
        assert_eq!(unwrapped["labels"]["inner_only"], "v2");
        for removed in [
            "session_id",
            "conversation_id",
            "userPromptId",
            "requestType",
            "request_type",
            "project",
            "requestId",
            "userAgent",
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

        assert!(is_bridge_synthetic_model("custom-cpa-foo", None));
        assert!(is_bridge_synthetic_model("MODEL_PLACEHOLDER_M800", None));
        assert!(is_bridge_synthetic_model("MODEL_PLACEHOLDER_M1650", None));
        assert!(is_bridge_synthetic_model("MODEL_PLACEHOLDER_M334", Some("cpa/foo")));
        assert!(!is_bridge_synthetic_model("MODEL_PLACEHOLDER_M501", None));
        assert!(!is_bridge_synthetic_model("gemini-3-flash", None));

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
            supports_images: true,
            supports_thinking: true,
        });
        assert!(!has_synced_model_for_native(&cfg, "sync-off-model"));
        assert!(has_synced_model_for_native(&cfg, "user-off-model"));
    }
}
