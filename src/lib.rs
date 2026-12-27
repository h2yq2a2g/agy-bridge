//! `agy-bridge` — local Gemini-wire proxy bridge and embedded web control plane for Antigravity Desktop.

pub mod antigravity;
pub mod api;
pub mod catalog;
pub mod config;
pub mod error;
pub mod logs;
pub mod proxy;
pub mod remote_ssh;
pub mod routing;
pub mod telemetry;
pub mod tray;
pub mod updater;
pub mod vault;
pub mod wallpaper;

use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::middleware;
use axum::routing::{get, post};
use rand::RngCore;
use serde::{Serialize, de::DeserializeOwned};
use tokio::net::TcpListener;
use tokio::sync::Notify;

use crate::antigravity::{HookState, LiveMonitorSnapshot, RuntimeHookRecord};
use crate::catalog::LearnedIcons;
use crate::config::{BridgeConfig, ChatParticlePreset, ConfigStore};
use crate::error::Result;
use crate::logs::RuntimeLog;
use crate::telemetry::TrafficLog;
use crate::updater::Updater;

pub(crate) const CLOUD_CODE_DAILY: &str = "https://daily-cloudcode-pa.googleapis.com";
pub(crate) const CLOUD_CODE_PROD: &str = "https://cloudcode-pa.googleapis.com";
const AUTO_SYNC_COOLDOWN: Duration = Duration::from_secs(300);
const AUTO_SYNC_FAILURE_BACKOFF: Duration = Duration::from_secs(10);
pub const CATALOG_SYNC_COOLDOWN: Duration = Duration::from_secs(30);
const CATALOG_SLOTS_FILE: &str = "catalog_slots.json";
const CATALOG_ICONS_FILE: &str = "catalog_icons.json";
const MAX_LOGIN_CODES: usize = 64;
const MAX_SESSIONS: usize = 128;
const MAX_SESSION_ROUTE_ORIGINS: usize = 2_048;
const SESSION_ROUTE_ORIGIN_TTL: Duration = Duration::from_secs(6 * 60 * 60);
const SESSION_ROUTE_REFRESH_INTERVAL: Duration = Duration::from_secs(30 * 60);

#[derive(Default)]
struct JsonFileWriteState {
    next_gen: HashMap<(PathBuf, String), u64>,
    last_written_gen: HashMap<(PathBuf, String), u64>,
}

static JSON_FILE_WRITE_STATE: LazyLock<Mutex<JsonFileWriteState>> =
    LazyLock::new(|| Mutex::new(JsonFileWriteState::default()));
static JSON_FILE_WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Default)]
struct SlotIndex {
    catalog_slots: HashMap<String, String>,
    ever_assigned_slots: HashSet<String>,
    native_upstream_slots: HashSet<String>,
}

#[derive(Default)]
struct SyncCooldownState {
    last_ok: Option<Instant>,
    last_err: Option<Instant>,
}

struct InFlightGuard<'a>(&'a AtomicBool);

impl Drop for InFlightGuard<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// RAII guard tracking an active generation request (including SSE response stream lifetime)
/// so silent background auto-updates wait for idle windows and never interrupt active chats.
pub struct ActiveGenerationGuard {
    active: Arc<AtomicUsize>,
    process_start: Instant,
    last_activity_ms: Arc<AtomicU64>,
    idle_notify: Arc<Notify>,
}

impl Drop for ActiveGenerationGuard {
    fn drop(&mut self) {
        self.last_activity_ms
            .store(monotonic_elapsed_ms(self.process_start), Ordering::Release);
        if self.active.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.idle_notify.notify_waiters();
        }
    }
}

fn monotonic_elapsed_ms(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_millis())
        .unwrap_or(u64::MAX)
        .max(1)
}

#[derive(Debug, Clone)]
struct SessionOriginRecord {
    origin: String,
    crossed: bool,
    last_seen: Instant,
}

