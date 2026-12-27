//! Auto-updater backed by GitHub Releases (`h2yq2a2g/agy-bridge`).
//!
//! Checks the latest release tag against `CARGO_PKG_VERSION` (with HTTP `ETag` / `If-None-Match`
//! caching so `304 Not Modified` responses do not burn GitHub API rate limits), downloads the
//! Windows Inno Setup installer from a verified GitHub host, verifies its SHA-256 digest against
//! the release's `SHA256SUMS.txt`, waits for active model streams to go idle during automatic
//! background upgrades (or promotes immediately if the user clicks Update & Restart), and launches
//! a silent in-place upgrade before signaling graceful shutdown.

#[cfg(windows)]
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use sha2::{Digest, Sha256};
#[cfg(windows)]
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use url::Url;

use crate::AppState;

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/h2yq2a2g/agy-bridge/releases/latest";

/// Background polling cadence for new releases (`ETag` makes unchanged checks free on GitHub).
const BACKGROUND_CHECK_INTERVAL: Duration = Duration::from_secs(30 * 60);
/// Shorter retry when a new release tag just went live before CI finishes uploading assets.
const PENDING_ASSET_RETRY_INTERVAL: Duration = Duration::from_secs(3 * 60);
/// Cap rapid 3-minute asset retries per version (5 * 3m = 15m) before falling back to 30m polling.
const MAX_PENDING_ASSET_RETRIES: u8 = 5;
/// Consecutive quiet window with 0 active generation streams before silently restarting to upgrade.
#[cfg(windows)]
const IDLE_QUIET_WINDOW: Duration = Duration::from_secs(15);
/// Maximum time a single background auto-update cycle waits for active streams to finish before
/// deferring to the next cycle.
#[cfg(windows)]
const MAX_IDLE_WAIT: Duration = Duration::from_secs(15 * 60);
/// Maximum automatic background install retries for the same release version before backing off.
#[cfg(windows)]
const MAX_AUTO_ATTEMPTS_PER_VERSION: u8 = 3;
/// Maximum allowed installer download size (100 MiB).
#[cfg(windows)]
const MAX_INSTALLER_BYTES: u64 = 100 * 1024 * 1024;
/// Total wall-clock deadline for downloading an installer.
#[cfg(windows)]
const DOWNLOAD_TOTAL_TIMEOUT: Duration = Duration::from_secs(180);

/// Lifecycle state of the auto-updater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available,
    Downloading,
    WaitingIdle,
    Installing,
    Error,
}

/// Snapshot returned by `GET /api/update` and `POST /api/update/check`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateStatus {
    pub current_version: String,
    pub latest_version: Option<String>,
    pub update_available: bool,
    pub state: UpdateState,
    pub release_url: Option<String>,
    pub release_notes: Option<String>,
    pub asset_name: Option<String>,
    pub download_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checksums_url: Option<String>,
    pub auto_update_eligible: bool,
    pub error: Option<String>,
    pub checked_at_ms: Option<u64>,
}

impl Default for UpdateStatus {
    fn default() -> Self {
        Self {
            current_version: env!("CARGO_PKG_VERSION").to_owned(),
            latest_version: None,
            update_available: false,
            state: UpdateState::Idle,
            release_url: None,
            release_notes: None,
            asset_name: None,
            download_url: None,
            checksums_url: None,
            auto_update_eligible: is_installed_windows_build(),
            error: None,
            checked_at_ms: None,
        }
    }
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

enum FetchReleaseResult {
    NotModified,
    Release {
        release: GitHubRelease,
        etag: Option<String>,
    },
}

#[cfg(windows)]
enum AutoInstallOutcome {
    Installing,
    DeferredBusy,
    DisabledByUser,
}

/// Shared auto-update state manager.
pub struct Updater {
    status: RwLock<UpdateStatus>,
    etag: RwLock<Option<String>>,
    check_in_flight: AtomicBool,
    manual_install_requested: AtomicBool,
    manual_install_notify: Notify,
    config_changed_notify: Notify,
}

impl Default for Updater {
    fn default() -> Self {
        Self::new()
    }
}

impl Updater {
    /// Create a new updater initialized to the compiled package version.
    #[must_use]
    pub fn new() -> Self {
        Self {
            status: RwLock::new(UpdateStatus::default()),
            etag: RwLock::new(None),
            check_in_flight: AtomicBool::new(false),
            manual_install_requested: AtomicBool::new(false),
            manual_install_notify: Notify::new(),
            config_changed_notify: Notify::new(),
        }
    }

    /// Return a cloned snapshot of current update state.
    #[must_use]
    pub fn snapshot(&self) -> UpdateStatus {
        self.status
            .read()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    /// Wake the background updater loop and any `WaitingIdle` watcher when `config.auto_update` changes.
    pub fn notify_config_changed(&self) {
        self.config_changed_notify.notify_waiters();
    }

    /// Query GitHub Releases for the latest version and update cached state.
    pub async fn check_now(&self, http: &reqwest::Client) -> UpdateStatus {
        if self
            .check_in_flight
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return self.snapshot();
        }
        struct CheckFlagGuard<'a>(&'a AtomicBool);
        impl Drop for CheckFlagGuard<'_> {
            fn drop(&mut self) {
                self.0.store(false, Ordering::Release);
            }
        }
        let _check_guard = CheckFlagGuard(&self.check_in_flight);

        let prev_state = {
            let Ok(mut guard) = self.status.write() else {
                return UpdateStatus::default();
            };
            if is_busy_state(guard.state) {
                return guard.clone();
            }
            let prev = guard.state;
            guard.state = UpdateState::Checking;
            guard.error = None;
            prev
        };

        let cached_etag = self.etag.read().ok().and_then(|g| g.clone());
        let res = fetch_latest_release(http, cached_etag.as_deref()).await;
        let now_ms = now_epoch_ms();

