//! Auto-updater backed by GitHub Releases (`h2yq2a2g/agy-bridge`).
//!
//! Checks the latest release tag against `CARGO_PKG_VERSION` (with HTTP `ETag` / `If-None-Match`
//! caching so `304 Not Modified` responses do not burn GitHub API rate limits), downloads the
//! Windows Inno Setup installer from a verified GitHub host, verifies its SHA-256 digest against
//! the release's `SHA256SUMS.txt`, waits for active model streams to go idle during automatic
//! background upgrades, and launches a silent in-place upgrade before signaling graceful shutdown.

#[cfg(windows)]
use std::path::{Path, PathBuf};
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
/// Shorter retry when a new release tag just went live before CI finishes uploading the `.exe`.
const PENDING_ASSET_RETRY_INTERVAL: Duration = Duration::from_secs(3 * 60);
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

/// Shared auto-update state manager.
pub struct Updater {
    status: RwLock<UpdateStatus>,
    etag: RwLock<Option<String>>,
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

    /// Query GitHub Releases for the latest version and update cached state.
    pub async fn check_now(&self, http: &reqwest::Client) -> UpdateStatus {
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

    /// Download the Windows installer from GitHub, verify SHA-256 against `SHA256SUMS.txt` when
    /// published, and run a silent upgrade immediately before triggering graceful shutdown.
    ///
    /// Runs inside a detached background task so browser tab reloads or closed HTTP connections
    /// never abort the download or leave the updater stuck in `UpdateState::Downloading`.
    ///
    /// # Errors
    /// Returns a human-readable error string if no installer asset is available, the download URL
    /// fails trust validation, SHA-256 verification fails, or download/spawn fails.
    pub async fn install_latest(
        self: &Arc<Self>,
        http: &reqwest::Client,
        shutdown: Arc<Notify>,
    ) -> std::result::Result<UpdateStatus, String> {
        self.install_latest_internal(http, shutdown, None, false)
            .await
    }

    /// Automatic background silent upgrade for installed Windows builds:
    /// downloads and strictly verifies SHA-256 in the background, waits for active generation
    /// streams to become idle, then runs Inno Setup silently and shuts down for restart.
    #[cfg(windows)]
    async fn auto_install_when_idle(
        self: &Arc<Self>,
        state: &Arc<AppState>,
    ) -> std::result::Result<UpdateStatus, String> {
        self.install_latest_internal(&state.http, state.shutdown_handle(), Some(Arc::clone(state)), true)
            .await
    }

    async fn install_latest_internal(
        self: &Arc<Self>,
        http: &reqwest::Client,
        shutdown: Arc<Notify>,
        idle_state: Option<Arc<AppState>>,
        require_checksum: bool,
    ) -> std::result::Result<UpdateStatus, String> {
        #[cfg(not(windows))]
        {
            let _ = (http, shutdown, idle_state, require_checksum);
            return Err("in-place installer auto-update is supported on Windows; download from GitHub Releases".to_owned());
        }

        #[cfg(windows)]
        {
            let mut snap = self.snapshot();
            if is_busy_state(snap.state) {
                return Err("update already in progress".to_owned());
            }
            if !snap.update_available || snap.download_url.is_none() {
                snap = self.check_now(http).await;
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
            let checksums_url = snap.checksums_url.clone();
            if require_checksum {
                let Some(ref url) = checksums_url else {
                    return Err("release SHA256SUMS.txt not yet published; deferring silent auto-update".to_owned());
                };
                if !is_trusted_github_download(url) {
                    return Err("refused untrusted SHA256SUMS download host".to_owned());
                }
            } else if let Some(ref url) = checksums_url
                && !is_trusted_github_download(url)
            {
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

            let updater = Arc::clone(self);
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

                let installer_name = format!("agy-bridge-setup-{version_tag}.exe");
                let installer_path = std::env::temp_dir().join(&installer_name);
                let _ = cleanup_stale_installers_in(&std::env::temp_dir(), Some(&installer_name));

                let expected_sha256 = match checksums_url.as_deref() {
                    Some(url) => {
                        let target_name = asset_name.as_deref().unwrap_or(&installer_name);
                        match fetch_expected_sha256(url, target_name).await {
                            Ok(Some(hash)) => Some(hash),
                            Ok(None) if require_checksum => {
                                let err = format!("SHA256SUMS.txt does not contain an entry for {target_name}");
                                updater.set_error(&err);
                                reset_guard.disarm();
                                return Err(err);
                            }
                            Ok(None) => None,
                            Err(err) if require_checksum => {
                                updater.set_error(&err);
                                reset_guard.disarm();
                                return Err(err);
                            }
                            Err(err) => {
                                tracing::warn!(error = %err, "could not fetch SHA256SUMS.txt for manual install");
                                None
                            }
                        }
                    }
                    None => None,
                };

                let computed_sha256 = match download_to_file(&download_url, &installer_path).await {
                    Ok(hash) => hash,
                    Err(err) => {
                        updater.set_error(&err);
                        reset_guard.disarm();
                        return Err(err);
                    }
                };

                if let Some(ref expected) = expected_sha256
                    && !computed_sha256.eq_ignore_ascii_case(expected)
                {
                    let _ = tokio::fs::remove_file(&installer_path).await;
                    let err = "installer SHA-256 checksum mismatch; aborted upgrade".to_owned();
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }

                if let Some(ref app_state) = idle_state {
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
                    if !app_state
                        .wait_until_generation_idle(IDLE_QUIET_WINDOW, MAX_IDLE_WAIT)
                        .await
                    {
                        if let Ok(mut guard) = updater.status.write() {
                            guard.state = UpdateState::Available;
                            guard.error = None;
                        }
                        reset_guard.disarm();
                        return Err("deferred background update while chats remain active".to_owned());
                    }
                    if !app_state.config_snapshot().auto_update {
                        if let Ok(mut guard) = updater.status.write() {
                            guard.state = UpdateState::Available;
                            guard.error = None;
                        }
                        reset_guard.disarm();
                        return Err("auto-update was disabled before installation".to_owned());
                    }
                }

                if let Ok(mut guard) = updater.status.write() {
                    guard.state = UpdateState::Installing;
                    guard.error = None;
                }

                let install_dir = current_install_dir_if_inno();
                if let Err(err) = spawn_silent_installer(&installer_path, install_dir.as_deref()) {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }

                reset_guard.disarm();
                tracing::info!(
                    version = %version_tag,
                    installer = %installer_path.display(),
                    sha256_verified = expected_sha256.is_some(),
                    "launched silent installer; shutting down agy-bridge for upgrade"
                );

                tokio::spawn(async move {
                    tokio::time::sleep(Duration::from_millis(450)).await;
                    shutdown.notify_waiters();
                });

                Ok(updater.snapshot())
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
    }

    #[cfg(any(windows, test))]
    fn set_error(&self, err: &str) {
        if let Ok(mut guard) = self.status.write() {
            guard.state = UpdateState::Error;
            guard.error = Some(err.to_owned());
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

/// Remove leftover `agy-bridge-setup-*.exe` installers in `dir` except `keep_filename`.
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
        if !lower.starts_with("agy-bridge-setup-") || !lower.ends_with(".exe") {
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

/// Remove leftover `agy-bridge-setup-*.exe` installers from the system temp directory.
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
        let removed = tokio::task::spawn_blocking(cleanup_stale_installers)
            .await
            .unwrap_or(0);
        if removed > 0 {
            tracing::info!(removed, "cleaned stale agy-bridge installers from temp dir");
        }

        let shutdown = state.shutdown_handle();
        tokio::select! {
            () = shutdown.notified() => return,
            () = tokio::time::sleep(Duration::from_secs(15)) => {}
        }

        #[cfg(windows)]
        let mut failed_version: Option<(String, u8)> = None;

        loop {
            let status = state.updater.check_now(&state.http).await;
            let mut next_sleep = BACKGROUND_CHECK_INTERVAL;

            if status.update_available {
                let latest = status.latest_version.as_deref().unwrap_or("unknown");
                let has_assets = status.download_url.is_some() && status.checksums_url.is_some();
                if !has_assets {
                    tracing::info!(
                        current = %status.current_version,
                        latest,
                        "new agy-bridge release tag detected; waiting for installer assets"
                    );
                    next_sleep = PENDING_ASSET_RETRY_INTERVAL;
                } else {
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
                                Ok(_) => return,
                                Err(err) => {
                                    tracing::warn!(
                                        latest,
                                        error = %err,
                                        "automatic background update did not complete; will retry later"
                                    );
                                    if !err.contains("chats remain active") {
                                        failed_version = Some((latest.to_owned(), attempts + 1));
                                    }
                                }
                            }
                        }
                    }
                }
            } else if let Some(err) = status.error.as_deref() {
                tracing::debug!(error = %err, "background update check skipped");
            }

            tokio::select! {
                () = shutdown.notified() => return,
                () = tokio::time::sleep(next_sleep) => {}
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

#[cfg(windows)]
async fn fetch_expected_sha256(
    checksums_url: &str,
    asset_name: &str,
) -> std::result::Result<Option<String>, String> {
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let gh_client = build_github_download_client()?;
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
/// manifest (supports both `sha256sum` double-space/binary `*` and single-space formats).
#[must_use]
pub fn parse_sha256sums_entry(manifest: &str, target_filename: &str) -> Option<String> {
    let wanted = target_filename.trim();
    if wanted.is_empty() {
        return None;
    }
    for line in manifest.lines() {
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
async fn download_to_file(url: &str, dest: &PathBuf) -> std::result::Result<String, String> {
    const CHUNK_IDLE_TIMEOUT: Duration = Duration::from_secs(25);
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let gh_client = build_github_download_client()?;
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

    let nonce: u32 = rand::random();
    let part_path = dest.with_extension(format!("exe.{}.{nonce:08x}.part", std::process::id()));
    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|e| format!("failed to create installer file: {e}"))?;

    let mut stream = resp.bytes_stream();
    let mut written: u64 = 0;
    let mut magic = Vec::with_capacity(2);
    let mut hasher = Sha256::new();
    loop {
        let next_chunk = tokio::time::timeout(CHUNK_IDLE_TIMEOUT, stream.next())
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
        written += u64::try_from(chunk.len()).unwrap_or(0);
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
        OsString::from("/CURRENTUSER"),
        OsString::from("/CLOSEAPPLICATIONS"),
        OsString::from("/FORCECLOSEAPPLICATIONS"),
    ];
    if let Some(dir) = install_dir {
        let mut dir_arg = OsString::from("/DIR=");
        dir_arg.push(dir.as_os_str());
        args.push(dir_arg);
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

fn select_checksums_asset(assets: &[GitHubAsset]) -> Option<&GitHubAsset> {
    assets.iter().find(|a| {
        let lower = a.name.to_ascii_lowercase();
        lower == "sha256sums.txt" || lower == "sha256sums"
    })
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

/// Validate that a download URL stays on official GitHub release hosts over HTTPS.
#[must_use]
pub fn is_trusted_github_download(raw: &str) -> bool {
    let Ok(parsed) = Url::parse(raw) else {
        return false;
    };
    if parsed.scheme() != "https" {
        return false;
    }
    matches!(
        parsed.host_str(),
        Some(
            "github.com"
                | "objects.githubusercontent.com"
                | "release-assets.githubusercontent.com"
        )
    )
}

/// Compare two semver strings (`0.1.0` vs `v0.2.0`) and return `true` when `latest > current`.
#[must_use]
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let Some((c_core, c_pre)) = parse_semver(current) else {
        return false;
    };
    let Some((l_core, l_pre)) = parse_semver(latest) else {
        return false;
    };
    match l_core.cmp(&c_core) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => c_pre && !l_pre,
    }
}

fn parse_semver(raw: &str) -> Option<((u64, u64, u64), bool)> {
    let trimmed = raw.trim().trim_start_matches(['v', 'V']);
    let without_build = trimmed.split('+').next()?;
    let (core, is_pre) = match without_build.split_once('-') {
        Some((c, _)) => (c, true),
        None => (without_build, false),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    Some(((major, minor, patch), is_pre))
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
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.1.0", "0.1.0-rc.1"));
    }

    #[test]
    fn download_host_validation_blocks_non_github() {
        assert!(is_trusted_github_download(
            "https://github.com/h2yq2a2g/agy-bridge/releases/download/v0.2.0/agy-bridge-setup-v0.2.0.exe"
        ));
        assert!(is_trusted_github_download(
            "https://objects.githubusercontent.com/github-production-release-asset/123"
        ));
        assert!(!is_trusted_github_download(
            "http://github.com/h2yq2a2g/agy-bridge/releases/download/v0.2.0/setup.exe"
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
    fn parses_sha256sums_manifest_entries_case_insensitively() {
        let hash_win = "a1b2c3d4e5f60718293a4b5c6d7e8f90112233445566778899aabbccddeeff00";
        let hash_lin = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";
        let manifest = format!(
            "# comment\n{hash_win}  agy-bridge-setup-v1.0.25.exe\n{hash_lin} *dist/agy-bridge-linux-x86_64\nbadhash  agy-bridge-setup-v1.0.25.exe\n"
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
    fn cleans_stale_setup_installers_while_keeping_target_and_other_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(dir.path().join("agy-bridge-setup-1.0.1.exe"), b"old").expect("write old");
        std::fs::write(dir.path().join("agy-bridge-setup-v1.0.12.exe"), b"keep").expect("write keep");
        std::fs::write(dir.path().join("other-tool.exe"), b"unrelated").expect("write other");

        let removed = cleanup_stale_installers_in(dir.path(), Some("agy-bridge-setup-v1.0.12.exe"));
        assert_eq!(removed, 1);
        assert!(!dir.path().join("agy-bridge-setup-1.0.1.exe").exists());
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
    async fn generation_idle_tracker_blocks_while_stream_guard_is_held() {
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
}