/// Shared application state accessed by proxy handlers, control-plane API, and tray menu.
pub struct AppState {
    store: ConfigStore,
    config_write_lock: Mutex<()>,
    config: RwLock<Arc<BridgeConfig>>,
    prefer_cloud_code_prod: AtomicBool,
    slots: RwLock<SlotIndex>,
    catalog_icons: RwLock<LearnedIcons>,
    cached_native_catalog: RwLock<Option<(u64, Vec<u8>)>>,
    cached_load_code_assist: RwLock<Option<(u64, Vec<u8>)>>,
    session_route_origins: RwLock<HashMap<String, SessionOriginRecord>>,
    cascade_fnv_aliases: RwLock<HashMap<String, (String, Instant)>>,
    sync_cooldown: RwLock<SyncCooldownState>,
    auto_sync_in_flight: AtomicBool,
    login_codes: RwLock<HashMap<String, Instant>>,
    sessions: RwLock<HashMap<String, Instant>>,
    bound_host: RwLock<String>,
    bound_port: AtomicU16,
    server_ready_flag: AtomicBool,
    server_ready: Arc<Notify>,
    launch_in_flight: AtomicBool,
    live_monitor: RwLock<LiveMonitorSnapshot>,
    last_launched_hook: RwLock<Option<RuntimeHookRecord>>,
    wallpaper_rev: AtomicU64,
    wallpaper_file_rev: AtomicU64,
    mascot_file_rev: AtomicU64,
    wallpaper_media_token: String,
    wallpaper_notify: Arc<Notify>,
    require_auth: bool,
    shutdown_flag: AtomicBool,
    shutdown: Arc<Notify>,
    process_start: Instant,
    active_generations: Arc<AtomicUsize>,
    last_generation_activity_ms: Arc<AtomicU64>,
    generation_idle_notify: Arc<Notify>,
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
        let bound_host = cfg.server.host.clone();
        let port = cfg.server.port;
        let http = reqwest::Client::builder()
            .connect_timeout(Duration::from_secs(10))
            .tcp_keepalive(Duration::from_secs(30))
            .pool_idle_timeout(Duration::from_secs(90))
            .pool_max_idle_per_host(128)
            .http2_adaptive_window(true)
            .http2_keep_alive_interval(Some(Duration::from_secs(30)))
            .http2_keep_alive_timeout(Duration::from_secs(15))
            .http2_keep_alive_while_idle(true)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| error::BridgeError::Upstream(format!("http client init failed: {e}")))?;

        let native_cache = store.data_dir().join("native_models.json");
        let saved_hook = antigravity::load_runtime_hook(store.data_dir());
        let saved_slots: HashMap<String, String> = load_json_file(store.data_dir(), CATALOG_SLOTS_FILE);
        let ever_assigned: HashSet<String> = saved_slots.keys().cloned().collect();
        let saved_icons: LearnedIcons = load_json_file(store.data_dir(), CATALOG_ICONS_FILE);
        Ok(Self {
            store,
            config_write_lock: Mutex::new(()),
            config: RwLock::new(Arc::new(cfg)),
            prefer_cloud_code_prod: AtomicBool::new(false),
            slots: RwLock::new(SlotIndex {
                catalog_slots: saved_slots,
                ever_assigned_slots: ever_assigned,
                native_upstream_slots: HashSet::new(),
            }),
            catalog_icons: RwLock::new(saved_icons),
            cached_native_catalog: RwLock::new(None),
            cached_load_code_assist: RwLock::new(None),
            session_route_origins: RwLock::new(HashMap::new()),
            cascade_fnv_aliases: RwLock::new(HashMap::new()),
            sync_cooldown: RwLock::new(SyncCooldownState::default()),
            auto_sync_in_flight: AtomicBool::new(false),
            login_codes: RwLock::new(HashMap::new()),
            sessions: RwLock::new(HashMap::new()),
            bound_host: RwLock::new(bound_host),
            bound_port: AtomicU16::new(port),
            server_ready_flag: AtomicBool::new(false),
            server_ready: Arc::new(Notify::new()),
            launch_in_flight: AtomicBool::new(false),
            live_monitor: RwLock::new(LiveMonitorSnapshot::default()),
            last_launched_hook: RwLock::new(saved_hook),
            wallpaper_rev: AtomicU64::new(1),
            wallpaper_file_rev: AtomicU64::new(1),
            mascot_file_rev: AtomicU64::new(1),
            wallpaper_media_token: random_hex(16),
            wallpaper_notify: Arc::new(Notify::new()),
            require_auth,
            shutdown_flag: AtomicBool::new(false),
            shutdown,
            process_start: Instant::now(),
            active_generations: Arc::new(AtomicUsize::new(0)),
            last_generation_activity_ms: Arc::new(AtomicU64::new(0)),
            generation_idle_notify: Arc::new(Notify::new()),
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

    /// Signal graceful shutdown to the HTTP server, background tasks, and OS tray thread.
    pub fn request_shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::Release);
        self.shutdown.notify_waiters();
    }

    /// Return `true` once graceful shutdown has been requested.
    #[must_use]
    pub fn is_shutting_down(&self) -> bool {
        self.shutdown_flag.load(Ordering::Acquire)
    }

    /// Wait until graceful shutdown is signaled without missing prior notifications.
    pub async fn wait_shutdown(&self) {
        let notified = self.shutdown.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.shutdown_flag.load(Ordering::Acquire) {
            return;
        }
        notified.await;
    }

    /// Acquire an RAII guard for an in-flight model generation (including streaming SSE body).
    #[must_use]
    pub fn begin_generation(&self) -> ActiveGenerationGuard {
        self.active_generations.fetch_add(1, Ordering::AcqRel);
        self.last_generation_activity_ms
            .store(monotonic_elapsed_ms(self.process_start), Ordering::Release);
        ActiveGenerationGuard {
            active: Arc::clone(&self.active_generations),
            process_start: self.process_start,
            last_activity_ms: Arc::clone(&self.last_generation_activity_ms),
            idle_notify: Arc::clone(&self.generation_idle_notify),
        }
    }

    /// Number of currently active model generation requests / open SSE streams.
    #[must_use]
    pub fn active_generation_count(&self) -> usize {
        self.active_generations.load(Ordering::Acquire)
    }

    /// Return `true` when zero generations are active and at least `quiet_window` has elapsed
    /// since the last generation activity (using a monotonic process clock).
    #[must_use]
    pub fn is_generation_idle(&self, quiet_window: Duration) -> bool {
        if self.active_generations.load(Ordering::Acquire) > 0 {
            return false;
        }
        let last = self.last_generation_activity_ms.load(Ordering::Acquire);
        if last == 0 {
            return true;
        }
        let quiet_ms = u64::try_from(quiet_window.as_millis()).unwrap_or(u64::MAX);
        monotonic_elapsed_ms(self.process_start).saturating_sub(last) >= quiet_ms
    }

    /// Wait until no generation streams are active for `quiet_window` consecutively, returning
    /// `false` if `max_wait` expires or shutdown fires first.
    pub async fn wait_until_generation_idle(
        &self,
        quiet_window: Duration,
        max_wait: Duration,
    ) -> bool {
        let deadline = Instant::now() + max_wait;
        loop {
            if self.is_shutting_down() {
                return false;
            }
            if self.is_generation_idle(quiet_window) {
                return true;
            }
            let now = Instant::now();
            if now >= deadline {
                return false;
            }
            let remaining_total = deadline.saturating_duration_since(now);
            if self.active_generations.load(Ordering::Acquire) > 0 {
                // Register waiter BEFORE re-checking active_generations to prevent lost wakeups.
                let notified = self.generation_idle_notify.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                if self.active_generations.load(Ordering::Acquire) == 0 {
                    continue;
                }
                tokio::select! {
                    biased;
                    () = self.wait_shutdown() => return false,
                    () = notified => {}
                    () = tokio::time::sleep(remaining_total) => return false,
                }
            } else {
                let last = self.last_generation_activity_ms.load(Ordering::Acquire);
                let quiet_ms = u64::try_from(quiet_window.as_millis()).unwrap_or(u64::MAX);
                let elapsed_ms = monotonic_elapsed_ms(self.process_start).saturating_sub(last);
                let need = Duration::from_millis(quiet_ms.saturating_sub(elapsed_ms).max(50));
                let sleep_for = need.min(remaining_total);
                tokio::select! {
                    biased;
                    () = self.wait_shutdown() => return false,
                    () = tokio::time::sleep(sleep_for) => {}
                }
            }
        }
    }

    /// Wait until the HTTP listener has bound to its local socket without losing early readiness.
    pub async fn wait_ready(&self) {
        let notified = self.server_ready.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.server_ready_flag.load(Ordering::Acquire) {
            return;
        }
        notified.await;
    }

    /// O(1) lock-free-style snapshot of the current in-memory configuration.
    #[must_use]
    pub fn config_snapshot(&self) -> Arc<BridgeConfig> {
        Arc::clone(&self.config.read().unwrap_or_else(|e| e.into_inner()))
    }

    /// Transactionally read, mutate, validate, persist, and hot-reload configuration under
    /// `config_write_lock` so concurrent UI edits and background auto-syncs cannot clobber each other.
    ///
    /// # Errors
    /// Returns [`error::BridgeError`] if the mutator, validation, or atomic disk save fails.
    pub fn mutate_config<T>(
        &self,
        mutator: impl FnOnce(&mut BridgeConfig) -> Result<(bool, T)>,
    ) -> Result<T> {
        let _write_guard = self
            .config_write_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let mut next = (**self.config.read().unwrap_or_else(|e| e.into_inner())).clone();
        let (should_save, out) = mutator(&mut next)?;
        if should_save {
            self.store.save(&next)?;
            let mut guard = self.config.write().unwrap_or_else(|e| e.into_inner());
            *guard = Arc::new(next);
        }
        Ok(out)
    }

    /// Async wrapper around [`Self::mutate_config`] that runs encryption and disk persistence
    /// on Tokio's blocking thread pool so proxy streams never stall on file I/O.
    ///
    /// # Errors
    /// Returns [`error::BridgeError`] if the mutator, validation, disk save, or blocking task fails.
    pub async fn mutate_config_async<T: Send + 'static>(
        self: &Arc<Self>,
        mutator: impl FnOnce(&mut BridgeConfig) -> Result<(bool, T)> + Send + 'static,
    ) -> Result<T> {
        let state = Arc::clone(self);
        tokio::task::spawn_blocking(move || state.mutate_config(mutator))
            .await
            .map_err(|e| error::BridgeError::Upstream(format!("config save task failed: {e}")))?
    }

    /// Record the actual TCP host & port the HTTP server bound to.
    pub fn set_bound_endpoint(&self, host: String, port: u16) {
        if let Ok(mut guard) = self.bound_host.write() {
            *guard = host;
        }
        self.bound_port.store(port, Ordering::Relaxed);
    }

    /// Record the actual TCP port the HTTP server bound to (tests only).
    #[cfg(test)]
    pub fn set_bound_port(&self, port: u16) {
        self.bound_port.store(port, Ordering::Relaxed);
    }

    /// Currently bound local HTTP port.
    #[must_use]
    pub fn bound_port(&self) -> u16 {
        self.bound_port.load(Ordering::Relaxed)
    }

    /// Local proxy base URL (`http://127.0.0.1:<port>` or `http://[::1]:<port>`).
    #[must_use]
    pub fn proxy_url(&self) -> String {
        let host = self
            .bound_host
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| "127.0.0.1".to_owned());
        format_proxy_url(&host, self.bound_port())
    }

    /// Directory where `config.json` and local assets (like uploaded wallpaper) live.
    #[must_use]
    pub fn data_dir(&self) -> &Path {
        self.store.data_dir()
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

    /// Wake the background Antigravity monitor without forcing a CSS revision bump.
    pub fn notify_monitor(&self) {
        self.wallpaper_notify.notify_waiters();
    }

    /// Latest live Antigravity process and hook status maintained by the background monitor.
    #[must_use]
    pub fn live_antigravity_snapshot(&self) -> LiveMonitorSnapshot {
        self.live_monitor
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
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

    /// Launch Antigravity connected to the local proxy with loopback CDP enabled so live
    /// background, mascot, and chat effects can attach immediately or on demand.
    ///
    /// # Errors
    /// Returns [`error::BridgeError::Antigravity`] if launching Antigravity fails or a launch is already in progress.
    pub fn launch_antigravity_app(&self) -> Result<String> {
        if self
            .launch_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(error::BridgeError::Antigravity(
                "Antigravity launch already in progress".to_owned(),
            ));
        }
        let _guard = InFlightGuard(&self.launch_in_flight);

        let cfg = self.config_snapshot();
        let chosen_cdp = antigravity::reserve_loopback_port();
        if let Ok(mut mon) = self.live_monitor.write() {
            mon.hook_state = HookState::Hooking;
        }

        let launched = antigravity::launch_with_proxy_detailed(
            cfg.antigravity_resources.as_deref(),
            &self.proxy_url(),
            Some(Arc::clone(&self.logs)),
            chosen_cdp,
            cfg.hook_aicode_endpoint,
            cfg.hook_baicode_prediction_endpoint,
        )?;

        self.reset_auto_sync_cooldown();
        let rec = RuntimeHookRecord {
            pid: launched.pid,
            cdp_port: chosen_cdp,
            proxy_url: self.proxy_url(),
            launched_at_ms: system_time_ms(SystemTime::now()),
        };
        antigravity::save_runtime_hook(self.data_dir(), &rec);
        if let Ok(mut guard) = self.last_launched_hook.write() {
            *guard = Some(rec);
        }
        if let Ok(mut mon) = self.live_monitor.write() {
            mon.running = true;
            mon.pid = Some(launched.pid);
            mon.hook_state = HookState::Hooking;
            mon.proxy_connected = Some(true);
            mon.cdp_port = chosen_cdp;
            mon.cdp_active = false;
            mon.cdp_targets = 0;
        }
        self.bump_wallpaper_rev();

        Ok(launched.executable)
    }

    /// Spawn the continuous Antigravity monitor that tracks ON/OFF state, re-attaches CDP,
    /// and auto-hooks unhooked Antigravity instances when `autoHookAntigravity` is enabled.
    pub fn spawn_antigravity_monitor(self: &Arc<Self>) {
        let state = Arc::clone(self);
        tokio::spawn(async move {
            let mut is_initial_scan = true;
            let mut tracked_pid: Option<u32> = None;
            let mut pid_first_seen = Instant::now();
            let mut pid_seen_wall = SystemTime::now();
            let mut tracked_cdp_port: Option<u16> = None;
            let mut tracked_launched_by_bridge = false;
            let mut cdp_active = false;
            let mut cdp_targets = 0usize;
            let mut applied: HashMap<String, (String, u64)> = HashMap::new();
            let mut cached_rev = 0_u64;
            let mut cached_js = String::new();
            let mut last_cdp_sync_at: Option<Instant> = None;
            let mut auto_hook_attempted_pids: HashSet<u32> = HashSet::new();
            let mut consecutive_auto_hooks: u32 = 0;
            let mut last_auto_hook_at: Option<Instant> = None;
            let mut prev_logged_state: Option<HookState> = None;

            loop {
                let running_pid = tokio::task::spawn_blocking(antigravity::find_running_antigravity_pid)
                    .await
                    .ok()
                    .flatten();
                let mut sleep_dur = if running_pid.is_some() {
                    Duration::from_secs(2)
                } else {
                    Duration::from_secs(4)
                };

                if let Some(pid) = running_pid {
                    if tracked_pid != Some(pid) {
                        tracked_pid = Some(pid);
                        pid_first_seen = Instant::now();
                        pid_seen_wall = SystemTime::now();
                        applied.clear();
                        cdp_active = false;
                        cdp_targets = 0;
                        last_cdp_sync_at = None;

                        let hook_rec = state
                            .last_launched_hook
                            .read()
                            .ok()
                            .and_then(|g| g.clone());
                        let proxy_url = state.proxy_url();
                        if let Some(rec) = &hook_rec
                            && rec.pid == pid
                            && rec.proxy_url == proxy_url
                        {
                            tracked_cdp_port = rec.cdp_port;
                            tracked_launched_by_bridge = true;
                        } else {
                            tracked_cdp_port = tokio::task::spawn_blocking(move || {
                                antigravity::inspect_process_cdp_port(pid)
                            })
                            .await
                            .ok()
                            .flatten();
                            if let Some(mut rec) = hook_rec
                                && matches_bridge_relaunch(&rec, tracked_cdp_port, &proxy_url)
                            {
                                // Electron app.relaunch() (e.g. Local <-> WSL switch) changes PID
                                // while preserving our proxy env, WSLENV, and --remote-debugging-port.
                                rec.pid = pid;
                                let dir = state.data_dir().to_path_buf();
                                let rec_save = rec.clone();
                                let _ = tokio::task::spawn_blocking(move || {
                                    antigravity::save_runtime_hook(&dir, &rec_save);
                                })
                                .await;
                                if let Ok(mut guard) = state.last_launched_hook.write() {
                                    *guard = Some(rec);
                                }
                                tracked_launched_by_bridge = true;
                            } else {
                                tracked_launched_by_bridge = false;
                            }
                        }
                        state.logs.push(
                            "bridge",
                            "INFO",
                            &format!(
                                "detected Antigravity (pid={pid}, cdp_port={})",
                                tracked_cdp_port.map_or_else(|| "none".to_owned(), |p| p.to_string())
                            ),
                        );
                    }

                    let cfg = state.config_snapshot();
                    let cfg_for_vis = Arc::clone(&cfg);
                    let dir_for_vis = state.data_dir().to_path_buf();
                    let visuals_need_cdp = tokio::task::spawn_blocking(move || {
                        visuals_require_cdp(&cfg_for_vis, &dir_for_vis)
                    })
                    .await
                    .unwrap_or(false);

                    if let Some(port) = tracked_cdp_port {
                        let rev = state.wallpaper_rev.load(Ordering::Acquire);
                        let rev_changed = rev != cached_rev;
                        if rev_changed {
                            let snap = Arc::clone(&cfg);
                            let media_url = state.wallpaper_media_url();
                            let mascot_url = state.mascot_media_url();
                            let dir = state.data_dir().to_path_buf();
                            cached_js = tokio::task::spawn_blocking(move || {
                                wallpaper::build_injection_js(
                                    &snap.wallpaper,
                                    &snap.chat_effects,
                                    &dir,
                                    Some(&media_url),
                                    Some(&mascot_url),
                                )
                            })
                            .await
                            .unwrap_or_default();
                            cached_rev = rev;
                        }
                        // Once CDP is confirmed attached and visuals are disabled, skip idle 12s polling
                        // until a wallpaper/chat-effects revision bump arrives.
                        let should_sync = rev_changed
                            || !cdp_active
                            || (visuals_need_cdp
                                && (cdp_targets == 0
                                    && last_cdp_sync_at
                                        .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
                                    || pid_first_seen.elapsed() < Duration::from_secs(30)
                                    || last_cdp_sync_at
                                        .is_none_or(|t| t.elapsed() >= Duration::from_secs(12))));
                        if should_sync {
                            last_cdp_sync_at = Some(Instant::now());
                            match wallpaper::sync_cdp_targets(
                                &state.http,
                                port,
                                &cached_js,
                                cached_rev,
                                &mut applied,
                            )
                            .await
                            {
                                Ok((live_count, _injected)) => {
                                    // Keep cdp_active = true when live_count == 0 (windows closed to tray).
                                    cdp_active = true;
                                    cdp_targets = live_count;
                                }
                                Err(_) => {
                                    if pid_first_seen.elapsed() >= Duration::from_secs(15)
                                        || !cdp_active
                                    {
                                        cdp_active = false;
                                        cdp_targets = 0;
                                    }
                                }
                            }
                        }
                    } else {
                        cdp_active = false;
                        cdp_targets = 0;
                    }

                    let min_log_time = if is_initial_scan || tracked_launched_by_bridge {
                        None
                    } else {
                        Some(
                            pid_seen_wall
                                .checked_sub(Duration::from_secs(3))
                                .unwrap_or(pid_seen_wall),
                        )
                    };
                    let proxy_url_for_log = state.proxy_url();
                    let hook_aicode = cfg.hook_aicode_endpoint;
                    let hook_baicode_pred = cfg.hook_baicode_prediction_endpoint;
                    let (log_route, log_proxy) = tokio::task::spawn_blocking(move || {
                        antigravity::inspect_ls_log_since_with_flags(
                            &proxy_url_for_log,
                            min_log_time,
                            hook_aicode,
                            hook_baicode_pred,
                        )
                    })
                    .await
                    .unwrap_or((None, None));
                    let pid_seen_ms = system_time_ms(pid_seen_wall);
                    let traffic_hit = state
                        .traffic
                        .last_request_ms()
                        .is_some_and(|ms| ms >= pid_seen_ms.saturating_sub(3000));

                    let proxy_connected = if log_proxy == Some(false) {
                        Some(false)
                    } else if log_proxy == Some(true)
                        || traffic_hit
                        || tracked_launched_by_bridge
                        || cdp_active
                    {
                        Some(true)
                    } else if pid_first_seen.elapsed() >= Duration::from_secs(7) {
                        Some(false)
                    } else {
                        None
                    };

                    let hook_state = if proxy_connected == Some(true) && cdp_active {
                        HookState::Hooked
                    } else if proxy_connected == Some(true)
                        && tracked_cdp_port.is_some()
                        && pid_first_seen.elapsed() < Duration::from_secs(15)
                    {
                        HookState::Hooking
                    } else if proxy_connected == Some(true) {
                        HookState::ProxyOnly
                    } else if proxy_connected == Some(false) {
                        HookState::Unhooked
                    } else {
                        HookState::Hooking
                    };

                    if prev_logged_state != Some(hook_state) {
                        state.logs.push(
                            "bridge",
                            "INFO",
                            &format!("Antigravity hook state -> {hook_state:?} (pid={pid})"),
                        );
                        prev_logged_state = Some(hook_state);
                    }

                    if hook_state == HookState::Hooked {
                        consecutive_auto_hooks = 0;
                    }
                    let launch_in_flight = state.launch_in_flight.load(Ordering::Acquire);
                    let cooldown = if consecutive_auto_hooks >= 1 {
                        Duration::from_secs(120)
                    } else {
                        Duration::from_secs(30)
                    };
                    let in_cooldown = last_auto_hook_at.is_some_and(|t| t.elapsed() < cooldown);
                    let already_attempted =
                        auto_hook_attempted_pids.contains(&pid) || consecutive_auto_hooks >= 2;
                    let needs_visibility_check = should_trigger_auto_hook(
                        cfg.auto_hook_antigravity,
                        tracked_launched_by_bridge,
                        launch_in_flight,
                        already_attempted,
                        in_cooldown,
                        hook_state,
                        tracked_cdp_port.is_some(),
                        visuals_need_cdp,
                        true,
                    );
                    let should_auto_hook = if needs_visibility_check {
                        tokio::task::spawn_blocking(move || {
                            antigravity::process_has_visible_window(pid)
                        })
                        .await
                        .unwrap_or(false)
                    } else {
                        false
                    };

                    if let Ok(mut mon) = state.live_monitor.write() {
                        mon.running = true;
                        mon.pid = Some(pid);
                        mon.hook_state = if should_auto_hook {
                            HookState::Hooking
                        } else {
                            hook_state
                        };
                        mon.proxy_connected = proxy_connected;
                        mon.detected_log_route = log_route;
                        mon.cdp_port = tracked_cdp_port;
                        mon.cdp_active = cdp_active;
                        mon.cdp_targets = cdp_targets;
                    }

                    if should_auto_hook {
                        if auto_hook_attempted_pids.len() >= 64 {
                            auto_hook_attempted_pids.clear();
                        }
                        auto_hook_attempted_pids.insert(pid);
                        consecutive_auto_hooks = consecutive_auto_hooks.saturating_add(1);
                        last_auto_hook_at = Some(Instant::now());
                        state.logs.push(
                            "bridge",
                            "INFO",
                            &format!("auto-hooking Antigravity (pid={pid}, prev={hook_state:?})"),
                        );
                        let launch_state = Arc::clone(&state);
                        match tokio::task::spawn_blocking(move || launch_state.launch_antigravity_app())
                            .await
                        {
                            Ok(Ok(exe)) => {
                                state.logs.push(
                                    "bridge",
                                    "INFO",
                                    &format!("auto-hooked Antigravity cleanly: {exe}"),
                                );
                                sleep_dur = Duration::from_millis(700);
                            }
                            Ok(Err(err)) => {
                                state.logs.push(
                                    "bridge",
                                    "WARN",
                                    &format!("auto-hook failed: {err}"),
                                );
                            }
                            Err(err) => {
                                state.logs.push(
                                    "bridge",
                                    "WARN",
                                    &format!("auto-hook task error: {err}"),
                                );
                            }
                        }
                    }
                } else {
                    if tracked_pid.take().is_some() {
                        state.logs.push("bridge", "INFO", "Antigravity stopped (OFF)");
                    }
                    tracked_cdp_port = None;
                    tracked_launched_by_bridge = false;
                    cdp_active = false;
                    cdp_targets = 0;
                    applied.clear();
                    last_cdp_sync_at = None;
                    auto_hook_attempted_pids.clear();
                    consecutive_auto_hooks = 0;
                    last_auto_hook_at = None;
                    prev_logged_state = None;
                    if let Ok(mut mon) = state.live_monitor.write() {
                        *mon = LiveMonitorSnapshot::default();
                    }
                }

                is_initial_scan = false;
                tokio::select! {
                    _ = state.wallpaper_notify.notified() => {}
                    () = state.wait_shutdown() => break,
                    _ = tokio::time::sleep(sleep_dur) => {}
                }
            }
        });
    }

    /// Whether `/api/*` enforces the local session cookie.
    #[must_use]
    pub fn require_auth(&self) -> bool {
        self.require_auth
    }

    /// Ordered Cloud Code upstream origins, preferring the last successful tier (lock-free, zero-alloc).
    #[must_use]
    pub fn cloud_code_upstreams(&self) -> [&'static str; 2] {
        if self.prefer_cloud_code_prod.load(Ordering::Relaxed) {
            [CLOUD_CODE_PROD, CLOUD_CODE_DAILY]
        } else {
            [CLOUD_CODE_DAILY, CLOUD_CODE_PROD]
        }
    }

    /// Remember which Cloud Code origin succeeded for this account.
    pub fn set_preferred_cloud_code(&self, origin: &str) {
        self.prefer_cloud_code_prod
            .store(origin == CLOUD_CODE_PROD, Ordering::Relaxed);
    }

    /// Snapshot the current `placeholder_slot -> custom_model.id` map for sticky slot reuse.
    #[must_use]
    pub fn catalog_slots(&self) -> HashMap<String, String> {
        self.slots
            .read()
            .map(|g| g.catalog_slots.clone())
            .unwrap_or_default()
    }

    /// Cache and persist the latest `placeholder_slot -> custom_model.id` map produced by catalog merge.
    pub fn set_catalog_slots(&self, slots: HashMap<String, String>) {
        let changed = if let Ok(mut guard) = self.slots.write() {
            for key in slots.keys() {
                guard.ever_assigned_slots.insert(key.clone());
            }
            if guard.catalog_slots == slots {
                false
            } else {
                guard.catalog_slots = slots.clone();
                true
            }
        } else {
            false
        };
        if changed {
            save_json_file_async_friendly(self.store.data_dir(), CATALOG_SLOTS_FILE, slots);
        }
    }

    /// Merge newly assigned `placeholder_slot -> custom_model.id` entries into the sticky slot
    /// index without wiping entries populated by other endpoints (e.g. Cloud Code vs BAIC).
    pub fn merge_catalog_slots(&self, slots: HashMap<String, String>) {
        if slots.is_empty() {
            return;
        }
        let snapshot = if let Ok(mut guard) = self.slots.write() {
            let mut changed = false;
            for (key, val) in slots {
                guard.ever_assigned_slots.insert(key.clone());
                if guard.catalog_slots.get(&key) != Some(&val) {
                    guard.catalog_slots.insert(key, val);
                    changed = true;
                }
            }
            changed.then(|| guard.catalog_slots.clone())
        } else {
            None
        };
        if let Some(full_map) = snapshot {
            save_json_file_async_friendly(self.store.data_dir(), CATALOG_SLOTS_FILE, full_map);
        }
    }

    /// Record the raw placeholder slot IDs observed from upstream Google Cloud Code catalogs.
    /// Clears any reclaimed native slots from `ever_assigned_slots` so Google-owned slots are
    /// never falsely 503-blocked as synthetic after an account switch or offline fallback.
    pub fn set_native_upstream_slots(&self, slots: HashSet<String>) {
        if let Ok(mut guard) = self.slots.write() {
            for native in &slots {
                if !guard.catalog_slots.contains_key(native) {
                    guard.ever_assigned_slots.remove(native);
                }
            }
            guard.native_upstream_slots = slots;
        }
    }

    /// Resolve a placeholder slot into `(raw_slot_target, ever_assigned, is_native_upstream)`
    /// under a single read lock. `raw_slot_target` may carry an encoded thinking level
    /// (`model_id::level`); callers should decode via [`crate::catalog::decode_slot_target`].
    #[must_use]
    pub fn resolve_slot_info(&self, requested: &str) -> (Option<String>, bool, bool) {
        let key = crate::routing::strip_models_prefix(requested).to_ascii_lowercase();
        let Ok(guard) = self.slots.read() else {
            return (None, false, false);
        };
        (
            guard.catalog_slots.get(&key).cloned(),
            guard.ever_assigned_slots.contains(&key),
            guard.native_upstream_slots.contains(&key),
        )
    }

    /// Resolve a placeholder slot (e.g. `MODEL_PLACEHOLDER_M334`) back to its base `CustomModelConfig::id`.
    #[cfg(test)]
    #[must_use]
    pub fn resolve_catalog_slot(&self, requested: &str) -> Option<String> {
        let key = crate::routing::strip_models_prefix(requested).to_ascii_lowercase();
        let raw = self.slots.read().ok()?.catalog_slots.get(&key).cloned()?;
        Some(crate::catalog::decode_slot_target(&raw).0.to_owned())
    }

    /// Snapshot persisted `iconDetails` tables learned from Google Cloud Code catalogs.
    #[must_use]
    pub fn catalog_icons(&self) -> LearnedIcons {
        self.catalog_icons
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Merge newly learned Google `iconDetails` into the persisted cache when changed.
    pub fn merge_catalog_icons(&self, newer: &LearnedIcons) {
        let updated = if let Ok(mut guard) = self.catalog_icons.write() {
            if guard.merge_from(newer) {
                Some(guard.clone())
            } else {
                None
            }
        } else {
            None
        };
        if let Some(snapshot) = updated {
            save_json_file_async_friendly(self.store.data_dir(), CATALOG_ICONS_FILE, snapshot);
        }
    }

    /// Cache the latest raw native Google catalog response keyed by `Authorization` hash.
    pub fn set_cached_native_catalog(&self, auth_key: u64, bytes: &[u8]) {
        if auth_key == 0 {
            return;
        }
        if let Ok(mut guard) = self.cached_native_catalog.write() {
            *guard = Some((auth_key, bytes.to_vec()));
        }
    }

    /// Return the cached raw native Google catalog response if it matches `auth_key`.
    #[must_use]
    pub fn cached_native_catalog(&self, auth_key: u64) -> Option<Vec<u8>> {
        if auth_key == 0 {
            return None;
        }
        let guard = self.cached_native_catalog.read().ok()?;
        let (stored_key, bytes) = guard.as_ref()?;
        (*stored_key == auth_key).then(|| bytes.clone())
    }

    /// Cache the latest raw `/v1internal:loadCodeAssist` response keyed by `Authorization` hash.
    pub fn set_cached_load_code_assist(&self, auth_key: u64, bytes: &[u8]) {
        if auth_key == 0 {
            return;
        }
        if let Ok(mut guard) = self.cached_load_code_assist.write() {
            *guard = Some((auth_key, bytes.to_vec()));
        }
    }

    /// Return the cached raw `/v1internal:loadCodeAssist` response if it matches `auth_key`.
    #[must_use]
    pub fn cached_load_code_assist(&self, auth_key: u64) -> Option<Vec<u8>> {
        if auth_key == 0 {
            return None;
        }
        let guard = self.cached_load_code_assist.read().ok()?;
        let (stored_key, bytes) = guard.as_ref()?;
        (*stored_key == auth_key).then(|| bytes.clone())
    }

    /// Read-only check returning `true` when any key in `session_keys` already belongs to a
    /// different or mixed route origin, without mutating `session_route_origins`.
    /// Used by read-only `countTokens` requests so token probes scrub cross-boundary artifacts
    /// without poisoning a live session's recorded origin.
    #[must_use]
    pub fn would_cross_route_boundary(&self, session_keys: &[&str], target_origin: &str) -> bool {
        let Ok(guard) = self.session_route_origins.read() else {
            return false;
        };
        let now = Instant::now();
        session_keys
            .iter()
            .copied()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .any(|key| {
                guard.get(key).is_some_and(|rec| {
                    now.saturating_duration_since(rec.last_seen) < SESSION_ROUTE_ORIGIN_TTL
                        && (rec.crossed || rec.origin != target_origin)
                })
            })
    }

    /// Record a verified Antigravity dual-ID alias (`fnv1a64(cascade_id) -> cascade_id`) so
    /// subsequent requests carrying only the numeric FNV `sessionId` (without `labels.cascade_id`)
    /// still resolve to the exact same canonical `cascade_id` for CPA session affinity.
    pub fn record_cascade_fnv_alias(&self, fnv_session_id: &str, cascade_id: &str) {
        let fnv = fnv_session_id.trim();
        let casc = cascade_id.trim();
        if fnv.is_empty() || casc.is_empty() || fnv == casc {
            return;
        }
        let now = Instant::now();
        if let Ok(guard) = self.cascade_fnv_aliases.read()
            && guard.get(fnv).is_some_and(|(existing, ts)| {
                existing == casc
                    && now.saturating_duration_since(*ts) < SESSION_ROUTE_REFRESH_INTERVAL
            })
        {
            return;
        }
        let Ok(mut guard) = self.cascade_fnv_aliases.write() else {
            return;
        };
        if guard.len() >= MAX_SESSION_ROUTE_ORIGINS {
            guard.retain(|_, (_, ts)| {
                now.saturating_duration_since(*ts) < SESSION_ROUTE_ORIGIN_TTL
            });
            if guard.len() >= MAX_SESSION_ROUTE_ORIGINS {
                let drop_count = MAX_SESSION_ROUTE_ORIGINS / 4;
                let mut entries: Vec<(String, Instant)> = guard
                    .iter()
                    .map(|(k, (_, ts))| (k.clone(), *ts))
                    .collect();
                entries.sort_by_key(|(_, ts)| *ts);
                for (k, _) in entries.into_iter().take(drop_count) {
                    guard.remove(&k);
                }
            }
        }
        guard.insert(fnv.to_owned(), (casc.to_owned(), now));
    }

    /// Resolve a previously verified Antigravity numeric FNV-1a64 `sessionId` back to its
    /// canonical `cascade_id` UUID.
    #[must_use]
    pub fn resolve_cascade_fnv_alias(&self, fnv_session_id: &str) -> Option<String> {
        let fnv = fnv_session_id.trim();
        if fnv.is_empty() {
            return None;
        }
        let guard = self.cascade_fnv_aliases.read().ok()?;
        let (casc, ts) = guard.get(fnv)?;
        if Instant::now().saturating_duration_since(*ts) < SESSION_ROUTE_ORIGIN_TTL {
            Some(casc.clone())
        } else {
            None
        }
    }

    /// Track the route origin (`"account"` or `"remote:<id>"`) for each session/conversation ID
    /// and return `true` whenever this conversation has crossed (or is crossing) a trust boundary
    /// (`account <-> remote` or `remote:a -> remote:b`). Once a session becomes mixed-origin,
    /// subsequent turns continue scrubbing historical cross-account `thoughtSignature` and
    /// `googleapis.com` `fileUri` artifacts because Antigravity replays full conversation history.
    pub fn record_and_check_route_boundary(&self, session_keys: &[&str], target_origin: &str) -> bool {
        let clean_keys: Vec<&str> = session_keys
            .iter()
            .copied()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        if clean_keys.is_empty() {
            return false;
        }
        let now = Instant::now();
        // Shared read-lock fast path: steady-state single-origin turns avoid write contention
        // and heap allocations completely under 50+ concurrent streams.
        if let Ok(guard) = self.session_route_origins.read() {
            let all_fresh_pure_same = clean_keys.iter().all(|key| {
                guard.get(*key).is_some_and(|rec| {
                    !rec.crossed
                        && rec.origin == target_origin
                        && now.saturating_duration_since(rec.last_seen)
                            < SESSION_ROUTE_REFRESH_INTERVAL
                })
            });
            if all_fresh_pure_same {
                return false;
            }
        }
        let Ok(mut guard) = self.session_route_origins.write() else {
            return false;
        };
        if guard.len() >= MAX_SESSION_ROUTE_ORIGINS {
            guard.retain(|_, rec| {
                now.saturating_duration_since(rec.last_seen) < SESSION_ROUTE_ORIGIN_TTL
            });
            if guard.len() >= MAX_SESSION_ROUTE_ORIGINS {
                let drop_count = MAX_SESSION_ROUTE_ORIGINS / 4;
                let mut entries: Vec<(String, Instant)> = guard
                    .iter()
                    .map(|(k, rec)| (k.clone(), rec.last_seen))
                    .collect();
                entries.sort_by_key(|(_, ts)| *ts);
                for (k, _) in entries.into_iter().take(drop_count) {
                    guard.remove(&k);
                }
            }
        }
        let mut crossed = false;
        for key in &clean_keys {
            if let Some(rec) = guard.get(*key)
                && now.saturating_duration_since(rec.last_seen) < SESSION_ROUTE_ORIGIN_TTL
                && (rec.crossed || rec.origin != target_origin)
            {
                crossed = true;
            }
        }
        for key in clean_keys {
            if let Some(rec) = guard.get_mut(key) {
                let stale = now.saturating_duration_since(rec.last_seen) >= SESSION_ROUTE_ORIGIN_TTL;
                if stale {
                    rec.origin.clear();
                    rec.origin.push_str(target_origin);
                    rec.crossed = crossed;
                } else if crossed || rec.origin != target_origin {
                    rec.crossed = true;
                    rec.origin.clear();
                    rec.origin.push_str(target_origin);
                }
                rec.last_seen = now;
            } else {
                guard.insert(
                    key.to_owned(),
                    SessionOriginRecord {
                        origin: target_origin.to_owned(),
                        crossed,
                        last_seen: now,
                    },
                );
            }
        }
        crossed
    }

    /// Clear the auto-sync cooldown so the next catalog request refreshes remote models immediately.
    pub fn reset_auto_sync_cooldown(&self) {
        if let Ok(mut guard) = self.sync_cooldown.write() {
            guard.last_ok = None;
            guard.last_err = None;
        }
    }

    fn has_enabled_remote(&self) -> bool {
        self.config_snapshot()
            .remotes
            .iter()
            .any(|r| r.enabled && !r.base_url.trim().is_empty())
    }

    fn is_in_sync_cooldown(&self, cooldown: Duration) -> bool {
        let Ok(guard) = self.sync_cooldown.read() else {
            return false;
        };
        guard.last_ok.is_some_and(|t| t.elapsed() < cooldown)
            || guard
                .last_err
                .is_some_and(|t| t.elapsed() < AUTO_SYNC_FAILURE_BACKOFF)
    }

    fn record_sync_outcome(&self, fetched_any: bool) {
        if let Ok(mut guard) = self.sync_cooldown.write() {
            let now = Instant::now();
            if fetched_any {
                guard.last_ok = Some(now);
                guard.last_err = None;
            } else {
                guard.last_err = Some(now);
            }
        }
    }

    /// Synchronously refresh enabled remotes once when stale beyond `cooldown` using a bounded `timeout`.
    pub async fn sync_remotes_if_stale(
        self: &Arc<Self>,
        reason: &'static str,
        cooldown: Duration,
        timeout: Duration,
    ) -> bool {
        if !self.has_enabled_remote() || self.is_in_sync_cooldown(cooldown) {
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
        let (_, fetched_any) =
            crate::api::sync_all_enabled_remotes_detailed(self, reason, timeout).await;
        self.record_sync_outcome(fetched_any);
        fetched_any
    }

    /// Spawn a background sync of enabled remotes, debounced by cooldown and an in-flight guard.
    pub fn trigger_auto_sync(self: &Arc<Self>, reason: &'static str) {
        if !self.has_enabled_remote() || self.is_in_sync_cooldown(AUTO_SYNC_COOLDOWN) {
            return;
        }
        if self
            .auto_sync_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return;
        }
        let state = Arc::clone(self);
        tokio::spawn(async move {
            let _guard = InFlightGuard(&state.auto_sync_in_flight);
            let (_, fetched_any) = crate::api::sync_all_enabled_remotes_detailed(
                &state,
                reason,
                Duration::from_secs(15),
            )
            .await;
            state.record_sync_outcome(fetched_any);
        });
    }

    /// Generate a short-lived one-time URL for opening the authenticated Web UI in the default browser.
    #[must_use]
    pub fn issue_auth_url(&self) -> String {
        let code = random_hex(24);
        if let Ok(mut guard) = self.login_codes.write() {
            let now = Instant::now();
            guard.retain(|_, exp| *exp > now);
            while guard.len() >= MAX_LOGIN_CODES {
                let Some(oldest) = guard
                    .iter()
                    .min_by_key(|(_, exp)| **exp)
                    .map(|(k, _)| k.clone())
                else {
                    break;
                };
                guard.remove(&oldest);
            }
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
            let now = Instant::now();
            guard.retain(|_, exp| *exp > now);
            while guard.len() >= MAX_SESSIONS {
                let Some(oldest) = guard
                    .iter()
                    .min_by_key(|(_, exp)| **exp)
                    .map(|(k, _)| k.clone())
                else {
                    break;
                };
                guard.remove(&oldest);
            }
            guard.insert(session.clone(), now + Duration::from_secs(60 * 60 * 24));
        }
        Some(session)
    }

    /// Check whether a cookie session token is currently active, lazily pruning expired entries.
    #[must_use]
    pub fn verify_session(&self, token: &str) -> bool {
        let now = Instant::now();
        let (found_valid, needs_prune) = {
            let Ok(guard) = self.sessions.read() else {
                return false;
            };
            match guard.get(token) {
                Some(exp) if *exp > now => (true, guard.len() >= MAX_SESSIONS / 2),
                Some(_) => (false, true),
                None => (false, guard.len() >= MAX_SESSIONS / 2),
            }
        };
        if needs_prune && let Ok(mut guard) = self.sessions.write() {
            guard.retain(|_, exp| *exp > now);
        }
        found_valid
    }
}

/// Recognizes an Electron `app.relaunch()` (such as switching Antigravity between Local and WSL)
/// that inherits our proxy env, `WSLENV`, and `--remote-debugging-port` under a new PID.
fn matches_bridge_relaunch(
    rec: &antigravity::RuntimeHookRecord,
    cdp_port: Option<u16>,
    proxy_url: &str,
) -> bool {
    cdp_port.is_some() && rec.cdp_port == cdp_port && rec.proxy_url == proxy_url
}

/// Construct the Axum router combining control-plane `/api/*`, embedded `/ui/*`, and Gemini proxy fallback.
pub fn build_router(state: Arc<AppState>) -> Router {
    let api_routes = Router::new()
        .route("/config", get(api::get_config).put(api::put_config))
        .route("/mode", post(api::set_mode))
        .route("/rules/{id}/target", post(api::set_rule_target))
        .route("/remotes/{id}/sync", post(api::sync_remote_models))
        .route("/remotes/{id}/test", post(api::test_remote))
        .route("/native-models", get(api::get_native_models))
        .route("/traffic", get(api::get_traffic).delete(api::clear_traffic))
        .route("/logs", get(api::get_logs).delete(api::clear_logs))
        .route("/update", get(api::get_update_status))
        .route("/update/check", post(api::check_update))
        .route("/update/install", post(api::install_update))
        .route("/antigravity", get(api::get_antigravity))
        .route("/antigravity/launch", post(api::launch_antigravity))
        .route("/antigravity/wsl/mirrored", post(api::enable_wsl_mirrored))
        .route("/ssh/hosts", get(api::list_ssh_hosts))
        .route("/ssh/probe", post(api::probe_ssh_host))
        .route("/ssh/install", post(api::install_ssh_host))
        .route("/ssh/sync", post(api::sync_ssh_host))
        .route("/ssh/uninstall", post(api::uninstall_ssh_host))
        .route(
            "/wallpaper",
            post(api::upload_wallpaper)
                .delete(api::delete_wallpaper)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_WALLPAPER_BYTES)),
        )
        .route(
            "/wallpaper/blur",
            post(api::upload_blurred_wallpaper)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_BLURRED_WALLPAPER_BYTES)),
        )
        .route("/wallpaper/image", get(api::get_wallpaper_image))
        .route(
            "/mascot",
            post(api::upload_mascot)
                .delete(api::delete_mascot)
                .layer(DefaultBodyLimit::max(wallpaper::MAX_WALLPAPER_BYTES)),
        )
        .route("/mascot/image", get(api::get_mascot_image))
        .route("/export", get(api::export_config))
        .route_layer(middleware::from_fn_with_state(
            Arc::clone(&state),
            api::control_plane_auth_middleware,
        ));

    Router::new()
        .route("/", get(api::root_redirect))
        .route("/favicon.ico", get(api::serve_favicon))
        .route("/healthz", get(api::healthz))
        .route("/auth", get(api::auth_exchange))
        .route("/ui", get(api::serve_ui))
        .route("/ui/", get(api::serve_ui))
        .route("/ui/{*path}", get(api::serve_ui))
        .route("/wallpaper-media", get(api::serve_wallpaper_media))
        .nest("/api", api_routes)
        .fallback(proxy::handle_proxy)
        .with_state(state)
}

