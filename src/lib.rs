//! `agy-bridge` — local Gemini-wire proxy bridge and embedded web control plane for Antigravity Desktop.

pub mod antigravity;
pub mod api;
pub mod catalog;
pub mod config;
pub mod error;
pub mod logs;
pub mod proxy;
pub mod routing;
pub mod telemetry;
pub mod tray;
pub mod updater;
pub mod vault;
pub mod wallpaper;

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::routing::{get, post};
use rand::RngCore;
use tokio::net::TcpListener;
use tokio::sync::Notify;

use crate::config::{BridgeConfig, ChatParticlePreset, ConfigStore};
use crate::error::Result;
use crate::logs::RuntimeLog;
use crate::telemetry::TrafficLog;
use crate::updater::Updater;

const CLOUD_CODE_DAILY: &str = "https://daily-cloudcode-pa.googleapis.com";
const CLOUD_CODE_PROD: &str = "https://cloudcode-pa.googleapis.com";
const AUTO_SYNC_COOLDOWN: Duration = Duration::from_secs(300);
pub const CATALOG_SYNC_COOLDOWN: Duration = Duration::from_secs(30);

struct InFlightGuard<'a>(&'a AtomicBool);

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Shared application state accessed by proxy handlers, control-plane API, and tray menu.
pub struct AppState {
    store: ConfigStore,
    config: RwLock<BridgeConfig>,
    preferred_cloud_code: RwLock<String>,
    catalog_slots: RwLock<HashMap<String, String>>,
    auto_sync_last: RwLock<Option<Instant>>,
    auto_sync_in_flight: AtomicBool,
    login_codes: RwLock<HashMap<String, Instant>>,
    sessions: RwLock<HashMap<String, Instant>>,
    bound_port: AtomicU16,
    cdp_port: AtomicU16,
    cdp_generation: AtomicU64,
    wallpaper_rev: AtomicU64,
    wallpaper_file_rev: AtomicU64,
    mascot_file_rev: AtomicU64,
    wallpaper_media_token: String,
    wallpaper_notify: Arc<Notify>,
    require_auth: bool,
    shutdown: Arc<Notify>,
    pub http: reqwest::Client,
    pub traffic: TrafficLog,
    pub logs: Arc<RuntimeLog>,
    pub updater: Arc<Updater>,
}

impl AppState {
    /// Initialize shared state from a [`ConfigStore`].
    ///
    /// # Errors
    /// Returns [`error::BridgeError`] if configuration loading or HTTP client init fails.
    pub fn new(store: ConfigStore, require_auth: bool) -> Result<Self> {
        Self::with_runtime(
            store,
            require_auth,
            Arc::new(RuntimeLog::new()),
            Arc::new(Notify::new()),
        )
    }

    /// Initialize shared state with an externally shared [`RuntimeLog`] and shutdown notifier.
    ///
    /// # Errors
    /// Returns [`error::BridgeError`] if configuration loading or HTTP client init fails.
    pub fn with_runtime(
        store: ConfigStore,
        require_auth: bool,
        logs: Arc<RuntimeLog>,
        shutdown: Arc<Notify>,
    ) -> Result<Self> {
        let cfg = store.load()?;
        let port = cfg.server.port;
        let http = reqwest::Client::builder()
            .pool_idle_timeout(Duration::from_secs(30))
            .build()
            .map_err(|e| error::BridgeError::Upstream(format!("http client init failed: {e}")))?;

        let native_cache = store.data_dir().join("native_models.json");
        Ok(Self {
            store,
            config: RwLock::new(cfg),
            preferred_cloud_code: RwLock::new(CLOUD_CODE_DAILY.to_owned()),
            catalog_slots: RwLock::new(HashMap::new()),
            auto_sync_last: RwLock::new(None),
            auto_sync_in_flight: AtomicBool::new(false),
            login_codes: RwLock::new(HashMap::new()),
            sessions: RwLock::new(HashMap::new()),
            bound_port: AtomicU16::new(port),
            cdp_port: AtomicU16::new(0),
            cdp_generation: AtomicU64::new(0),
            wallpaper_rev: AtomicU64::new(1),
            wallpaper_file_rev: AtomicU64::new(1),
            mascot_file_rev: AtomicU64::new(1),
            wallpaper_media_token: random_hex(16),
            wallpaper_notify: Arc::new(Notify::new()),
            require_auth,
            shutdown,
            http,
            traffic: TrafficLog::with_native_cache(native_cache),
            logs,
            updater: Arc::new(Updater::new()),
        })
    }