        if let Ok(mut guard) = self.status.write() {
            // Re-check busy state so a concurrent `install_latest` transition is never clobbered.
            if is_busy_state(guard.state) {
                return guard.clone();
            }
            guard.checked_at_ms = Some(now_ms);
            match res {
                Ok(FetchReleaseResult::NotModified) => {
                    guard.error = None;
                    guard.state = if guard.update_available {
                        UpdateState::Available
                    } else if guard.latest_version.is_some() {
                        UpdateState::UpToDate
                    } else {
                        prev_state
                    };
                }
                Ok(FetchReleaseResult::Release { release, etag }) => {
                    if let Ok(mut etag_guard) = self.etag.write() {
                        *etag_guard = etag;
                    }
                    let latest = release.tag_name.trim().trim_start_matches(['v', 'V']).to_owned();
                    let available = is_newer_version(&guard.current_version, &latest);
                    let asset = select_windows_installer(&release.assets);
                    let checksums = select_checksums_asset(&release.assets);
                    guard.latest_version = Some(latest);
                    guard.update_available = available;
                    guard.release_url = Some(release.html_url);
                    guard.release_notes = release
                        .body
                        .map(|b| b.trim().to_owned())
                        .filter(|b| !b.is_empty());
                    guard.asset_name = asset.map(|a| a.name.clone());
                    guard.download_url = asset.map(|a| a.browser_download_url.clone());
                    guard.checksums_url = checksums.map(|a| a.browser_download_url.clone());
                    guard.error = None;
                    guard.state = if available {
                        UpdateState::Available
                    } else {
                        UpdateState::UpToDate
                    };
                }
                Err(err) => {
                    guard.state = UpdateState::Error;
                    guard.error = Some(err);
                }
            }
            guard.clone()
        } else {
            UpdateStatus::default()
        }
    }

    /// Download the Windows installer from GitHub, verify SHA-256 against `SHA256SUMS.txt`,
    /// and run a silent upgrade immediately before triggering graceful shutdown.
    ///
    /// If a background auto-update has already downloaded & verified the installer and is currently
    /// in `UpdateState::WaitingIdle`, this promotes it immediately to `UpdateState::Installing`.
    ///
    /// # Errors
    /// Returns a human-readable error string if no installer asset is available, the download URL
    /// fails trust validation, SHA-256 verification fails, or download/spawn fails.
    pub async fn install_latest(
        self: &Arc<Self>,
        state: &Arc<AppState>,
    ) -> std::result::Result<UpdateStatus, String> {
        #[cfg(not(windows))]
        {
            let _ = state;
            return Err("in-place installer auto-update is supported on Windows; download from GitHub Releases".to_owned());
        }

        #[cfg(windows)]
        {
            let snap = self.snapshot();
            if snap.state == UpdateState::WaitingIdle {
                self.manual_install_requested.store(true, Ordering::Release);
                self.manual_install_notify.notify_waiters();
                for _ in 0..20 {
                    let cur = self.snapshot();
                    if cur.state == UpdateState::Installing {
                        return Ok(cur);
                    }
                    if cur.state == UpdateState::Error {
                        return Err(cur
                            .error
                            .unwrap_or_else(|| "staged update installation failed".to_owned()));
                    }
                    if cur.state != UpdateState::WaitingIdle {
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                let cur = self.snapshot();
                if cur.state == UpdateState::Installing || cur.state == UpdateState::WaitingIdle {
                    return Ok(cur);
                }
            }

            match self.install_latest_internal(state, false).await {
                Ok(_) => Ok(self.snapshot()),
                Err(err) => Err(err),
            }
        }
    }

    #[cfg(windows)]
    async fn auto_install_when_idle(
        self: &Arc<Self>,
        state: &Arc<AppState>,
    ) -> std::result::Result<AutoInstallOutcome, String> {
        self.install_latest_internal(state, true).await
    }

    #[cfg(windows)]
    async fn install_latest_internal(
        self: &Arc<Self>,
        state: &Arc<AppState>,
        background_auto: bool,
    ) -> std::result::Result<AutoInstallOutcome, String> {
        let mut snap = self.snapshot();
        if is_busy_state(snap.state) {
            return Err("update already in progress".to_owned());
        }
        if !snap.update_available || snap.download_url.is_none() {
            snap = self.check_now(&state.http).await;
        }
        if !snap.update_available {
            return Err(format!("already up to date (v{})", snap.current_version));
        }
        let Some(download_url) = snap.download_url.clone() else {
            return Err("no Windows installer (.exe) found in the latest GitHub release".to_owned());
        };
        if !is_trusted_github_download(&download_url) {
            return Err("refused untrusted update download host".to_owned());
        }
        let Some(checksums_url) = snap.checksums_url.clone() else {
            return Err(if background_auto {
                "release SHA256SUMS.txt not yet published; deferring silent auto-update".to_owned()
            } else {
                "release SHA256SUMS.txt is missing; refusing unverified installer download"
                    .to_owned()
            });
        };
        if !is_trusted_github_download(&checksums_url) {
            return Err("refused untrusted SHA256SUMS download host".to_owned());
        }

        // Atomically claim the Downloading transition so concurrent clicks or background checks cannot race.
        if let Ok(mut guard) = self.status.write() {
            if is_busy_state(guard.state) {
                return Err("update already in progress".to_owned());
            }
            guard.state = UpdateState::Downloading;
            guard.error = None;
        }
        self.manual_install_requested.store(false, Ordering::Release);

        let updater = Arc::clone(self);
        let app_state = Arc::clone(state);
        let asset_name = snap.asset_name.clone();
        let version_tag = snap
            .latest_version
            .clone()
            .unwrap_or_else(|| "latest".to_owned())
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
            .collect::<String>();

        // Detach download + installer spawn from the HTTP request lifecycle so a page reload
        // cannot cancel the future mid-download.
        let handle = tokio::spawn(async move {
            let mut reset_guard = InstallResetGuard::new(Arc::clone(&updater));

            let private_dir = app_state.data_dir().join("updates");
            let installer_dir = if std::fs::create_dir_all(&private_dir).is_ok() {
                private_dir
            } else {
                std::env::temp_dir()
            };
            let nonce: u64 = rand::random();
            let installer_name = format!("agy-bridge-setup-{version_tag}-{nonce:016x}.exe");
            let installer_path = installer_dir.join(&installer_name);
            let _ = cleanup_stale_installers_in(&installer_dir, Some(&installer_name));

            let gh_client = match build_github_download_client() {
                Ok(c) => c,
                Err(err) => {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
            };

            // Fail closed whenever SHA256SUMS.txt is missing or lacks an entry (both auto and manual).
            let target_name = asset_name.as_deref().unwrap_or(&installer_name);
            let expected_sha256 = match fetch_expected_sha256(&gh_client, &checksums_url, target_name).await {
                Ok(Some(hash)) => hash,
                Ok(None) => {
                    let err = format!(
                        "SHA256SUMS.txt does not contain an entry for {target_name}"
                    );
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
                Err(err) => {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
            };

            let computed_sha256 = match download_to_file(&gh_client, &download_url, &installer_path).await {
                Ok(hash) => hash,
                Err(err) => {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
            };

            if !computed_sha256.eq_ignore_ascii_case(&expected_sha256) {
                let _ = tokio::fs::remove_file(&installer_path).await;
                let err = "installer SHA-256 checksum mismatch; aborted upgrade".to_owned();
                updater.set_error(&err);
                reset_guard.disarm();
                return Err(err);
            }

            if background_auto {
                if let Ok(mut guard) = updater.status.write() {
                    guard.state = UpdateState::WaitingIdle;
                    guard.error = None;
                }
                if !app_state.is_generation_idle(IDLE_QUIET_WINDOW) {
                    tracing::info!(
                        version = %version_tag,
                        active = app_state.active_generation_count(),
                        "update verified and staged; waiting for active chats to finish"
                    );
                }
                let proceed = wait_for_idle_or_override(&updater, &app_state).await;
                match proceed {
                    IdleWaitResult::Proceed => {}
                    IdleWaitResult::DeferredBusy => {
                        let _ = tokio::fs::remove_file(&installer_path).await;
                        if let Ok(mut guard) = updater.status.write() {
                            guard.state = UpdateState::Available;
                            guard.error = None;
                        }
                        reset_guard.disarm();
                        return Ok(AutoInstallOutcome::DeferredBusy);
                    }
                    IdleWaitResult::DisabledByUser => {
                        let _ = tokio::fs::remove_file(&installer_path).await;
                        if let Ok(mut guard) = updater.status.write() {
                            guard.state = UpdateState::Available;
                            guard.error = None;
                        }
                        reset_guard.disarm();
                        return Ok(AutoInstallOutcome::DisabledByUser);
                    }
                }
            }

            if let Ok(mut guard) = updater.status.write() {
                guard.state = UpdateState::Installing;
                guard.error = None;
            }

            // Re-verify SHA-256 while holding a read-only handle that blocks writes/deletes
            // across CreateProcessW to eliminate TOCTOU swapping during WaitingIdle.
            let verify_path = installer_path.clone();
            let verify_expected = expected_sha256.clone();
            let locked_handle = match tokio::task::spawn_blocking(move || {
                open_and_verify_sha256_locked(&verify_path, &verify_expected)
            })
            .await
            {
                Ok(Ok(file)) => file,
                Ok(Err(err)) => {
                    let _ = tokio::fs::remove_file(&installer_path).await;
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
                Err(join_err) => {
                    let _ = tokio::fs::remove_file(&installer_path).await;
                    let err = format!("installer re-verification task failed: {join_err}");
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }
            };

            let install_dir = current_install_dir_if_inno();
            let spawn_res = spawn_silent_installer(&installer_path, install_dir.as_deref());
            drop(locked_handle);
            if let Err(err) = spawn_res {
                let _ = tokio::fs::remove_file(&installer_path).await;
                updater.set_error(&err);
                reset_guard.disarm();
                return Err(err);
            }

            reset_guard.disarm();
            tracing::info!(
                version = %version_tag,
                installer = %installer_path.display(),
                sha256_verified = true,
                "launched silent installer; shutting down agy-bridge for upgrade"
            );

            let shutdown_state = Arc::clone(&app_state);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(450)).await;
                shutdown_state.request_shutdown();
            });

            Ok(AutoInstallOutcome::Installing)
        });

        match handle.await {
            Ok(res) => res,
            Err(err) => {
                let msg = format!("update task aborted: {err}");
                self.set_error(&msg);
                Err(msg)
            }
        }
    }

    #[cfg(any(windows, test))]
    fn set_error(&self, err: &str) {
        if let Ok(mut guard) = self.status.write() {
            guard.state = UpdateState::Error;
            guard.error = Some(err.to_owned());
        }
    }
}

#[cfg(windows)]
enum IdleWaitResult {
    Proceed,
    DeferredBusy,
    DisabledByUser,
}

#[cfg(windows)]
async fn wait_for_idle_or_override(updater: &Updater, state: &AppState) -> IdleWaitResult {
    let deadline = tokio::time::Instant::now() + MAX_IDLE_WAIT;
    loop {
        if updater.manual_install_requested.load(Ordering::Acquire) {
            return IdleWaitResult::Proceed;
        }
        if state.is_shutting_down() {
            return IdleWaitResult::DeferredBusy;
        }
        if !state.config_snapshot().auto_update {
            return IdleWaitResult::DisabledByUser;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return IdleWaitResult::DeferredBusy;
        }
        let remaining = deadline.saturating_duration_since(now);
        let manual_fut = updater.manual_install_notify.notified();
        let cfg_fut = updater.config_changed_notify.notified();
        tokio::pin!(manual_fut);
        tokio::pin!(cfg_fut);
        manual_fut.as_mut().enable();
        cfg_fut.as_mut().enable();
        if updater.manual_install_requested.load(Ordering::Acquire) {
            return IdleWaitResult::Proceed;
        }
        if !state.config_snapshot().auto_update {
            return IdleWaitResult::DisabledByUser;
        }

        tokio::select! {
            biased;
            () = manual_fut => {
                if updater.manual_install_requested.load(Ordering::Acquire) {
                    return IdleWaitResult::Proceed;
                }
            }
            () = cfg_fut => {
                if !state.config_snapshot().auto_update {
                    return IdleWaitResult::DisabledByUser;
                }
            }
            idle = state.wait_until_generation_idle(IDLE_QUIET_WINDOW, remaining) => {
                if idle {
                    return if state.config_snapshot().auto_update || updater.manual_install_requested.load(Ordering::Acquire) {
                        IdleWaitResult::Proceed
                    } else {
                        IdleWaitResult::DisabledByUser
                    };
                }
                return IdleWaitResult::DeferredBusy;
            }
        }
    }
}

const fn is_busy_state(state: UpdateState) -> bool {
    matches!(
        state,
        UpdateState::Downloading | UpdateState::WaitingIdle | UpdateState::Installing
    )
}

/// Return `true` only when running on Windows from an Inno Setup installation directory
/// (detected by an `unins*.exe` uninstaller alongside the current executable).
///
/// Dev builds (`target\debug`, `target\release`) and portable unpacked `.exe` binaries return
/// `false` so automatic background upgrades never clobber a developer workspace or install into
/// a different directory.
#[must_use]
pub fn is_installed_windows_build() -> bool {
    #[cfg(windows)]
    {
        current_install_dir_if_inno().is_some()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn current_install_dir_if_inno() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    if dir_has_inno_uninstaller(dir) {
        Some(dir.to_path_buf())
    } else {
        None
    }
}

#[cfg(any(windows, test))]
fn dir_has_inno_uninstaller(dir: &std::path::Path) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        if !entry.path().is_file() {
            return false;
        }
        entry.file_name().to_str().is_some_and(|name| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with("unins") && lower.ends_with(".exe")
        })
    })
}