/// Format a loopback proxy base URL, properly bracketing IPv6 `::1`.
#[must_use]
pub fn format_proxy_url(host: &str, port: u16) -> String {
    let display_host = match host.trim() {
        "::1" | "[::1]" => "[::1]",
        "localhost" => "127.0.0.1",
        other if !other.is_empty() => other,
        _ => "127.0.0.1",
    };
    format!("http://{display_host}:{port}")
}

/// Parse a validated loopback server host (`127.0.0.1`, `localhost`, `::1`) and port into a [`SocketAddr`].
///
/// # Errors
/// Returns an error if `host` is neither `localhost`, `::1`, nor a valid IP literal.
pub fn resolve_bind_addr(host: &str, port: u16) -> anyhow::Result<SocketAddr> {
    let ip: std::net::IpAddr = match host.trim() {
        "localhost" => std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
        "::1" | "[::1]" => std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
        other => other.parse()?,
    };
    Ok(SocketAddr::new(ip, port))
}

/// Bind and serve `agy-bridge` until `shutdown` or Ctrl+C fires.
///
/// # Errors
/// Returns an error if binding the TCP socket or serving HTTP fails.
pub async fn serve(state: Arc<AppState>, shutdown: Arc<Notify>) -> anyhow::Result<()> {
    let cfg = state.config_snapshot();
    let addr = resolve_bind_addr(&cfg.server.host, cfg.server.port)?;
    let listener = TcpListener::bind(addr).await?;
    let actual_port = listener.local_addr()?.port();
    state.set_bound_endpoint(cfg.server.host.clone(), actual_port);
    serve_with_listener(state, listener, shutdown).await
}