    /// Shared shutdown notifier used by tray Quit and silent auto-updates.
    #[must_use]
    pub fn shutdown_handle(&self) -> Arc<Notify> {
        Arc::clone(&self.shutdown)
    }

    /// Snapshot current in-memory configuration without holding a lock across `.await`.
    #[must_use]
    pub fn config_snapshot(&self) -> BridgeConfig {
        self.config
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Persist and hot-reload a validated configuration.
    ///
    /// # Errors
    /// Returns [`error::BridgeError`] if validation or atomic disk save fails.
    pub fn update_config(&self, cfg: BridgeConfig) -> Result<()> {
        self.store.save(&cfg)?;
        if let Ok(mut guard) = self.config.write() {
            *guard = cfg;
        }
        Ok(())
    }

    /// Record the actual TCP port the HTTP server bound to.
    pub fn set_bound_port(&self, port: u16) {
        self.bound_port.store(port, Ordering::Relaxed);
    }

    /// Currently bound local HTTP port.
    #[must_use]
    pub fn bound_port(&self) -> u16 {
        self.bound_port.load(Ordering::Relaxed)
    }

    /// Local proxy base URL (`http://127.0.0.1:<port>`).
    #[must_use]
    pub fn proxy_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.bound_port())
    }

    /// Directory where `config.json` and local assets (like uploaded wallpaper) live.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        self.store.data_dir()
    }

    /// Active loopback CDP port if Antigravity was launched with background injection enabled.
    #[must_use]
    pub fn cdp_port(&self) -> u16 {
        self.cdp_port.load(Ordering::Acquire)
    }

    /// Shared-secret query token authorizing loopback `/wallpaper-media` reads.
    #[must_use]
    pub fn wallpaper_media_token(&self) -> &str {
        &self.wallpaper_media_token
    }

    /// Versioned loopback URL for serving large/video wallpapers into Antigravity.
    #[must_use]
    pub fn wallpaper_media_url(&self) -> String {
        format!(
            "{}/wallpaper-media?k={}&v={}",
            self.proxy_url(),
            self.wallpaper_media_token,
            self.wallpaper_file_rev.load(Ordering::Acquire)
        )
    }

    /// Notify the running CDP background watcher to re-evaluate wallpaper CSS immediately.
    pub fn bump_wallpaper_rev(&self) {
        self.wallpaper_rev.fetch_add(1, Ordering::AcqRel);
        self.wallpaper_notify.notify_waiters();
    }

    /// Increment both file version (forcing `<video>` source reload) and CSS revision.
    pub fn bump_wallpaper_file_rev(&self) {
        self.wallpaper_file_rev.fetch_add(1, Ordering::AcqRel);
        self.bump_wallpaper_rev();
    }

    /// Versioned loopback URL for serving uploaded chat mascot media into Antigravity.
    #[must_use]
    pub fn mascot_media_url(&self) -> String {
        format!(
            "{}/wallpaper-media?k={}&kind=mascot&v={}",
            self.proxy_url(),
            self.wallpaper_media_token,
            self.mascot_file_rev.load(Ordering::Acquire)
        )
    }

    /// Increment both mascot file version (forcing reload) and CSS revision.
    pub fn bump_mascot_file_rev(&self) {
        self.mascot_file_rev.fetch_add(1, Ordering::AcqRel);
        self.bump_wallpaper_rev();
    }

    /// Launch Antigravity connected to the local proxy, optionally enabling loopback CDP
    /// injection when custom background, chat mascot, or custom chat particle effects are active.
    ///
    /// # Errors
    /// Returns [`error::BridgeError::Antigravity`] if launching Antigravity fails.
    pub fn launch_antigravity_app(self: &Arc<Self>) -> Result<String> {
        let cfg = self.config_snapshot();
        let has_wallpaper = cfg.wallpaper.enabled
            && cfg
                .wallpaper
                .filename
                .as_deref()
                .and_then(|name| wallpaper::wallpaper_path(self.data_dir(), name))
                .is_some_and(|p| p.is_file());
        let has_mascot = cfg.chat_effects.mascot_enabled
            && cfg
                .chat_effects
                .mascot_filename
                .as_deref()
                .and_then(|name| wallpaper::wallpaper_path(self.data_dir(), name))
                .is_some_and(|p| p.is_file());
        let wants_cdp = has_wallpaper
            || has_mascot
            || cfg.chat_effects.particle_preset != ChatParticlePreset::Native;
        let chosen_cdp = if wants_cdp {
            antigravity::reserve_loopback_port()
        } else {
            None
        };

        let exe = antigravity::launch_with_proxy_options(
            cfg.antigravity_resources.as_deref(),
            &self.proxy_url(),
            Some(Arc::clone(&self.logs)),
            chosen_cdp,
        )?;

        self.reset_auto_sync_cooldown();
        let cdp_gen = self.cdp_generation.fetch_add(1, Ordering::AcqRel) + 1;
        if let Some(port) = chosen_cdp {
            self.cdp_port.store(port, Ordering::Release);
            let state = Arc::clone(self);
            tokio::spawn(async move {
                let mut applied: HashMap<String, (String, u64)> = HashMap::new();
                let mut cached_rev = 0_u64;
                let mut cached_js = String::new();
                let started = Instant::now();
                let mut consecutive_failures = 0_u8;

                loop {
                    if state.cdp_generation.load(Ordering::Acquire) != cdp_gen {
                        break;
                    }
                    let rev = state.wallpaper_rev.load(Ordering::Acquire);
                    if rev != cached_rev {
                        let snap = state.config_snapshot();
                        let media_url = state.wallpaper_media_url();
                        let mascot_url = state.mascot_media_url();
                        cached_js = wallpaper::build_injection_js(
                            &snap.wallpaper,
                            &snap.chat_effects,
                            state.data_dir(),
                            Some(&media_url),
                            Some(&mascot_url),
                        );
                        cached_rev = rev;
                    }
                    match wallpaper::sync_cdp_targets(
                        &state.http,
                        port,
                        &cached_js,
                        cached_rev,
                        &mut applied,
                    )
                    .await
                    {
                        Ok(_) => consecutive_failures = 0,
                        Err(_) => {
                            if started.elapsed() >= Duration::from_secs(45) {
                                consecutive_failures = consecutive_failures.saturating_add(1);
                                if consecutive_failures >= 6 {
                                    break;
                                }
                            }
                        }
                    }
                    let poll_interval = if started.elapsed() < Duration::from_secs(30) {
                        Duration::from_secs(2)
                    } else {
                        Duration::from_secs(15)
                    };
                    tokio::select! {
                        _ = state.wallpaper_notify.notified() => {}
                        _ = tokio::time::sleep(poll_interval) => {}
                    }
                }
                if state.cdp_generation.load(Ordering::Acquire) == cdp_gen {
                    state.cdp_port.store(0, Ordering::Release);
                }
            });
        } else {
            self.cdp_port.store(0, Ordering::Release);
        }

        Ok(exe)
    }

    /// Whether `/api/*` enforces the local session cookie.
    #[must_use]
    pub fn require_auth(&self) -> bool {
        self.require_auth
    }

    /// Ordered Cloud Code upstream origins, preferring the last successful tier.
    #[must_use]
    pub fn cloud_code_upstreams(&self) -> Vec<String> {
        let pref = self
            .preferred_cloud_code
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| CLOUD_CODE_DAILY.to_owned());
        if pref == CLOUD_CODE_PROD {
            vec![CLOUD_CODE_PROD.to_owned(), CLOUD_CODE_DAILY.to_owned()]
        } else {
            vec![CLOUD_CODE_DAILY.to_owned(), CLOUD_CODE_PROD.to_owned()]
        }
    }

    /// Remember which Cloud Code origin succeeded for this account.
    pub fn set_preferred_cloud_code(&self, origin: String) {
        if let Ok(mut guard) = self.preferred_cloud_code.write() {
            *guard = origin;
        }
    }

    /// Cache the latest `placeholder_slot -> custom_model.id` map produced by catalog merge.
    pub fn set_catalog_slots(&self, slots: HashMap<String, String>) {
        if let Ok(mut guard) = self.catalog_slots.write() {
            *guard = slots;
        }
    }

    /// Resolve a placeholder slot (e.g. `MODEL_PLACEHOLDER_M334`) back to its `CustomModelConfig::id`.
    #[must_use]
    pub fn resolve_catalog_slot(&self, requested: &str) -> Option<String> {
        let key = requested
            .trim()
            .trim_start_matches("models/")
            .to_ascii_lowercase();
        self.catalog_slots.read().ok()?.get(&key).cloned()
    }

    /// Clear the auto-sync cooldown so the next catalog request refreshes remote models immediately.
    pub fn reset_auto_sync_cooldown(&self) {
        if let Ok(mut guard) = self.auto_sync_last.write() {
            *guard = None;
        }
    }

    fn has_enabled_remote(&self) -> bool {
        self.config_snapshot()
            .remotes
            .iter()
            .any(|r| r.enabled && !r.base_url.trim().is_empty())
    }

    /// Synchronously refresh enabled remotes once when stale beyond `cooldown` using a bounded `timeout`.
    pub async fn sync_remotes_if_stale(
        &self,
        reason: &'static str,
        cooldown: Duration,
        timeout: Duration,
    ) -> bool {
        if !self.has_enabled_remote() {
            return false;
        }
        if let Ok(guard) = self.auto_sync_last.read()
            && guard.is_some_and(|t| t.elapsed() < cooldown)
        {
            return false;
        }
        if self
            .auto_sync_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        let _guard = InFlightGuard(&self.auto_sync_in_flight);
        if let Ok(mut guard) = self.auto_sync_last.write() {
            *guard = Some(Instant::now());
        }
        let _ = crate::api::sync_all_enabled_remotes_with_timeout(self, reason, timeout).await;
        true
    }

    /// Spawn a background sync of enabled remotes, debounced by cooldown and an in-flight guard.
    pub fn trigger_auto_sync(self: &Arc<Self>, reason: &'static str) {
        if !self.has_enabled_remote() {
            return;
        }
        if let Ok(guard) = self.auto_sync_last.read()
            && guard.is_some_and(|t| t.elapsed() < AUTO_SYNC_COOLDOWN)
        {
            return;
        }
        if self
            .auto_sync_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        if let Ok(mut guard) = self.auto_sync_last.write() {
            *guard = Some(Instant::now());
        }
        let state = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = InFlightGuard(&state.auto_sync_in_flight);
            let _ = crate::api::sync_all_enabled_remotes(&state, reason).await;
        });
    }

    /// Generate a short-lived one-time URL for opening the authenticated Web UI in the default browser.
    #[must_use]
    pub fn issue_auth_url(&self) -> String {
        let code = random_hex(24);
        if let Ok(mut guard) = self.login_codes.write() {
            let now = Instant::now();
            guard.retain(|_, exp| *exp > now);
            guard.insert(code.clone(), now + Duration::from_secs(120));
        }
        format!("{}/auth?code={code}", self.proxy_url())
    }

    /// Consume a one-time login code and return a new session token.
    pub fn exchange_login_code(&self, code: &str) -> Option<String> {
        let valid = {
            let mut guard = self.login_codes.write().ok()?;
            let now = Instant::now();
            guard.retain(|_, exp| *exp > now);
            guard.remove(code).is_some()
        };
        if !valid {
            return None;
        }
        let session = random_hex(32);
        if let Ok(mut guard) = self.sessions.write() {
            guard.insert(session.clone(), Instant::now() + Duration::from_secs(60 * 60 * 24));
        }
        Some(session)
    }

    /// Check whether a cookie session token is currently active.
    #[must_use]
    pub fn verify_session(&self, token: &str) -> bool {
        let Ok(guard) = self.sessions.read() else {
            return false;
        };
        guard
            .get(token)
            .is_some_and(|exp| *exp > Instant::now())
    }
}