/// Ensures `UpdateState::Downloading` / `WaitingIdle` / `Installing` never stays stuck if the
/// task is dropped or panics.
#[cfg(any(windows, test))]
struct InstallResetGuard {
    updater: Arc<Updater>,
    armed: bool,
}

#[cfg(any(windows, test))]
impl InstallResetGuard {
    fn new(updater: Arc<Updater>) -> Self {
        Self {
            updater,
            armed: true,
        }
    }

    fn disarm(&mut self) {
        self.armed = false;
    }
}

#[cfg(any(windows, test))]
impl Drop for InstallResetGuard {
    fn drop(&mut self) {
        if self.armed {
            self.updater
                .set_error("installer download interrupted; please try again");
        }
    }
}

/// Remove leftover `agy-bridge-setup-*.exe` and orphaned `agy-bridge-setup-*.part` files in `dir`
/// except `keep_filename`.
pub fn cleanup_stale_installers_in(dir: &std::path::Path, keep_filename: Option<&str>) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = entry.file_name().to_str().map(ToOwned::to_owned) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let is_setup_artifact = lower.starts_with("agy-bridge-setup-")
            && (lower.ends_with(".exe") || lower.ends_with(".part"));
        if !is_setup_artifact {
            continue;
        }
        if keep_filename.is_some_and(|keep| name.eq_ignore_ascii_case(keep)) {
            continue;
        }
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Remove leftover `agy-bridge-setup-*.exe` and `.part` installers from the system temp directory.
#[cfg(windows)]
#[must_use]
pub fn cleanup_stale_installers() -> usize {
    cleanup_stale_installers_in(&std::env::temp_dir(), None)
}