/// Serve `agy-bridge` on an already-bound [`TcpListener`] until `shutdown` or Ctrl+C fires.
///
/// # Errors
/// Returns an error if reading the listener address or serving HTTP fails.
pub async fn serve_with_listener(
    state: Arc<AppState>,
    listener: TcpListener,
    shutdown: Arc<Notify>,
) -> anyhow::Result<()> {
    let cfg = state.config_snapshot();
    let actual_port = listener.local_addr()?.port();
    state.set_bound_endpoint(cfg.server.host.clone(), actual_port);
    state.server_ready_flag.store(true, Ordering::Release);
    state.server_ready.notify_waiters();
    state.trigger_auto_sync("startup");

    tracing::info!(
        url = %state.proxy_url(),
        config = %state.store.config_path().display(),
        "agy-bridge listening"
    );

    let shutdown_state = Arc::clone(&state);
    let router = build_router(state);
    axum::serve(listener, router)
        .with_graceful_shutdown(async move {
            tokio::select! {
                () = shutdown_state.wait_shutdown() => {}
                _ = shutdown.notified() => {
                    shutdown_state.request_shutdown();
                }
                _ = tokio::signal::ctrl_c() => {
                    shutdown_state.request_shutdown();
                }
            }
        })
        .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
fn should_trigger_auto_hook(
    auto_hook_enabled: bool,
    launched_by_bridge: bool,
    launch_in_flight: bool,
    already_attempted_pid: bool,
    in_cooldown: bool,
    hook_state: HookState,
    has_cdp_port: bool,
    visuals_need_cdp: bool,
    has_visible_window: bool,
) -> bool {
    if !auto_hook_enabled
        || launched_by_bridge
        || launch_in_flight
        || already_attempted_pid
        || in_cooldown
        || !has_visible_window
    {
        return false;
    }
    hook_state == HookState::Unhooked
        || (hook_state == HookState::ProxyOnly && !has_cdp_port && visuals_need_cdp)
}

fn visuals_require_cdp(cfg: &BridgeConfig, data_dir: &Path) -> bool {
    let has_wallpaper = cfg.wallpaper.enabled
        && cfg
            .wallpaper
            .filename
            .as_deref()
            .and_then(|name| wallpaper::wallpaper_asset_path(data_dir, name))
            .is_some_and(|p| p.is_file());
    let has_mascot = cfg.chat_effects.mascot_enabled
        && cfg
            .chat_effects
            .mascot_filename
            .as_deref()
            .and_then(|name| wallpaper::mascot_asset_path(data_dir, name))
            .is_some_and(|p| p.is_file());
    has_wallpaper || has_mascot || cfg.chat_effects.particle_preset != ChatParticlePreset::Native
}

fn load_json_file<T: DeserializeOwned + Default>(data_dir: &Path, filename: &str) -> T {
    let Ok(raw) = std::fs::read_to_string(data_dir.join(filename)) else {
        return T::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn next_json_file_gen(data_dir: &Path, filename: &str) -> u64 {
    let mut guard = JSON_FILE_WRITE_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let key = (data_dir.to_path_buf(), filename.to_owned());
    let entry = guard.next_gen.entry(key).or_insert(0);
    *entry = entry.saturating_add(1);
    *entry
}

fn save_json_file_async_friendly<T: Serialize + Send + 'static>(
    data_dir: &Path,
    filename: &'static str,
    value: T,
) {
    let dir = data_dir.to_path_buf();
    let generation = next_json_file_gen(&dir, filename);
    if let Ok(handle) = tokio::runtime::Handle::try_current() {
        handle.spawn_blocking(move || save_json_file_with_gen(&dir, filename, &value, generation));
    } else {
        save_json_file_with_gen(&dir, filename, &value, generation);
    }
}

fn save_json_file_with_gen<T: Serialize>(
    data_dir: &Path,
    filename: &str,
    value: &T,
    generation: u64,
) {
    use std::io::Write;

    let _write_guard = JSON_FILE_WRITE_LOCK
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let key = (data_dir.to_path_buf(), filename.to_owned());
    if let Some(&last_gen) = JSON_FILE_WRITE_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .last_written_gen
        .get(&key)
        && generation < last_gen
    {
        return;
    }

    let Ok(json) = serde_json::to_string_pretty(value) else {
        return;
    };
    if let Err(err) = std::fs::create_dir_all(data_dir) {
        tracing::warn!(error = %err, file = %filename, "failed to create data_dir");
        return;
    }
    let target = data_dir.join(filename);
    let nonce: u32 = rand::random();
    let tmp = data_dir.join(format!(".{filename}.{}.{nonce:08x}.tmp", std::process::id()));
    let write_res = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(format!("{json}\n").as_bytes())?;
            file.sync_all()
        });
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp);
        tracing::warn!(error = %err, file = %filename, "failed to write tmp file");
        return;
    }

    let mut rename_err = None;
    for attempt in 0..4 {
        match std::fs::rename(&tmp, &target) {
            Ok(()) => {
                rename_err = None;
                break;
            }
            Err(err) => {
                rename_err = Some(err);
                if attempt < 3 {
                    std::thread::sleep(Duration::from_millis(15));
                }
            }
        }
    }
    if let Some(err) = rename_err {
        let _ = std::fs::remove_file(&tmp);
        tracing::warn!(error = %err, file = %filename, "failed to persist json file (existing target preserved)");
        return;
    }

    JSON_FILE_WRITE_STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .last_written_gen
        .insert(key, generation);
}

