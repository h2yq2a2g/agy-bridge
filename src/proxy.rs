//! Local Gemini-wire HTTP proxy for Cloud Code, AICode, and standard Gemini API traffic.

use std::convert::Infallible;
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

use crate::AppState;
use crate::catalog::{
    extract_native_catalog_models, is_background_model, merge_catalog_with_icons,
    merge_orchestrator_roles,
};
use crate::config::{AuthStyle, BridgeConfig, RemoteConfig};
use crate::routing::{RemoteCandidate, RouteDecision, resolve_route};

const CLOUD_CODE_DAILY: &str = "https://daily-cloudcode-pa.googleapis.com";
const CLOUD_CODE_PROD: &str = "https://cloudcode-pa.googleapis.com";
const AICODE_ORIGIN: &str = "https://aicode.googleapis.com";
const GEMINI_PUBLIC_ORIGIN: &str = "https://generativelanguage.googleapis.com";
const MAX_JSON_BODY: usize = 32 * 1024 * 1024;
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

    passthrough_upstreams(
        &state,
        &method,
        &path_and_query,
        &headers,
        body_bytes,
        &[GEMINI_PUBLIC_ORIGIN],
        started,
        "gemini",
    )
    .await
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
                        if let Some(cached) = state.cached_load_code_assist() {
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
                state.set_cached_load_code_assist(&raw);
                return build_passthrough_response(status, &resp_headers, raw, true);
            }
            if status.is_server_error()
                && let Some(cached) = state.cached_load_code_assist()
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
            if let Some(cached) = state.cached_load_code_assist() {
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
            info!(path = %path_and_query, "injected orchestrator/executor roles into experiments");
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
    if slot_model.is_none() {
        state
            .traffic
            .record_native_hit(&requested_model, is_background_model(&requested_model));
    }
    let cfg = state.config_snapshot();
    if slot_model.is_none() && cfg.auto_map_native && !has_synced_model_for_native(&cfg, &requested_model) {
        state.trigger_auto_sync("unknown-native-model");
    }
    let route_model = slot_model.as_deref().unwrap_or(&requested_model);
    let decision = resolve_route(&cfg, route_model, is_web_search);

    match decision {
        RouteDecision::Account { matched_rule } => {
            debug!(model = %requested_model, rule = ?matched_rule, "routing to native Google account");
            let upstreams = state.cloud_code_upstreams();
            stream_account_passthrough(
                state,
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
            let session = extract_session_meta(&parsed, headers);
            let gemini_payload = unwrap_cloud_code_request(&parsed);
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
    if slot_model.is_none() {
        state
            .traffic
            .record_native_hit(model_name, is_background_model(model_name));
    }
    let cfg = state.config_snapshot();
    if slot_model.is_none() && cfg.auto_map_native && !has_synced_model_for_native(&cfg, model_name) {
        state.trigger_auto_sync("unknown-native-model");
    }
    let route_model = slot_model.as_deref().unwrap_or(model_name);

    match resolve_route(&cfg, route_model, is_web_search) {
        RouteDecision::Account { matched_rule } => {
            stream_account_passthrough(
                state,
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
            let session = extract_session_meta(&parsed, headers);
            let payload = sanitize_gemini_body(&parsed);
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
    let route_model = slot_model.as_deref().unwrap_or(&requested_model);
    let decision = resolve_route(&cfg, route_model, detect_web_search(&parsed));

    let chain = match decision {
        RouteDecision::Account { .. } if slot_model.is_none() => {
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

    let session = extract_session_meta(&parsed, headers);
    let gemini_payload = if wrap_cloud_code {
        unwrap_cloud_code_request(&parsed)
    } else {
        sanitize_gemini_body(&parsed)
    };
    if let Ok(payload_bytes) = serde_json::to_vec(&gemini_payload) {
        for candidate in &chain {
            let target_url = build_gemini_action_url(
                &candidate.remote,
                &candidate.model.upstream_model,
                "countTokens",
                None,
            );
            let req = state
                .http
                .post(&target_url)
                .timeout(Duration::from_secs(5))
                .header("content-type", "application/json")
                .body(payload_bytes.clone());
            let req = apply_remote_headers(req, &candidate.remote, Some(&session));
            if let Ok(resp) = req.send().await
                && resp.status().is_success()
                && let Ok(raw) = resp.bytes().await
                && let Ok(val) = serde_json::from_slice::<Value>(&raw)
                && (val.get("totalTokens").is_some() || val.get("totalBillableCharacters").is_some())
            {
                return json_ok(&val);
            }
        }
    }

    let estimated = estimate_tokens_from_gemini_body(&gemini_payload);
    json_ok(&json!({ "totalTokens": estimated }))
}

#[allow(clippy::too_many_arguments)]
async fn dispatch_remote_chain(
    state: Arc<AppState>,
    cfg: &BridgeConfig,
    chain: &[RemoteCandidate],
    requested_model: &str,
    path_and_query: &str,
    gemini_payload: Value,
    session: SessionMeta,
    is_stream: bool,
    wrap_cloud_code: bool,
    is_web_search: bool,
    matched_rule: Option<String>,
    started: Instant,
) -> Response<Body> {
    let payload_bytes = match serde_json::to_vec(&gemini_payload) {
        Ok(b) => b,
        Err(err) => return json_error(StatusCode::INTERNAL_SERVER_ERROR, &format!("serialize failed: {err}")),
    };
    let timeout = Duration::from_secs(cfg.server.upstream_timeout_sec.max(15));
    let mut last_status = StatusCode::BAD_GATEWAY;
    let mut last_error = String::from("no remote candidates available");

    for (idx, candidate) in chain.iter().enumerate() {
        let target_url = build_gemini_url(&candidate.remote, &candidate.model.upstream_model, is_stream);
        let max_attempts = if chain.len() == 1 { 2 } else { 1 };

        for attempt in 0..max_attempts {
            let req_builder = state
                .http
                .post(&target_url)
                .timeout(timeout)
                .header("content-type", "application/json")
                .body(payload_bytes.clone());
            let req_builder = apply_remote_headers(req_builder, &candidate.remote, Some(&session));

            let resp = match req_builder.send().await {
                Ok(r) => r,
                Err(err) => {
                    last_error = err.to_string();
                    warn!(
                        remote = %candidate.remote.id,
                        model = %candidate.model.upstream_model,
                        attempt = attempt + 1,
                        error = %err,
                        "remote request failed"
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
                let err_bytes = resp.bytes().await.unwrap_or_default();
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
                let raw = resp.bytes().await.unwrap_or_default();
                let out = if wrap_cloud_code {
                    wrap_non_stream_cloud_code(&raw)
                } else {
                    raw.to_vec()
                };
                return Response::builder()
                    .status(status)
                    .header("content-type", "application/json")
                    .body(Body::from(out))
                    .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "response build failed"));
            }

            return stream_gemini_sse(resp, wrap_cloud_code);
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

fn stream_gemini_sse(resp: reqwest::Response, wrap_cloud_code: bool) -> Response<Body> {
    let (tx, rx) = mpsc::channel::<std::result::Result<Bytes, Infallible>>(32);
    let mut byte_stream = resp.bytes_stream();

    tokio::spawn(async move {
        if !wrap_cloud_code {
            while let Some(chunk) = byte_stream.next().await {
                match chunk {
                    Ok(bytes) => {
                        if tx.send(Ok(bytes)).await.is_err() {
                            break;
                        }
                    }
                    Err(err) => {
                        warn!(error = %err, "SSE passthrough stream error");
                        break;
                    }
                }
            }
            return;
        }

        let mut byte_buf: Vec<u8> = Vec::new();
        while let Some(chunk) = byte_stream.next().await {
            match chunk {
                Ok(bytes) => {
                    byte_buf.extend_from_slice(&bytes);
                    for raw_line in drain_sse_lines(&mut byte_buf) {
                        let out = transform_sse_line(&raw_line);
                        if tx.send(Ok(Bytes::from(out))).await.is_err() {
                            return;
                        }
                    }
                }
                Err(err) => {
                    warn!(error = %err, "SSE upstream stream terminated with error");
                    break;
                }
            }
        }
        if !byte_buf.is_empty() {
            let decoded = String::from_utf8_lossy(&byte_buf);
            let line = decoded.trim_end_matches('\r');
            if !line.trim().is_empty() {
                let out = transform_sse_line(line);
                let _ = tx.send(Ok(Bytes::from(out))).await;
            }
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

fn transform_sse_line(line: &str) -> String {
    let Some(data) = line.strip_prefix("data:") else {
        return format!("{line}\n");
    };
    let trimmed = data.trim();
    if trimmed.is_empty() || trimmed == "[DONE]" {
        return format!("{line}\n");
    }
    let Ok(val) = serde_json::from_str::<Value>(trimmed) else {
        return format!("{line}\n");
    };
    if val.get("response").is_some() {
        return format!("data: {trimmed}\n");
    }
    let wrapped = json!({ "response": val });
    match serde_json::to_string(&wrapped) {
        Ok(s) => format!("data: {s}\n"),
        Err(_) => format!("{line}\n"),
    }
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
    let (resp, origin) = match send_upstream(&state.http, upstreams, method, path_and_query, headers, &body, true, None).await {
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

    let stream = resp.bytes_stream();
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

    let (resp, origin) = match send_upstream(&state.http, &upstreams, method, path_and_query, headers, &body, true, None).await {
        Ok(pair) => pair,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("{label} upstream error: {err}")),
    };
    if origins.len() > 1 && resp.status().is_success() {
        state.set_preferred_cloud_code(origin);
    }

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let _ = started.elapsed();
    let stream = resp.bytes_stream();
    let mut builder = Response::builder().status(status);
    copy_response_headers(builder.headers_mut(), &resp_headers, false);
    builder
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| json_error(StatusCode::INTERNAL_SERVER_ERROR, "passthrough build failed"))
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
    timeout: Option<Duration>,
) -> std::result::Result<(reqwest::Response, String), String> {
    let mut last_err = String::from("no upstream configured");
    let mut last_resp: Option<(reqwest::Response, String)> = None;

    for (idx, origin) in upstreams.iter().enumerate() {
        let target = format!("{}{}", origin.trim_end_matches('/'), path_and_query);
        let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes())
            .map_err(|e| format!("invalid method: {e}"))?;
        let mut req_builder = client.request(req_method, &target);
        if let Some(t) = timeout {
            req_builder = req_builder.timeout(t);
        }

        for (name, value) in headers {
            let lower = name.as_str().to_ascii_lowercase();
            if matches!(
                lower.as_str(),
                "host" | "connection" | "content-length" | "transfer-encoding"
            ) {
                continue;
            }
            if !preserve_encoding && lower == "accept-encoding" {
                continue;
            }
            req_builder = req_builder.header(name.as_str(), value.as_bytes());
        }
        if !body.is_empty() {
            req_builder = req_builder.body(body.clone());
        }

        match req_builder.send().await {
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
                last_err = err.to_string();
            }
        }
    }

    if let Some(pair) = last_resp {
        return Ok(pair);
    }
    Err(last_err)
}

async fn read_decompressed(resp: reqwest::Response) -> std::result::Result<Vec<u8>, String> {
    let is_gzip = resp
        .headers()
        .get("content-encoding")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("gzip"));
    let bytes = resp.bytes().await.map_err(|e| e.to_string())?;
    if !is_gzip {
        return Ok(bytes.to_vec());
    }
    let mut decoder = GzDecoder::new(bytes.as_ref());
    let mut out = Vec::new();
    decoder.read_to_end(&mut out).map_err(|e| e.to_string())?;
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

fn apply_remote_headers(
    mut req_builder: reqwest::RequestBuilder,
    remote: &RemoteConfig,
    session: Option<&SessionMeta>,
) -> reqwest::RequestBuilder {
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
    if !has_bridge_client_hdr {
        req_builder = req_builder.header("x-agy-bridge-client", BRIDGE_CLIENT_HEADER);
    }
    if let Some(meta) = session {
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

fn is_retryable_remote_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN | StatusCode::TOO_MANY_REQUESTS
    ) || status.is_server_error()
}

fn drain_sse_lines(buf: &mut Vec<u8>) -> Vec<String> {
    let mut lines = Vec::new();
    while let Some(pos) = buf.iter().position(|&b| b == b'\n') {
        let slice = if pos > 0 && buf[pos - 1] == b'\r' {
            &buf[..pos - 1]
        } else {
            &buf[..pos]
        };
        lines.push(String::from_utf8_lossy(slice).into_owned());
        buf.drain(..=pos);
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
        m.upstream_model
            .trim()
            .trim_start_matches("models/")
            .eq_ignore_ascii_case(clean)
    })
}

fn unwrap_cloud_code_request(parsed: &Value) -> Value {
    let inner = parsed.get("request").unwrap_or(parsed);
    sanitize_gemini_body(inner)
}

fn sanitize_gemini_body(val: &Value) -> Value {
    let mut out = val.clone();
    if let Some(obj) = out.as_object_mut() {
        for key in [
            "model",
            "modelId",
            "model_id",
            "stream",
            "sessionId",
            "conversationId",
            "parentSessionId",
            "parent_session_id",
        ] {
            obj.remove(key);
        }
    }
    out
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

/// Reject requests with non-loopback `Host` headers to prevent DNS rebinding.
#[must_use]
pub fn is_loopback_host(headers: &HeaderMap) -> bool {
    let Some(raw) = headers.get("host").and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let host = if let Some(stripped) = raw.strip_prefix('[') {
        stripped.split(']').next().unwrap_or("")
    } else {
        raw.split(':').next().unwrap_or("")
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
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
}