/// Construct the Axum router combining control-plane `/api/*`, embedded `/ui/*`, and Gemini proxy fallback.
pub fn build_router(state: Arc<AppState>) -> Router {
    Router::new()
        .route("/", get(api::root_redirect))
        .route("/favicon.ico", get(api::serve_favicon))
        .route("/healthz", get(api::healthz))
        .route("/auth", get(api::auth_exchange))
        .route("/ui", get(api::serve_ui))
        .route("/ui/", get(api::serve_ui))
        .route("/ui/{*path}", get(api::serve_ui))
        .route("/api/config", get(api::get_config).put(api::put_config))
        .route("/api/mode", post(api::set_mode))
        .route("/api/rules/{id}/target", post(api::set_rule_target))
        .route("/api/remotes/{id}/fetch", post(api::fetch_remote_models))
        .route("/api/remotes/{id}/sync", post(api::sync_remote_models))
        .route("/api/remotes/{id}/test", post(api::test_remote))
        .route("/api/native-models", get(api::get_native_models))
        .route("/api/traffic", get(api::get_traffic).delete(api::clear_traffic))
        .route("/api/logs", get(api::get_logs).delete(api::clear_logs))
        .route("/api/update", get(api::get_update_status))
        .route("/api/update/check", post(api::check_update))
        .route("/api/update/install", post(api::install_update))
        .route("/api/antigravity", get(api::get_antigravity))
        .route("/api/antigravity/launch", post(api::launch_antigravity))
        .route(
            "/api/wallpaper",
            post(api::upload_wallpaper)
                .delete(api::delete_wallpaper)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_WALLPAPER_BYTES)),
        )
        .route(
            "/api/wallpaper/blur",
            post(api::upload_blurred_wallpaper)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_BLURRED_WALLPAPER_BYTES)),
        )
        .route("/api/wallpaper/image", get(api::get_wallpaper_image))
        .route(
            "/api/mascot",
            post(api::upload_mascot)
                .delete(api::delete_mascot)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_WALLPAPER_BYTES)),
        )
        .route("/api/mascot/image", get(api::get_mascot_image))
        .route("/wallpaper-media", get(api::serve_wallpaper_media))
        .route("/api/export", get(api::export_config))
        .fallback(proxy::handle_proxy)
        .with_state(state)
}

