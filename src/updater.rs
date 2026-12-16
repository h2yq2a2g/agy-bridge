//! Auto-updater backed by GitHub Releases (`h2yq2a2g/agy-bridge`).
//!
//! Checks the latest release tag against `CARGO_PKG_VERSION`, downloads the
//! Windows Inno Setup installer from a verified GitHub host, and launches a
//! silent in-place upgrade before signaling graceful server shutdown.

#[cfg(windows)]
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(windows)]
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use tokio::io::AsyncWriteExt;
use tokio::sync::Notify;
use url::Url;

/// Upstream GitHub repository slug (`owner/repo`).
pub const GITHUB_REPO: &str = "h2yq2a2g/agy-bridge";

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/h2yq2a2g/agy-bridge/releases/latest";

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

/// Shared auto-update state manager.
pub struct Updater {
    status: RwLock<UpdateStatus>,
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
        {
            if let Ok(mut guard) = self.status.write() {
                if matches!(guard.state, UpdateState::Downloading | UpdateState::Installing) {
                    return guard.clone();
                }
                guard.state = UpdateState::Checking;
                guard.error = None;
            }
        }

        let res = fetch_latest_release(http).await;
        let now_ms = now_epoch_ms();

        if let Ok(mut guard) = self.status.write() {
            guard.checked_at_ms = Some(now_ms);
            match res {
                Ok(release) => {
                    let latest = release.tag_name.trim().trim_start_matches(['v', 'V']).to_owned();
                    let available = is_newer_version(&guard.current_version, &latest);
                    let asset = select_windows_installer(&release.assets);
                    guard.latest_version = Some(latest);
                    guard.update_available = available;
                    guard.release_url = Some(release.html_url);
                    guard.release_notes = release
                        .body
                        .map(|b| b.trim().to_owned())
                        .filter(|b| !b.is_empty());
                    guard.asset_name = asset.map(|a| a.name.clone());
                    guard.download_url = asset.map(|a| a.browser_download_url.clone());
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

    /// Download the Windows installer from GitHub and run a silent upgrade, then trigger shutdown.
    ///
    /// Runs the download and installer launch inside a detached background task so browser tab
    /// reloads or closed HTTP connections never abort the download or leave the updater stuck in
    /// `UpdateState::Downloading`.
    ///
    /// # Errors
    /// Returns a human-readable error string if no installer asset is available, the download URL
    /// fails trust validation, or download/spawn fails.
    pub async fn install_latest(
        self: &Arc<Self>,
        http: &reqwest::Client,
        shutdown: Arc<Notify>,
    ) -> std::result::Result<UpdateStatus, String> {
        #[cfg(not(windows))]
        {
            let _ = (http, shutdown);
            return Err("in-place installer auto-update is supported on Windows; download from GitHub Releases".to_owned());
        }

        #[cfg(windows)]
        {
            let mut snap = self.snapshot();
            if matches!(snap.state, UpdateState::Downloading | UpdateState::Installing) {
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

            // Atomically claim the Downloading transition so concurrent clicks cannot race.
            if let Ok(mut guard) = self.status.write() {
                if matches!(guard.state, UpdateState::Downloading | UpdateState::Installing) {
                    return Err("update already in progress".to_owned());
                }
                guard.state = UpdateState::Downloading;
                guard.error = None;
            }

            let updater = Arc::clone(self);
            let http = http.clone();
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

                if let Err(err) = download_to_file(&http, &download_url, &installer_path).await {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }

                if let Ok(mut guard) = updater.status.write() {
                    guard.state = UpdateState::Installing;
                    guard.error = None;
                }

                if let Err(err) = spawn_silent_installer(&installer_path) {
                    updater.set_error(&err);
                    reset_guard.disarm();
                    return Err(err);
                }

                reset_guard.disarm();
                tracing::info!(
                    version = %version_tag,
                    installer = %installer_path.display(),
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

/// Ensures `UpdateState::Downloading` / `Installing` never stays stuck if the task is dropped or panics.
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

/// Spawn periodic non-blocking background update checks (startup + every 6 hours).
pub fn spawn_background_checks(updater: Arc<Updater>, http: reqwest::Client) {
    tokio::spawn(async move {
        let removed = cleanup_stale_installers();
        if removed > 0 {
            tracing::info!(removed, "cleaned stale agy-bridge installers from temp dir");
        }
        tokio::time::sleep(Duration::from_secs(8)).await;
        loop {
            let status = updater.check_now(&http).await;
            if status.update_available {
                tracing::info!(
                    current = %status.current_version,
                    latest = status.latest_version.as_deref().unwrap_or("unknown"),
                    "new agy-bridge release available"
                );
            } else if let Some(err) = status.error.as_deref() {
                tracing::debug!(error = %err, "background update check skipped");
            }
            tokio::time::sleep(Duration::from_secs(6 * 60 * 60)).await;
        }
    });
}

async fn fetch_latest_release(http: &reqwest::Client) -> std::result::Result<GitHubRelease, String> {
    let ua = format!("agy-bridge/{}", env!("CARGO_PKG_VERSION"));
    let resp = http
        .get(LATEST_RELEASE_API)
        .header(reqwest::header::USER_AGENT, ua)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("failed to contact GitHub Releases: {}", e.without_url()))?;

    let status = resp.status();
    if status == reqwest::StatusCode::NOT_FOUND {
        return Err("no GitHub release published yet".to_owned());
    }
    if !status.is_success() {
        return Err(format!("GitHub API returned HTTP {}", status.as_u16()));
    }
    resp.json::<GitHubRelease>()
        .await
        .map_err(|e| format!("invalid GitHub release payload: {e}"))
}

#[cfg(windows)]
async fn download_to_file(
    _http: &reqwest::Client,
    url: &str,
    dest: &PathBuf,
) -> std::result::Result<(), String> {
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
    Ok(())
}

#[cfg(windows)]
fn spawn_silent_installer(installer_path: &PathBuf) -> std::result::Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        Command::new(installer_path)
            .args([
                "/VERYSILENT",
                "/SUPPRESSMSGBOXES",
                "/NORESTART",
                "/CLOSEAPPLICATIONS",
                "/FORCECLOSEAPPLICATIONS",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("failed to start installer: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = installer_path;
        Err("in-place installer auto-update is supported on Windows; download from GitHub Releases".to_owned())
    }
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
    fn installer_selection_prefers_setup_exe() {
        let assets = vec![
            GitHubAsset {
                name: "agy-bridge.exe".to_owned(),
                browser_download_url: "https://github.com/a/b".to_owned(),
            },
            GitHubAsset {
                name: "agy-bridge-setup-v0.2.0.exe".to_owned(),
                browser_download_url: "https://github.com/a/setup".to_owned(),
            },
        ];
        assert_eq!(
            select_windows_installer(&assets).map(|a| a.name.as_str()),
            Some("agy-bridge-setup-v0.2.0.exe")
        );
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
}