/// Spawn periodic non-blocking background update checks (startup + every 30 minutes).
///
/// On installed Windows builds (`unins*.exe` present alongside `agy-bridge.exe`) with
/// `config.auto_update == true`, new releases are automatically downloaded, SHA-256 verified,
/// and silently installed once all active model streams are idle.
pub fn spawn_background_checks(state: Arc<AppState>) {
    tokio::spawn(async move {
        #[cfg(windows)]
        {
            let updates_dir = state.data_dir().join("updates");
            let removed = tokio::task::spawn_blocking(move || {
                cleanup_stale_installers() + cleanup_stale_installers_in(&updates_dir, None)
            })
            .await
            .unwrap_or(0);
            if removed > 0 {
                tracing::info!(removed, "cleaned stale agy-bridge installers");
            }
        }

        tokio::select! {
            () = state.wait_shutdown() => return,
            () = tokio::time::sleep(Duration::from_secs(15)) => {}
        }

        #[cfg(windows)]
        let mut failed_version: Option<(String, u8)> = None;
        let mut pending_assets: Option<(String, u8)> = None;

        loop {
            let status = state.updater.check_now(&state.http).await;
            let mut next_sleep = BACKGROUND_CHECK_INTERVAL;

            if status.update_available {
                let latest = status.latest_version.as_deref().unwrap_or("unknown");
                let has_assets = status.download_url.is_some() && status.checksums_url.is_some();
                if !has_assets {
                    let count = match &pending_assets {
                        Some((ver, c)) if ver == latest => *c,
                        _ => 0,
                    };
                    if count == 0 {
                        tracing::info!(
                            current = %status.current_version,
                            latest,
                            "new agy-bridge release tag detected; waiting for installer assets"
                        );
                    } else {
                        tracing::debug!(latest, attempt = count + 1, "still waiting for release assets");
                    }
                    if count < MAX_PENDING_ASSET_RETRIES {
                        pending_assets = Some((latest.to_owned(), count + 1));
                        next_sleep = PENDING_ASSET_RETRY_INTERVAL;
                    }
                } else {
                    pending_assets = None;
                    tracing::info!(
                        current = %status.current_version,
                        latest,
                        "new agy-bridge release available"
                    );

                    #[cfg(windows)]
                    {
                        let auto_enabled = state.config_snapshot().auto_update;
                        let attempts = match &failed_version {
                            Some((ver, count)) if ver == latest => *count,
                            _ => 0,
                        };
                        if auto_enabled
                            && status.auto_update_eligible
                            && attempts < MAX_AUTO_ATTEMPTS_PER_VERSION
                        {
                            tracing::info!(
                                current = %status.current_version,
                                latest,
                                attempt = attempts + 1,
                                "starting automatic background update"
                            );
                            match state.updater.auto_install_when_idle(&state).await {
                                Ok(AutoInstallOutcome::Installing) => return,
                                Ok(AutoInstallOutcome::DeferredBusy) => {
                                    tracing::info!(
                                        latest,
                                        "deferred background update while chats remain active"
                                    );
                                }
                                Ok(AutoInstallOutcome::DisabledByUser) => {
                                    tracing::info!(
                                        latest,
                                        "automatic background update cancelled because auto_update was disabled"
                                    );
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        latest,
                                        error = %err,
                                        "automatic background update failed; will retry later"
                                    );
                                    failed_version = Some((latest.to_owned(), attempts + 1));
                                }
                            }
                        }
                    }
                }
            } else if let Some(err) = status.error.as_deref() {
                tracing::debug!(error = %err, "background update check skipped");
            }

            let sleep_until = tokio::time::Instant::now() + next_sleep;
            loop {
                tokio::select! {
                    biased;
                    () = state.wait_shutdown() => return,
                    () = state.updater.config_changed_notify.notified() => {
                        // Only wake early when the user turns auto_update ON.
                        if state.config_snapshot().auto_update {
                            break;
                        }
                    }
                    () = tokio::time::sleep_until(sleep_until) => break,
                }
            }
        }
    });
}