/// Bind and serve `agy-bridge` until `shutdown` or Ctrl+C fires.
///
/// # Errors
/// Returns an error if binding the TCP socket or serving HTTP fails.
pub async fn serve(state: Arc<AppState>, shutdown: Arc<Notify>) -> anyhow::Result<()> {
    let cfg = state.config_snapshot();
    let addr: SocketAddr = format!("{}:{}", cfg.server.host, cfg.server.port).parse()?;
    let listener = TcpListener::bind(addr).await?;
    let actual_port = listener.local_addr()?.port();
    state.set_bound_port(actual_port);
    state.trigger_auto_sync("startup");

    tracing::info!(
        url = %state.proxy_url(),
        config = %state.store.config_path().display(),
        "agy-bridge listening"
    );

    let router = build_router(state);
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                _ = shutdown.notified() => {}
                _ = tokio::signal::ctrl_c() => {}
            }
        })
        .await?;
    Ok(())
}

fn random_hex(num_bytes: usize) -> String {
    let mut buf = vec![0u8; num_bytes];
    rand::thread_rng().fill_bytes(&mut buf);
    hex::encode(buf)
}

#[cfg(test)]
mod integration_tests {
    use super::*;
    use crate::config::{AuthStyle, CustomModelConfig, InterceptRule, RemoteConfig, RouteTarget, RuleKind};
    use serde_json::{Value, json};
    use std::collections::BTreeMap;

