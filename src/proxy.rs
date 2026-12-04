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
    extract_native_catalog_models, is_background_model, merge_catalog, merge_orchestrator_roles,
};
use crate::config::{AuthStyle, BridgeConfig, RemoteConfig};
use crate::routing::{RemoteCandidate, RouteDecision, resolve_route};

const CLOUD_CODE_DAILY: &str = "https://daily-cloudcode-pa.googleapis.com";
const CLOUD_CODE_PROD: &str = "https://cloudcode-pa.googleapis.com";
const AICODE_ORIGIN: &str = "https://aicode.googleapis.com";
const GEMINI_PUBLIC_ORIGIN: &str = "https://generativelanguage.googleapis.com";
const MAX_JSON_BODY: usize = 32 * 1024 * 1024;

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
        && (action == "streamGenerateContent" || action == "generateContent")
    {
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
        send_upstream(&state.http, &upstreams, method, path_and_query, headers, &body, false),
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
            warn!(error = %err, "cloud code catalog upstream failed, serving remote models only");
            let mut fallback = json!({ "models": {}, "agentModelSorts": [] });
            let slots = merge_catalog(&mut fallback, &cfg);
            state.set_catalog_slots(slots);
            return json_ok(&fallback);
        }
    };

    let status = resp.status();
    let resp_headers = resp.headers().clone();
    let raw = match read_decompressed(resp).await {
        Ok(b) => b,
        Err(err) => return json_error(StatusCode::BAD_GATEWAY, &format!("catalog decode failed: {err}")),
    };

    if !status.is_success() {
        return build_passthrough_response(status, &resp_headers, raw, true);
    }

    let mut doc: Value = match serde_json::from_slice(&raw) {
        Ok(v) => v,
        Err(_) => return build_passthrough_response(status, &resp_headers, raw, true),
    };
    let native_entries = extract_native_catalog_models(&doc);
    state.traffic.record_native_catalog(&native_entries);
    let slots = merge_catalog(&mut doc, &cfg);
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

    let (resp, origin) = match send_upstream(&state.http, &upstreams, method, path_and_query, headers, &body, false).await {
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
            let gemini_payload = unwrap_cloud_code_request(&parsed);
            dispatch_remote_chain(
                state,
                &cfg,
                &chain,
                route_model,
                path_and_query,
                gemini_payload,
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
            let payload = sanitize_gemini_body(&parsed);
            dispatch_remote_chain(
                state,
                &cfg,
                &chain,
                route_model,
                path_and_query,
                payload,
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

#[allow(clippy::too_many_arguments)]
async fn dispatch_remote_chain(
    state: Arc<AppState>,
    cfg: &BridgeConfig,
    chain: &[RemoteCandidate],
    requested_model: &str,
    path_and_query: &str,
    gemini_payload: Value,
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
        let mut req_builder = state
            .http
            .post(&target_url)
            .timeout(timeout)
            .header("content-type", "application/json")
            .body(payload_bytes.clone());

        if !candidate.remote.api_key.trim().is_empty() {
            match candidate.remote.auth_style {
                AuthStyle::GoogApiKey => {
                    req_builder = req_builder.header("x-goog-api-key", candidate.remote.api_key.trim());
                }
                AuthStyle::Bearer => {
                    req_builder = req_builder.header(
                        "authorization",
                        format!("Bearer {}", candidate.remote.api_key.trim()),
                    );
                }
            }
        }
        for (k, v) in &candidate.remote.custom_headers {
            if !k.trim().is_empty() {
                req_builder = req_builder.header(k.trim(), v.trim());
            }
        }

        let resp = match req_builder.send().await {
            Ok(r) => r,
            Err(err) => {
                last_error = err.to_string();
                warn!(remote = %candidate.remote.id, model = %candidate.model.upstream_model, error = %err, "remote request failed");
                continue;
            }
        };

        let status = resp.status();
        let should_fallback = idx + 1 < chain.len()
            && (status == StatusCode::TOO_MANY_REQUESTS || status.is_server_error());
        if should_fallback {
            last_status = status;
            last_error = format!("HTTP {} from {}", status.as_u16(), candidate.remote.name);
            warn!(remote = %candidate.remote.id, status = status.as_u16(), "trying fallback model");
            continue;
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
                if let Ok(bytes) = chunk
                    && tx.send(Ok(bytes)).await.is_err()
                {
                    break;
                }
            }
            return;
        }

        let mut line_buf = String::new();
        while let Some(chunk) = byte_stream.next().await {
            let Ok(bytes) = chunk else {
                break;
            };
            line_buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(pos) = line_buf.find('\n') {
                let raw_line = line_buf[..pos].trim_end_matches('\r').to_owned();
                line_buf.drain(..=pos);
                let out = transform_sse_line(&raw_line);
                if tx.send(Ok(Bytes::from(out))).await.is_err() {
                    return;
                }
            }
        }
        if !line_buf.trim().is_empty() {
            let out = transform_sse_line(line_buf.trim_end_matches('\r'));
            let _ = tx.send(Ok(Bytes::from(out))).await;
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
    let (resp, origin) = match send_upstream(&state.http, upstreams, method, path_and_query, headers, &body, true).await {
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

    let (resp, origin) = match send_upstream(&state.http, &upstreams, method, path_and_query, headers, &body, true).await {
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

async fn send_upstream(
    client: &reqwest::Client,
    upstreams: &[String],
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body: &Bytes,
    preserve_encoding: bool,
) -> std::result::Result<(reqwest::Response, String), String> {
    let mut last_err = String::from("no upstream configured");
    let mut last_resp: Option<(reqwest::Response, String)> = None;

    for (idx, origin) in upstreams.iter().enumerate() {
        let target = format!("{}{}", origin.trim_end_matches('/'), path_and_query);
        let req_method = reqwest::Method::from_bytes(method.as_str().as_bytes())
            .map_err(|e| format!("invalid method: {e}"))?;
        let mut req_builder = client.request(req_method, &target);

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

/// Build the exact Gemini `/v1beta/models/<model>:streamGenerateContent?alt=sse` URL for a remote.
#[must_use]
pub fn build_gemini_url(remote: &RemoteConfig, upstream_model: &str, is_stream: bool) -> String {
    let base = remote.base_url.trim().trim_end_matches('/');
    let prefix = if base.ends_with("/models") {
        base.trim_end_matches("/models").to_owned()
    } else if base.ends_with("/v1beta") || base.ends_with("/v1") {
        base.to_owned()
    } else {
        format!("{base}/v1beta")
    };
    let model = upstream_model.trim().trim_start_matches("models/");
    if is_stream {
        format!("{prefix}/models/{model}:streamGenerateContent?alt=sse")
    } else {
        format!("{prefix}/models/{model}:generateContent")
    }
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
        for key in ["model", "modelId", "model_id", "stream", "sessionId", "conversationId"] {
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
}