async fn fetch_latest_release(
    http: &reqwest::Client,
    etag: Option<&str>,
) -> std::result::Result<FetchReleaseResult, String> {
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let mut req = http
        .get(LATEST_RELEASE_API)
        .header(reqwest::header::USER_AGENT, ua)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .timeout(Duration::from_secs(15));
    if let Some(tag) = etag.filter(|s| !s.trim().is_empty()) {
        req = req.header(reqwest::header::IF_NONE_MATCH, tag);
    }
    let resp = req
        .send()
        .await
        .map_err(|e| format!("failed to contact GitHub Releases: {}", e.without_url()))?;

    let status = resp.status();
    if status == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(FetchReleaseResult::NotModified);
    }
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("no GitHub release published yet".to_owned());
    }
    if !status.is_success() {
        return Err(format!("GitHub API returned HTTP {}", status.as_u16()));
    }
    let next_etag = resp
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);
    let release = resp
        .json::<GitHubRelease>()
        .await
        .map_err(|e| format!("invalid GitHub release payload: {e}"))?;
    Ok(FetchReleaseResult::Release {
        release,
        etag: next_etag,
    })
}

pub(crate) async fn fetch_expected_sha256(
    gh_client: &reqwest::Client,
    checksums_url: &str,
    asset_name: &str,
) -> std::result::Result<Option<String>, String> {
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let resp = tokio::time::timeout(
        Duration::from_secs(20),
        gh_client
            .get(checksums_url)
            .header(reqwest::header::USER_AGENT, ua)
            .send(),
    )
    .await
    .map_err(|_| "SHA256SUMS.txt download timed out".to_owned())?
    .map_err(|e| format!("SHA256SUMS.txt download failed: {}", e.without_url()))?;

    if !resp.status().is_success() {
        return Err(format!(
            "SHA256SUMS.txt returned HTTP {}",
            resp.status().as_u16()
        ));
    }
    if !is_trusted_github_download(resp.url().as_str()) {
        return Err("SHA256SUMS.txt redirect pointed to untrusted host".to_owned());
    }
    let bytes = tokio::time::timeout(
        Duration::from_secs(15),
        crate::proxy::read_bounded_bytes(resp, 256 * 1024),
    )
    .await
    .map_err(|_| "SHA256SUMS.txt body read timed out".to_owned())??;
    let text = String::from_utf8(bytes)
        .map_err(|_| "SHA256SUMS.txt is not valid UTF-8".to_owned())?;
    Ok(parse_sha256sums_entry(&text, asset_name))
}