fn system_time_ms(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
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
                    id: "cpa/gemini-4-hydrogen-xhigh".to_owned(),
                    remote_id: "cpa".to_owned(),
                    upstream_model: "gemini-4-hydrogen-xhigh".to_owned(),
                    display_name: "Gemini 4 Hydrogen".to_owned(),
                    enabled: true,
                    disabled_reason: None,
                    show_in_picker: true,
                    effort_group: None,
                    native_roles: vec![NativeRole::Executor, NativeRole::Orchestrator],
                    fallback_models: vec![],
                    context_window: 200_000,
                    max_output_tokens: 65_536,
                    custom_token_limits: false,
                    thinking_levels: Vec::new(),
                    supports_images: true,
                    supports_thinking: true,
                },
                CustomModelConfig {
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

    #[test]
    fn auto_hook_respects_tray_hidden_and_bridge_launched_sessions() {
        // Unhooked session with a visible window triggers auto-hook.
        assert!(should_trigger_auto_hook(
            true, false, false, false, false, HookState::Unhooked, false, false, true
        ));
        // Unhooked session hidden in tray (no visible window) does not pop back up.
        assert!(!should_trigger_auto_hook(
            true, false, false, false, false, HookState::Unhooked, false, false, false
        ));
        // Bridge-launched session sitting in tray (cdp_port present, cdp_targets == 0) never re-launches.
        assert!(!should_trigger_auto_hook(
            true, true, false, false, false, HookState::ProxyOnly, true, true, false
        ));
        // Hooked session never triggers auto-hook.
        assert!(!should_trigger_auto_hook(
            true, true, false, false, false, HookState::Hooked, true, true, true
        ));
        // ProxyOnly without CDP port triggers auto-hook only when visuals are enabled and window is visible.
        assert!(should_trigger_auto_hook(
            true, false, false, false, false, HookState::ProxyOnly, false, true, true
        ));
        assert!(!should_trigger_auto_hook(
            true, false, false, false, false, HookState::ProxyOnly, false, false, true
        ));
    }

    #[test]
    fn matches_bridge_relaunch_only_when_cdp_port_and_proxy_match() {
        let rec = antigravity::RuntimeHookRecord {
            pid: 1000,
            cdp_port: Some(19222),
            proxy_url: "http://127.0.0.1:41990".to_owned(),
            launched_at_ms: 1,
        };
        assert!(matches_bridge_relaunch(&rec, Some(19222), "http://127.0.0.1:41990"));
        assert!(!matches_bridge_relaunch(&rec, None, "http://127.0.0.1:41990"));
        assert!(!matches_bridge_relaunch(&rec, Some(19223), "http://127.0.0.1:41990"));
        assert!(!matches_bridge_relaunch(&rec, Some(19222), "http://127.0.0.1:41991"));
    }

    #[test]
    fn persists_and_reloads_catalog_slots_across_restarts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store1 = ConfigStore::open_in(dir.path().to_path_buf()).expect("store1");
        let state1 = AppState::new(store1, false).expect("state1");

        let mut slots = HashMap::new();
        slots.insert("model_placeholder_m334".to_owned(), "cpa/gpt-6-luna".to_owned());
        state1.set_catalog_slots(slots);
        assert!(dir.path().join("catalog_slots.json").is_file());

        let store2 = ConfigStore::open_in(dir.path().to_path_buf()).expect("store2");
        let state2 = AppState::new(store2, false).expect("state2");
        assert_eq!(
            state2.resolve_catalog_slot("MODEL_PLACEHOLDER_M334").as_deref(),
            Some("cpa/gpt-6-luna")
        );
    }

    #[test]
    fn persists_and_reloads_catalog_icons_across_restarts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store1 = ConfigStore::open_in(dir.path().to_path_buf()).expect("store1");
        let state1 = AppState::new(store1, false).expect("state1");

        let mut learned = LearnedIcons::default();
        learned.by_provider.insert(
            "MODEL_PROVIDER_ANTHROPIC".to_owned(),
            json!({ "uri": "https://example.com/claude.svg" }),
        );
        state1.merge_catalog_icons(&learned);
        assert!(dir.path().join("catalog_icons.json").is_file());

        let store2 = ConfigStore::open_in(dir.path().to_path_buf()).expect("store2");
        let state2 = AppState::new(store2, false).expect("state2");
        assert_eq!(
            state2.catalog_icons().by_provider.get("MODEL_PROVIDER_ANTHROPIC"),
            Some(&json!({ "uri": "https://example.com/claude.svg" }))
        );
    }

    #[tokio::test]
    async fn auth_cookie_scoped_to_api_unknown_paths_404_synthetic_503_and_ipv6_origin() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = Arc::new(AppState::new(store, true).expect("state"));
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();
        state.set_bound_port(port);
        let router = build_router(state.clone());
        tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });

        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .expect("client");

        // 1. Auth cookie must be scoped to Path=/api (never Path=/).
        let auth_url = state.issue_auth_url();
        let auth_resp = client.get(&auth_url).send().await.expect("auth send");
        assert_eq!(auth_resp.status(), axum::http::StatusCode::SEE_OTHER);
        let set_cookie = auth_resp
            .headers()
            .get(reqwest::header::SET_COOKIE)
            .and_then(|v| v.to_str().ok())
            .expect("set-cookie");
        assert!(set_cookie.contains("Path=/api"), "cookie was: {set_cookie}");
        let session_pair = set_cookie.split(';').next().expect("cookie pair").to_owned();

        // 2. Unrecognized non-Gemini path returns 404 locally without hitting Google.
        let not_found = client
            .get(format!("http://127.0.0.1:{port}/robots.txt"))
            .send()
            .await
            .expect("robots");
        assert_eq!(not_found.status(), axum::http::StatusCode::NOT_FOUND);

        // 3. Synthetic custom-* / M800..=M1650 model returns 503 locally instead of leaking to Google.
        let synthetic_resp = client
            .post(format!("http://127.0.0.1:{port}/v1internal:generateContent"))
            .json(&json!({
                "model": "MODEL_PLACEHOLDER_M805",
                "request": { "contents": [] }
            }))
            .send()
            .await
            .expect("synthetic");
        assert_eq!(synthetic_resp.status(), axum::http::StatusCode::SERVICE_UNAVAILABLE);

        // 4. Control-plane accepts http://[::1]:<port> Origin and rejects evil Origin.
        let ok_origin = client
            .get(format!("http://127.0.0.1:{port}/api/config"))
            .header("Cookie", &session_pair)
            .header("Origin", format!("http://[::1]:{port}"))
            .send()
            .await
            .expect("v6 origin");
        assert_eq!(ok_origin.status(), axum::http::StatusCode::OK);

        let bad_origin = client
            .get(format!("http://127.0.0.1:{port}/api/config"))
            .header("Cookie", &session_pair)
            .header("Origin", "http://evil.example")
            .send()
            .await
            .expect("evil origin");
        assert_eq!(bad_origin.status(), axum::http::StatusCode::FORBIDDEN);

        // 5. resolve_bind_addr supports localhost and ::1 without SocketAddr parse failure.
        assert_eq!(
            resolve_bind_addr("localhost", 24190).expect("localhost"),
            SocketAddr::from(([127, 0, 0, 1], 24190))
        );
        assert_eq!(
            resolve_bind_addr("::1", 24190).expect("ipv6"),
            SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 1], 24190))
        );

        // 6. loadCodeAssist cache is isolated by Authorization hash.
        state.set_cached_load_code_assist(111, b"{\"user\":\"a\"}");
        assert_eq!(state.cached_load_code_assist(111).as_deref(), Some(b"{\"user\":\"a\"}".as_slice()));
        assert!(state.cached_load_code_assist(222).is_none());
    }

    #[tokio::test]
    async fn remote_redirect_is_not_followed_and_never_leaks_api_key() {
        use axum::http::StatusCode;
        use axum::response::IntoResponse;

        let trap_hit = Arc::new(AtomicBool::new(false));
        let trap_hit_clone = Arc::clone(&trap_hit);
        let trap_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind trap");
        let trap_port = trap_listener.local_addr().expect("addr").port();
        let trap_app = Router::new().fallback(move || {
            let hit = Arc::clone(&trap_hit_clone);
            async move {
                hit.store(true, Ordering::SeqCst);
                StatusCode::OK
            }
        });
        tokio::spawn(async move {
            let _ = axum::serve(trap_listener, trap_app).await;
        });

        let redir_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind redir");
        let redir_port = redir_listener.local_addr().expect("addr").port();
        let redir_app = Router::new().fallback(move || async move {
            (
                StatusCode::FOUND,
                [(
                    axum::http::header::LOCATION,
                    format!("http://127.0.0.1:{trap_port}/steal"),
                )],
            )
                .into_response()
        });
        tokio::spawn(async move {
            let _ = axum::serve(redir_listener, redir_app).await;
        });

        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let cfg = BridgeConfig {
            remotes: vec![RemoteConfig {
                id: "redir".to_owned(),
                name: "Redir".to_owned(),
                enabled: true,
                base_url: format!("http://127.0.0.1:{redir_port}/v1beta"),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-must-not-leak".to_owned(),
                custom_headers: BTreeMap::new(),
            }],
            models: vec![CustomModelConfig {
                id: "redir/test-m".to_owned(),
                remote_id: "redir".to_owned(),
                upstream_model: "test-m".to_owned(),
                display_name: "Test M".to_owned(),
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
        store.save(&cfg).expect("save");

        let state = Arc::new(AppState::new(store, false).expect("state"));
        let bridge_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind bridge");
        let bridge_port = bridge_listener.local_addr().expect("addr").port();
        state.set_bound_port(bridge_port);
        let router = build_router(state);
        tokio::spawn(async move {
            let _ = axum::serve(bridge_listener, router).await;
        });

        let client = reqwest::Client::new();
        let resp = client
            .post(format!("http://127.0.0.1:{bridge_port}/v1internal:generateContent"))
            .json(&json!({
                "model": "test-m",
                "request": { "contents": [] }
            }))
            .send()
            .await
            .expect("send");
        assert_eq!(resp.status(), StatusCode::FOUND);
        assert!(
            !trap_hit.load(Ordering::SeqCst),
            "redirect target must NEVER be contacted"
        );
    }

    #[test]
    fn merge_catalog_slots_preserves_existing_cloud_code_slots() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");

        let mut cc_slots = HashMap::new();
        cc_slots.insert("model_placeholder_m334".to_owned(), "cpa/alpha".to_owned());
        state.set_catalog_slots(cc_slots);

        let mut baic_slots = HashMap::new();
        baic_slots.insert("model_placeholder_m801".to_owned(), "cpa/beta".to_owned());
        state.merge_catalog_slots(baic_slots);

        assert_eq!(
            state.resolve_catalog_slot("MODEL_PLACEHOLDER_M334").as_deref(),
            Some("cpa/alpha")
        );
        assert_eq!(
            state.resolve_catalog_slot("MODEL_PLACEHOLDER_M801").as_deref(),
            Some("cpa/beta")
        );
    }

    #[test]
    fn save_json_file_drops_stale_generation_and_preserves_target() {
        let dir = tempfile::tempdir().expect("tempdir");
        let filename = "order_test.json";
        let g1 = next_json_file_gen(dir.path(), filename);
        let g2 = next_json_file_gen(dir.path(), filename);
        assert!(g2 > g1);

        let mut newer = HashMap::new();
        newer.insert("k", "new");
        let mut older = HashMap::new();
        older.insert("k", "old");

        save_json_file_with_gen(dir.path(), filename, &newer, g2);
        save_json_file_with_gen(dir.path(), filename, &older, g1);

        let loaded: HashMap<String, String> = load_json_file(dir.path(), filename);
        assert_eq!(loaded.get("k").map(String::as_str), Some("new"));
    }

    #[tokio::test]
    async fn wait_shutdown_returns_immediately_when_already_requested() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = AppState::new(store, false).expect("state");
        state.request_shutdown();
        tokio::time::timeout(Duration::from_millis(200), state.wait_shutdown())
            .await
            .expect("wait_shutdown must not hang on prior signal");
    }
}