    #[tokio::test]
    async fn end_to_end_intercepts_flash_and_toggles_to_account_live() {
        // Spin up a mock CPA Gemini endpoint
        let cpa_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind cpa");
        let cpa_port = cpa_listener.local_addr().expect("addr").port();
        let cpa_app = Router::new().route(
            "/v1beta/models/{action}",
            post(|axum::extract::Path(action): axum::extract::Path<String>| async move {
                axum::Json(json!({
                    "candidates": [{
                        "content": { "role": "model", "parts": [{ "text": format!("from-cpa:{action}") }] },
                        "finishReason": "STOP"
                    }],
                    "usageMetadata": { "totalTokenCount": 42 }
                }))
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(cpa_listener, cpa_app).await;
        });

        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let cfg = BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: format!("http://127.0.0.1:{cpa_port}/v1beta"),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-local".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![CustomModelConfig {
                id: "cpa/hydrogen-low".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-hydrogen-low".to_owned(),
                display_name: "Gemini 4 Hydrogen (Low)".to_owned(),
                enabled: true,
                show_in_picker: true,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                supports_images: true,
                supports_thinking: true,
            }],
            rules: vec![InterceptRule {
                id: "flash".to_owned(),
                label: "Background Flash".to_owned(),
                enabled: true,
                kind: RuleKind::ModelPattern,
                pattern: "*flash*".to_owned(),
                target: RouteTarget::Remote,
                target_model_id: Some("cpa/hydrogen-low".to_owned()),
            }],
            ..BridgeConfig::default()
        };
        store.save(&cfg).expect("save");

        let state = Arc::new(AppState::new(store, false).expect("state"));
        let bridge_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind bridge");
        let bridge_port = bridge_listener.local_addr().expect("addr").port();
        state.set_bound_port(bridge_port);
        let router = build_router(state.clone());
        tokio::spawn(async move {
            let _ = axum::serve(bridge_listener, router).await;
        });

        let client = reqwest::Client::new();
        let resp: Value = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:generateContent"))
            .json(&json!({
                "model": "gemini-3.5-flash-lite",
                "request": { "contents": [{ "role": "user", "parts": [{ "text": "hello" }] }] }
            }))
            .send()
            .await
            .expect("send")
            .json()
            .await
            .expect("json");

        assert_eq!(
            resp["response"]["candidates"][0]["content"]["parts"][0]["text"],
            "from-cpa:gemini-4-hydrogen-low:generateContent"
        );
        assert_eq!(resp["response"]["usageMetadata"]["totalTokenCount"], 42);

        let (stats, events) = state.traffic.snapshot();
        assert_eq!(stats.remote_requests, 1);
        assert_eq!(events[0].matched_rule.as_deref(), Some("Background Flash"));
    }

    #[tokio::test]
    async fn end_to_end_orchestrator_and_worker_catalog_experiments_and_routing() {
        use crate::catalog::{merge_catalog, merge_orchestrator_roles};
        use crate::config::NativeRole;

        let cpa_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind cpa");
        let cpa_port = cpa_listener.local_addr().expect("addr").port();
        let cpa_app = Router::new().route(
            "/v1beta/models/{action}",
            post(|axum::extract::Path(action): axum::extract::Path<String>| async move {
                if action.contains("streamGenerateContent") {
                    let body = format!(
                        "data: {}\n\n",
                        json!({
                            "candidates": [{ "content": { "role": "model", "parts": [{ "text": format!("sse:{action}") }] }, "finishReason": "STOP" }]
                        })
                    );
                    (StatusCode::OK, [("content-type", "text/event-stream")], body).into_response()
                } else {
                    axum::Json(json!({
                        "candidates": [{ "content": { "role": "model", "parts": [{ "text": format!("json:{action}") }] }, "finishReason": "STOP" }]
                    }))
                    .into_response()
                }
            }),
        );
        use axum::http::StatusCode;
        use axum::response::IntoResponse;
        tokio::spawn(async move {
            let _ = axum::serve(cpa_listener, cpa_app).await;
        });

        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let cfg = BridgeConfig {
            auto_map_native: true,
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: format!("http://127.0.0.1:{cpa_port}/v1beta"),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-local".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![
                CustomModelConfig {
                    id: "cpa/gemini-4-neon".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-neon".to_owned(),
                    display_name: "Gemini 4 Neon".to_owned(),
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
                    id: "cpa/gemini-4-hydrogen-xhigh".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-hydrogen-xhigh".to_owned(),
                    display_name: "Gemini 4 Hydrogen".to_owned(),
                    enabled: true,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![NativeRole::Executor, NativeRole::Orchestrator],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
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
                },
            ],
            rules: vec![
                InterceptRule {
                    id: "orch".to_owned(),
                    label: "Native: gemini-pro-orchestrator".to_owned(),
                    enabled: true,
                    kind: RuleKind::ModelPattern,
                    pattern: "gemini-pro-orchestrator".to_owned(),
                    target: RouteTarget::Remote,
                    target_model_id: Some("cpa/gemini-4-neon".to_owned()),
                },
                InterceptRule {
                    id: "worker".to_owned(),
                    label: "Native: gemini-flash-worker-agy".to_owned(),
                    enabled: true,
                    kind: RuleKind::ModelPattern,
                    pattern: "gemini-flash-worker-agy".to_owned(),
                    target: RouteTarget::Remote,
                    target_model_id: Some("cpa/gemini-4-hydrogen-xhigh".to_owned()),
                },
            ],
            ..BridgeConfig::default()
        };
        store.save(&cfg).expect("save");

        let mut upstream_catalog = json!({
            "models": {
                "gemini-4-neon-disabled": { "model": "MODEL_PLACEHOLDER_M501", "displayName": "Gemini 4 Neon", "disabled": true },
                "gemini-4-hydrogen-xhigh": { "model": "MODEL_PLACEHOLDER_M531", "displayName": "Gemini 4 Hydrogen (XHigh)" }
            },
            "agentModelSorts": [{ "displayName": "Recommended", "groups": [{ "modelIds": ["gemini-4-neon-disabled", "gemini-4-hydrogen-xhigh"] }] }]
        });
        merge_catalog(&mut upstream_catalog, &cfg);
        assert!(upstream_catalog["models"].get("gemini-4-neon-disabled").is_none());
        assert!(!upstream_catalog["agentModelSorts"][0]["groups"][0]["modelIds"]
            .as_array()
            .expect("modelIds")
            .contains(&json!("gemini-4-neon-disabled")));
        assert_eq!(upstream_catalog["models"]["gemini-pro-orchestrator"]["model"], "MODEL_PLACEHOLDER_M667");
        assert_eq!(upstream_catalog["models"]["gemini-pro-orchestrator-neon"]["model"], "MODEL_PLACEHOLDER_M681");
        assert_eq!(upstream_catalog["models"]["gemini-flash-worker-agy"]["model"], "MODEL_PLACEHOLDER_M669");

        let mut cc_experiments = json!({ "flags": [] });
        assert!(merge_orchestrator_roles(&mut cc_experiments, &cfg));
        assert_eq!(
            cc_experiments["flags"]
                .as_array()
                .expect("arr")
                .iter()
                .find(|f| f["name"] == "enable-orchestrator-model-selection")
                .and_then(|f| f["boolValue"].as_bool()),
            Some(true)
        );

        let state = Arc::new(AppState::new(store, false).expect("state"));
        let bridge_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind bridge");
        let bridge_port = bridge_listener.local_addr().expect("addr").port();
        state.set_bound_port(bridge_port);
        let router = build_router(state.clone());
        tokio::spawn(async move {
            let _ = axum::serve(bridge_listener, router).await;
        });

        let client = reqwest::Client::new();
        let orch_sse = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:streamGenerateContent?alt=sse"))
            .json(&json!({ "model": "gemini-pro-orchestrator", "request": { "contents": [] } }))
            .send()
            .await
            .expect("orch sse")
            .text()
            .await
            .expect("text");
        assert!(orch_sse.contains("sse:gemini-4-neon:streamGenerateContent"));

        let worker_json: Value = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:generateContent"))
            .json(&json!({ "model": "gemini-flash-worker-agy", "request": { "contents": [] } }))
            .send()
            .await
            .expect("worker")
            .json()
            .await
            .expect("json");
        assert_eq!(
            worker_json["response"]["candidates"][0]["content"]["parts"][0]["text"],
            "json:gemini-4-hydrogen-xhigh:generateContent"
        );

        let variant_json: Value = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:generateContent"))
            .json(&json!({ "model": "gemini-pro-orchestrator-neon", "request": { "contents": [] } }))
            .send()
            .await
            .expect("variant")
            .json()
            .await
            .expect("json");
        assert_eq!(
            variant_json["response"]["candidates"][0]["content"]["parts"][0]["text"],
            "json:gemini-pro-orchestrator-neon:generateContent"
        );
    }

    #[tokio::test]
    async fn auto_sync_merges_remote_models_without_duplicating_or_overwriting() {
        let cpa_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind cpa");
        let cpa_port = cpa_listener.local_addr().expect("addr").port();
        let cpa_app = Router::new().route(
            "/v1beta/models",
            get(|| async move {
                axum::Json(json!({
                    "models": [
                        {
                            "name": "models/gemini-4-hydrogen-low",
                            "displayName": "Overwrite Attempt",
                            "inputTokenLimit": 1_048_576,
                            "outputTokenLimit": 262_144,
                            "supportedInputModalities": ["text", "image"]
                        },
                        {
                            "name": "models/tab_flash_lite_preview",
                            "displayName": "Tab Flash Lite",
                            "inputTokenLimit": 16_384,
                            "outputTokenLimit": 4_096,
                            "supportedInputModalities": ["text"]
                        }
                    ]
                }))
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(cpa_listener, cpa_app).await;
        });

        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let cfg = BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: format!("http://127.0.0.1:{cpa_port}/v1beta"),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-local".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![CustomModelConfig {
                id: "cpa/hydrogen-low".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-4-hydrogen-low".to_owned(),
                display_name: "Custom Label".to_owned(),
                enabled: true,
                show_in_picker: false,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                supports_images: true,
                supports_thinking: true,
            }],
            ..BridgeConfig::default()
        };
        store.save(&cfg).expect("save");

        let state = Arc::new(AppState::new(store, false).expect("state"));
        let added = api::sync_all_enabled_remotes(&state, "test").await;
        assert_eq!(added, 1);

        let updated = state.config_snapshot();
        assert_eq!(updated.models.len(), 2);
        let existing = updated
            .models
            .iter()
            .find(|m| m.id == "cpa/hydrogen-low")
            .expect("existing model");
        assert!(!existing.show_in_picker);
        assert_eq!(existing.display_name, "Custom Label");
        assert_eq!(existing.context_window, 1_048_576);
        assert_eq!(existing.max_output_tokens, 262_144);
        assert!(existing.supports_images);

        let new_model = updated
            .models
            .iter()
            .find(|m| m.upstream_model == "tab_flash_lite_preview")
            .expect("new model");
        assert!(new_model.enabled);
        assert_eq!(new_model.context_window, 16_384);
        assert_eq!(new_model.max_output_tokens, 4_096);
        assert!(!new_model.supports_images);
        assert!(new_model.supports_thinking);
    }

    #[tokio::test]
    async fn records_web_search_flag_on_traffic_event() {
        let cpa_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind cpa");
        let cpa_port = cpa_listener.local_addr().expect("addr").port();
        let cpa_app = Router::new().route(
            "/v1beta/models/{action}",
            post(|| async move {
                axum::Json(json!({
                    "candidates": [{
                        "content": { "role": "model", "parts": [{ "text": "search-ok" }] },
                        "finishReason": "STOP"
                    }]
                }))
            }),
        );
        tokio::spawn(async move {
            let _ = axum::serve(cpa_listener, cpa_app).await;
        });

        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let cfg = BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "cpa".to_owned(),
                name: "CPA".to_owned(),
                enabled: true,
                base_url: format!("http://127.0.0.1:{cpa_port}/v1beta"),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-local".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![CustomModelConfig {
                id: "cpa/gemini-3.5-flash-lite".to_owned(),
                remote_id: "cpa".to_owned(),
                upstream_model: "gemini-3.5-flash-lite".to_owned(),
                display_name: "Gemini 3.5 Flash Lite".to_owned(),
                enabled: true,
                show_in_picker: false,
                effort_group: None,
                native_roles: vec![],
                fallback_models: vec![],
                context_window: 200_000,
                max_output_tokens: 65_536,
                supports_images: true,
                supports_thinking: true,
            }],
            rules: vec![InterceptRule {
                id: "rule-web-search".to_owned(),
                label: "Web Search".to_owned(),
                enabled: false,
                kind: RuleKind::WebSearch,
                pattern: String::new(),
                target: RouteTarget::Account,
                target_model_id: None,
            }],
            ..BridgeConfig::default()
        };
        store.save(&cfg).expect("save");

        let state = Arc::new(AppState::new(store, false).expect("state"));
        let bridge_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind bridge");
        let bridge_port = bridge_listener.local_addr().expect("addr").port();
        state.set_bound_port(bridge_port);
        let router = build_router(state.clone());
        tokio::spawn(async move {
            let _ = axum::serve(bridge_listener, router).await;
        });

        let client = reqwest::Client::new();
        let _ = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:generateContent"))
            .json(&json!({
                "model": "gemini-3.5-flash-lite",
                "request": {
                    "tools": [{ "googleSearch": {} }],
                    "contents": [{ "role": "user", "parts": [{ "text": "news" }] }]
                }
            }))
            .send()
            .await
            .expect("send");

        let (_, events) = state.traffic.snapshot();
        assert_eq!(events.len(), 1);
        assert!(events[0].is_web_search);
        assert_eq!(events[0].matched_rule.as_deref(), Some("auto-map"));
    }
}