/// Extract the 64-hex-character SHA-256 digest matching `target_filename` from a `SHA256SUMS.txt`
/// manifest (supports UTF-8 BOM, `sha256sum` double-space/binary `*`, and single-space formats).
#[must_use]
pub fn parse_sha256sums_entry(manifest: &str, target_filename: &str) -> Option<String> {
    let wanted = target_filename.trim();
    if wanted.is_empty() {
        return None;
    }
    let clean_manifest = manifest.strip_prefix('\u{FEFF}').unwrap_or(manifest);
    for line in clean_manifest.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let mut parts = trimmed.split_whitespace();
        let Some(hash) = parts.next() else {
            continue;
        };
        let Some(raw_name) = parts.next() else {
            continue;
        };
        if hash.len() != 64 || !hash.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        let clean_name = raw_name
            .trim_start_matches('*')
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(raw_name);
        if clean_name.eq_ignore_ascii_case(wanted) {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

#[cfg(windows)]
async fn download_to_file(
    gh_client: &reqwest::Client,
    url: &str,
    dest: &Path,
) -> std::result::Result<String, String> {
    const CHUNK_IDLE_TIMEOUT: Duration = Duration::from_secs(25);
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let resp = tokio::time::timeout(
        Duration::from_secs(30),
        gh_client
            .get(url)
            .header(reqwest::header::USER_AGENT, ua)
            .send(),
    )
    .await
    .map_err(|_| "installer download connection timed out".to_owned())?
    .map_err(|e| format!("installer download failed: {}", e.without_url()))?;

    if !resp.status().is_success() {
        return Err(format!("installer download returned HTTP {}", resp.status().as_u16()));
    }
    if !is_trusted_github_download(resp.url().as_str()) {
        return Err("installer redirect pointed to untrusted host".to_owned());
    }
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_INSTALLER_BYTES)
    {
        return Err("installer download exceeds 100 MiB size limit; aborted".to_owned());
    }

    let nonce: u32 = rand::random();
    let part_path = dest.with_extension(format!("exe.{}.{nonce:08x}.part", std::process::id()));
    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("failed to create installer file: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut written: u64 = 0;
    let mut magic = Vec::with_capacity(2);
    let mut hasher = Sha256::new();
    let deadline = tokio::time::Instant::now() + DOWNLOAD_TOTAL_TIMEOUT;
    loop {
        let now = tokio::time::Instant::now();
        if now >= deadline {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err("installer download exceeded 180s deadline; please retry".to_owned());
        }
        let wait_dur = CHUNK_IDLE_TIMEOUT.min(deadline.saturating_duration_since(now));
        let next_chunk = tokio::time::timeout(wait_dur, stream.next())
            .await
            .map_err(|_| "installer download stalled (timed out); please retry".to_owned());
        let chunk = match next_chunk {
            Ok(Some(Ok(bytes))) => bytes,
            Ok(Some(Err(e))) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(format!("installer stream failed: {e}"));
            }
            Ok(None) => break,
            Err(err) => {
                drop(file);
                let _ = tokio::fs::remove_file(&part_path).await;
                return Err(err);
            }
        };
        let chunk_len = u64::try_from(chunk.len()).unwrap_or(u64::MAX);
        if written.saturating_add(chunk_len) > MAX_INSTALLER_BYTES {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err("installer download exceeds 100 MiB size limit; aborted".to_owned());
        }
        if magic.len() < 2 {
            let need = 2 - magic.len();
            magic.extend_from_slice(&chunk[..chunk.len().min(need)]);
        }
        hasher.update(&chunk);
        if let Err(e) = file.write_all(&chunk).await {
            drop(file);
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("failed writing installer: {e}"));
        }
        written += chunk_len;
    }
    if let Err(e) = file.flush().await {
        drop(file);
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(format!("failed flushing installer: {e}"));
    }
    drop(file);

    if written < 64 * 1024 || magic.as_slice() != b"MZ" {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err("downloaded installer is incomplete or invalid; aborted".to_owned());
    }

    if tokio::fs::rename(&part_path, dest).await.is_err() {
        let _ = tokio::fs::remove_file(dest).await;
        if let Err(e) = tokio::fs::rename(&part_path, dest).await {
            let _ = tokio::fs::remove_file(&part_path).await;
            return Err(format!("failed finalizing installer file: {e}"));
        }
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(windows)]
fn open_and_verify_sha256_locked(
    path: &Path,
    expected_hex: &str,
) -> std::result::Result<std::fs::File, String> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 0x0000_0001;
    let mut file = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(path)
        .map_err(|e| format!("failed to reopen installer for SHA-256 verification: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buf = [0_u8; 64 * 1024];
    loop {
        let read = file
            .read(&mut buf)
            .map_err(|e| format!("failed reading installer for SHA-256 verification: {e}"))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    let actual_hex = hex::encode(hasher.finalize());
    if !actual_hex.eq_ignore_ascii_case(expected_hex) {
        return Err("installer SHA-256 checksum mismatch prior to launch; aborted upgrade".to_owned());
    }
    Ok(file)
}

#[cfg(windows)]
fn normalize_inno_dir_arg(dir: &Path) -> Option<String> {
    let raw = dir.to_str()?;
    let stripped = raw.strip_prefix(r"\\?\").unwrap_or(raw);
    let cleaned = if stripped.len() > 3 {
        stripped.trim_end_matches(['\\', '/'])
    } else {
        stripped
    };
    if cleaned.is_empty() {
        None
    } else {
        Some(format!("/DIR={cleaned}"))
    }
}

#[cfg(windows)]
fn spawn_silent_installer(
    installer_path: &Path,
    install_dir: Option<&Path>,
) -> std::result::Result<(), String> {
    use std::ffi::OsString;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    let mut args: Vec<OsString> = vec![
        OsString::from("/VERYSILENT"),
        OsString::from("/SP-"),
        OsString::from("/SUPPRESSMSGBOXES"),
        OsString::from("/NORESTART"),
        OsString::from("/CLOSEAPPLICATIONS"),
        OsString::from("/FORCECLOSEAPPLICATIONS"),
    ];
    if let Some(dir) = install_dir
        && let Some(dir_arg) = normalize_inno_dir_arg(dir)
    {
        args.push(OsString::from(dir_arg));
    }

    Command::new(installer_path)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
        .map_err(|e| format!("failed to start installer: {e}"))?;
    Ok(())
}

fn select_windows_installer(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets
        .iter()
        .find(|a| {
            let lower = a.name.to_ascii_lowercase();
            lower.ends_with(".exe") && (lower.contains("setup") || lower.contains("installer"))
        })
        .or_else(|| {
            assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".exe"))
        })
}

pub(crate) fn is_checksums_filename(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower == "sha256sums.txt" || lower == "sha256sums"
}

fn select_checksums_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets.iter().find(|a| is_checksums_filename(&a.name))
}

/// Build a dedicated HTTP client for GitHub Release downloads that enforces
/// [`is_trusted_github_download`] on every redirect hop.
///
/// # Errors
/// Returns an error string if the TLS/HTTP client fails to initialize.
pub fn build_github_download_client() -> std::result::Result<reqwest::Client, String> {
    let policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 5 {
            attempt.error("too many redirects")
        } else if is_trusted_github_download(attempt.url().as_str()) {
            attempt.follow()
        } else {
            attempt.error("refused redirect to untrusted host")
        }
    });
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .tcp_keepalive(Duration::from_secs(30))
        .redirect(policy)
        .build()
        .map_err(|e| format!("github download client init failed: {e}"))
}

/// Validate that a download URL stays on official GitHub release hosts over HTTPS,
/// with empty userinfo and repository scoping on `github.com`.
#[must_use]
pub fn is_trusted_github_download(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" || !parsed.username().is_empty() || parsed.password().is_some() {
        return false;
    }
    match parsed.host_str() {
        Some("github.com") => parsed.path().starts_with("/h2yq2a2g/agy-bridge/"),
        Some("objects.githubusercontent.com" | "release-assets.githubusercontent.com") => true,
        _ => false,
    }
}

/// Compare two semver strings (`0.1.0` vs `v0.2.0`) and return `true` when `latest > current`.
///
/// Prerelease targets never beat or silently supersede a stable release (e.g. `1.0.32` -> `1.1.0-rc.1`
/// returns `false`, and `1.1.0` -> `1.1.0-rc.1` returns `false`).
#[must_use]
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let Some(curr) = parse_semver(current) else {
        return false;
    };
    let Some(next) = parse_semver(latest) else {
        return false;
    };
    if curr.pre.is_none() && next.pre.is_some() {
        return false;
    }
    match (next.major, next.minor, next.patch).cmp(&(curr.major, curr.minor, curr.patch)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (&curr.pre, &next.pre) {
            (Some(_), None) => true,
            (Some(c_ids), Some(l_ids)) => compare_prerelease(l_ids, c_ids) == std::cmp::Ordering::Greater,
            (None, None) | (None, Some(_)) => false,
        },
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Option<Vec<PreId>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum PreId {
    Num(u64),
    Str(String),
}

fn compare_prerelease(a: &[PreId], b: &[PreId]) -> std::cmp::Ordering {
    for (x, y) in a.iter().zip(b.iter()) {
        let ord = match (x, y) {
            (PreId::Num(nx), PreId::Num(ny)) => nx.cmp(ny),
            (PreId::Num(_), PreId::Str(_)) => std::cmp::Ordering::Less,
            (PreId::Str(_), PreId::Num(_)) => std::cmp::Ordering::Greater,
            (PreId::Str(sx), PreId::Str(sy)) => sx.cmp(sy),
        };
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let without_build = match trimmed.split_once('+') {
        Some((rest, build)) if !build.is_empty() => rest,
        Some(_) => return None,
        None => trimmed,
    };
    let (core, pre) = match without_build.split_once('-') {
        Some((c, pre_raw)) => {
            if pre_raw.is_empty() {
                return None;
            }
            let mut ids = Vec::new();
            for part in pre_raw.split('.') {
                if part.is_empty()
                    || !part
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
                {
                    return None;
                }
                if part.bytes().all(|b| b.is_ascii_digit()) {
                    ids.push(PreId::Num(part.parse::<u64>().ok()?));
                } else {
                    ids.push(PreId::Str(part.to_owned()));
                }
            }
            (c, Some(ids))
        }
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre,
    })
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_tags_and_prereleases() {
        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.0", "0.2.0"));
        assert!(is_newer_version("0.1.0-beta.1", "0.1.0"));
        assert!(is_newer_version("1.1.0-alpha.1", "1.1.0-beta.1"));
        assert!(is_newer_version("1.1.0-beta.2", "1.1.0-beta.10"));
        assert!(is_newer_version("1.1.0-beta.1", "1.1.0-rc.1"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0-rc.1"));
        assert!(!is_newer_version("1.0.32", "1.1.0-rc.1"));
        assert!(!is_newer_version("1.1.0-beta.2", "1.1.0-beta.1"));
        assert!(!is_newer_version("1.0.32", "1.0.33.1"));
        assert!(!is_newer_version("1.0.32", "1.0.33-"));
        assert!(!is_newer_version("1.0.32", "1.0.33+"));
        assert!(is_newer_version("1.0.32", "1.0.33+build.1"));
    }

    #[test]
    fn download_host_validation_blocks_non_github() {
        assert!(is_trusted_github_download(
            "https://github.com/h2yq2a2g/agy-bridge/releases/download/v0.2.0/agy-bridge-setup-v0.2.0.exe"
        ));
        assert!(is_trusted_github_download(
            "https://objects.githubusercontent.com/github-production-release-asset/123"
        ));
        assert!(is_trusted_github_download(
            "https://release-assets.githubusercontent.com/asset/123"
        ));
        assert!(!is_trusted_github_download(
            "http://github.com/h2yq2a2g/agy-bridge/releases/download/v0.2.0/setup.exe"
        ));
        assert!(!is_trusted_github_download(
            "https://user:pass@github.com/h2yq2a2g/agy-bridge/releases/download/v0.2.0/setup.exe"
        ));
        assert!(!is_trusted_github_download(
            "https://user@objects.githubusercontent.com/asset/123"
        ));
        assert!(!is_trusted_github_download(
            "https://github.com/other/repo/releases/download/v0.2.0/setup.exe"
        ));
        assert!(!is_trusted_github_download(
            "https://github.com/h2yq2a2g/agy-bridge/../../other/repo/releases/download/v0.2.0/setup.exe"
        ));
        assert!(!is_trusted_github_download("https://evil.example/setup.exe"));
    }

    #[test]
    fn installer_selection_prefers_setup_exe_and_finds_sha256sums() {
        let assets = vec![
            GitHubAsset {
                name: "agy-bridge.exe".to_owned(),
                browser_download_url: "https://github.com/a/b".to_owned(),
            },
            GitHubAsset {
                name: "agy-bridge-setup-v0.2.0.exe".to_owned(),
                browser_download_url: "https://github.com/a/setup".to_owned(),
            },
            GitHubAsset {
                name: "SHA256SUMS.txt".to_owned(),
                browser_download_url: "https://github.com/a/SHA256SUMS.txt".to_owned(),
            },
        ];
        assert_eq!(
            select_windows_installer(&assets).map(|a| a.name.as_str()),
            Some("agy-bridge-setup-v0.2.0.exe")
        );
        assert_eq!(
            select_checksums_asset(&assets).map(|a| a.name.as_str()),
            Some("SHA256SUMS.txt")
        );
    }

    #[test]
    fn parses_sha256sums_manifest_entries_case_insensitively_with_bom() {
        let hash_win = "a1b2c3d4e5f60718293a4b5c6d7e8f90112233445566778899aabbccddeeff00";
        let hash_lin = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let manifest = format!(
            "\u{FEFF}{hash_win}  agy-bridge-setup-v1.0.25.exe\n# comment\n{hash_lin} *dist/agy-bridge-linux-x86_64\nbadhash  agy-bridge-setup-v1.0.25.exe\n"
        );
        assert_eq!(
            parse_sha256sums_entry(&manifest, "AGY-BRIDGE-SETUP-V1.0.25.EXE").as_deref(),
            Some(hash_win)
        );
        assert_eq!(
            parse_sha256sums_entry(&manifest, "agy-bridge-linux-x86_64").as_deref(),
            Some(hash_lin)
        );
        assert_eq!(parse_sha256sums_entry(&manifest, "missing.exe"), None);
    }

    #[test]
    fn detects_inno_setup_installed_directory_only_when_uninstaller_exists() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("agy-bridge.exe"), b"bin").expect("write exe");
        assert!(!dir_has_inno_uninstaller(dir.path()));

        std::fs::write(dir.path().join("unins000.exe"), b"unins").expect("write unins");
        assert!(dir_has_inno_uninstaller(dir.path()));
    }

    #[test]
    fn cleans_stale_setup_installers_and_part_files_while_keeping_target_and_other_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("agy-bridge-setup-1.0.1.exe"), b"old").expect("write old");
        std::fs::write(dir.path().join("agy-bridge-setup-1.0.2.exe.123.abcd.part"), b"part").expect("write part");
        std::fs::write(dir.path().join("agy-bridge-setup-v1.0.12.exe"), b"keep").expect("write keep");
        std::fs::write(dir.path().join("other-tool.exe"), b"unrelated").expect("write other");

        let removed = cleanup_stale_installers_in(dir.path(), Some("agy-bridge-setup-v1.0.12.exe"));
        assert_eq!(removed, 2);
        assert!(!dir.path().join("agy-bridge-setup-1.0.1.exe").exists());
        assert!(!dir.path().join("agy-bridge-setup-1.0.2.exe.123.abcd.part").exists());
        assert!(dir.path().join("agy-bridge-setup-v1.0.12.exe").exists());
        assert!(dir.path().join("other-tool.exe").exists());
    }

    #[test]
    fn install_reset_guard_clears_stuck_downloading_state_on_drop() {
        let updater = Arc::new(Updater::new());
        if let Ok(mut g) = updater.status.write() {
            g.state = UpdateState::Downloading;
        }
        {
            let _guard = InstallResetGuard::new(Arc::clone(&updater));
        }
        let snap = updater.snapshot();
        assert_eq!(snap.state, UpdateState::Error);
        assert!(snap.error.is_some());

        // Disarmed guard leaves the current state untouched.
        if let Ok(mut g) = updater.status.write() {
            g.state = UpdateState::Installing;
            g.error = None;
        }
        {
            let mut guard = InstallResetGuard::new(Arc::clone(&updater));
            guard.disarm();
        }
        assert_eq!(updater.snapshot().state, UpdateState::Installing);
    }

    #[tokio::test]
    async fn generation_idle_tracker_blocks_while_stream_guard_is_held_and_avoids_lost_wakeup() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = Arc::new(AppState::new(store, false).expect("state"));

        // Fresh server with no activity is immediately idle.
        assert_eq!(state.active_generation_count(), 0);
        assert!(state.is_generation_idle(Duration::from_millis(20)));

        let guard = state.begin_generation();
        assert_eq!(state.active_generation_count(), 1);
        assert!(!state.is_generation_idle(Duration::from_millis(20)));

        let waiter_state = Arc::clone(&state);
        let waiter = tokio::spawn(async move {
            waiter_state
                .wait_until_generation_idle(Duration::from_millis(60), Duration::from_secs(2))
                .await
        });

        tokio::time::sleep(Duration::from_millis(40)).await;
        drop(guard);

        assert!(waiter.await.expect("waiter join"));
        assert_eq!(state.active_generation_count(), 0);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn waiting_idle_promotes_on_manual_override_and_cancels_when_auto_update_disabled() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = Arc::new(AppState::new(store, false).expect("state"));
        let _active = state.begin_generation();

        // 1. Disabling auto_update cancels wait immediately.
        let updater = Arc::new(Updater::new());
        let w_updater = Arc::clone(&updater);
        let w_state = Arc::clone(&state);
        let h1 = tokio::spawn(async move { wait_for_idle_or_override(&w_updater, &w_state).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        state
            .mutate_config(|cfg| {
                cfg.auto_update = false;
                Ok((true, ()))
            })
            .expect("disable auto_update");
        updater.notify_config_changed();
        assert!(matches!(h1.await.expect("join"), IdleWaitResult::DisabledByUser));

        // 2. Manual install override promotes immediately even while chats are active.
        state
            .mutate_config(|cfg| {
                cfg.auto_update = true;
                Ok((true, ()))
            })
            .expect("enable auto_update");
        let w_updater2 = Arc::clone(&updater);
        let w_state2 = Arc::clone(&state);
        let h2 = tokio::spawn(async move { wait_for_idle_or_override(&w_updater2, &w_state2).await });
        tokio::time::sleep(Duration::from_millis(30)).await;
        updater.manual_install_requested.store(true, Ordering::Release);
        updater.manual_install_notify.notify_waiters();
        assert!(matches!(h2.await.expect("join"), IdleWaitResult::Proceed));
    }

    #[cfg(windows)]
    #[test]
    fn open_and_verify_sha256_locked_rejects_tampered_file_and_accepts_match() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("agy-bridge-setup-test.exe");
        let payload = b"hello world";
        std::fs::write(&path, payload).expect("write payload");
        let expected = hex::encode(Sha256::digest(payload));

        let locked = open_and_verify_sha256_locked(&path, &expected).expect("matching sha256");
        // Another writer must not be able to overwrite while the read-only lock handle is held.
        assert!(std::fs::OpenOptions::new().write(true).open(&path).is_err());
        drop(locked);

        assert!(open_and_verify_sha256_locked(&path, &"0".repeat(64)).is_err());
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn manual_install_fails_closed_when_checksums_manifest_is_missing() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = crate::config::ConfigStore::open_in(dir.path().to_path_buf()).expect("store");
        let state = Arc::new(AppState::new(store, false).expect("state"));
        if let Ok(mut guard) = state.updater.status.write() {
            guard.update_available = true;
            guard.latest_version = Some("9.9.9".to_owned());
            guard.download_url = Some(
                "https://github.com/h2yq2a2g/agy-bridge/releases/download/v9.9.9/agy-bridge-setup-v9.9.9.exe"
                    .to_owned(),
            );
            guard.checksums_url = None;
            guard.state = UpdateState::Available;
        }
        let err = state
            .updater
            .install_latest(&state)
            .await
            .expect_err("must reject missing SHA256SUMS.txt");
        assert!(err.contains("SHA256SUMS.txt"));
        assert_eq!(state.updater.snapshot().state, UpdateState::Available);
    }
}
