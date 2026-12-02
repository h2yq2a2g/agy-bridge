//! Antigravity Desktop installation detection, 0-patch launcher, and log diagnostics.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;

use serde::Serialize;

use crate::error::{BridgeError, Result};
use crate::logs::RuntimeLog;

/// Detected Antigravity Desktop installation details.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AntigravityStatus {
    pub found: bool,
    pub executable: Option<String>,
    pub resources_dir: Option<String>,
    pub version: Option<String>,
    pub has_asar: bool,
    pub detected_log_route: Option<String>,
    pub proxy_url: String,
}

/// Inspect the local machine for a standalone Antigravity Desktop installation.
#[must_use]
pub fn detect_status(explicit_resources: Option<&str>, proxy_url: &str) -> AntigravityStatus {
    let found_paths = locate_antigravity(explicit_resources);
    let log_route = inspect_ls_log_route();
    match found_paths {
        Some((exe, resources, version)) => AntigravityStatus {
            found: true,
            executable: Some(exe.display().to_string()),
            resources_dir: Some(resources.display().to_string()),
            version,
            has_asar: resources.join("app.asar").is_file(),
            detected_log_route: log_route,
            proxy_url: proxy_url.to_owned(),
        },
        None => AntigravityStatus {
            found: false,
            executable: None,
            resources_dir: None,
            version: None,
            has_asar: false,
            detected_log_route: log_route,
            proxy_url: proxy_url.to_owned(),
        },
    }
}

/// Launch Antigravity Desktop with 0-patch environment variables pointing to `proxy_url`.
///
/// Stops any existing Electron/language-server process from the same installation first so
/// Electron's single-instance lock does not drop the injected `CLOUD_CODE_URL` environment.
///
/// # Errors
/// Returns [`BridgeError::Antigravity`] if the executable cannot be found or spawned.
pub fn launch_with_proxy(explicit_resources: Option<&str>, proxy_url: &str) -> Result<String> {
    launch_with_proxy_with_logs(explicit_resources, proxy_url, None)
}

/// Launch Antigravity Desktop silently (no console window) and stream stdout/stderr into `logs`.
///
/// # Errors
/// Returns [`BridgeError::Antigravity`] if the executable cannot be found or spawned.
pub fn launch_with_proxy_with_logs(
    explicit_resources: Option<&str>,
    proxy_url: &str,
    logs: Option<Arc<RuntimeLog>>,
) -> Result<String> {
    let Some((exe, _, _)) = locate_antigravity(explicit_resources) else {
        return Err(BridgeError::Antigravity(
            "Antigravity Desktop executable not found; set antigravityResources in config".to_owned(),
        ));
    };

    if let Some(install_dir) = exe.parent() {
        stop_existing_desktop_instances(install_dir);
    }

    let mut cmd = Command::new(&exe);
    cmd.env("CLOUD_CODE_URL", proxy_url)
        .env("AICODE_ENDPOINT_URL", proxy_url)
        .env("GOOGLE_GEMINI_BASE_URL", proxy_url)
        .stdin(Stdio::null());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    if logs.is_some() {
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| BridgeError::Antigravity(format!("failed to launch {}: {e}", exe.display())))?;

    if let Some(log_buf) = logs {
        log_buf.push("bridge", "INFO", &format!("launched {} -> {proxy_url}", exe.display()));
        if let Some(stdout) = child.stdout.take() {
            let out_logs = Arc::clone(&log_buf);
            std::thread::spawn(move || {
                let reader = BufReader::new(stdout);
                for line in reader.lines().map_while(std::result::Result::ok) {
                    out_logs.push("antigravity", "OUT", &line);
                }
            });
        }
        if let Some(stderr) = child.stderr.take() {
            let err_logs = log_buf;
            std::thread::spawn(move || {
                let reader = BufReader::new(stderr);
                for line in reader.lines().map_while(std::result::Result::ok) {
                    err_logs.push("antigravity", "WARN", &line);
                }
            });
        }
    }

    Ok(exe.display().to_string())
}

fn stop_existing_desktop_instances(install_dir: &Path) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let dir_str = install_dir.display().to_string().replace('\'', "''");
        let ps_script = format!(
            "$p = '{dir_str}'; Get-CimInstance Win32_Process | Where-Object {{ $_.ExecutablePath -and $_.ExecutablePath.StartsWith($p, [System.StringComparison]::OrdinalIgnoreCase) }} | ForEach-Object {{ Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }}"
        );
        let _ = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps_script])
            .creation_flags(CREATE_NO_WINDOW)
            .status();
        std::thread::sleep(std::time::Duration::from_millis(600));
    }
    #[cfg(not(windows))]
    {
        let _ = install_dir;
    }
}

fn locate_antigravity(explicit_resources: Option<&str>) -> Option<(PathBuf, PathBuf, Option<String>)> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(custom) = explicit_resources
        && !custom.trim().is_empty()
    {
        let p = PathBuf::from(custom.trim());
        candidates.push(p.clone());
        if let Some(parent) = p.parent() {
            candidates.push(parent.to_path_buf());
        }
    }

    #[cfg(windows)]
    {
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            let local_p = PathBuf::from(local);
            candidates.push(local_p.join("Programs").join("Antigravity"));
            candidates.push(local_p.join("Antigravity"));
        }
        if let Ok(pf) = std::env::var("ProgramFiles") {
            candidates.push(PathBuf::from(pf).join("Antigravity"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/Applications/Antigravity.app"));
        if let Ok(home) = std::env::var("HOME") {
            candidates.push(PathBuf::from(home).join("Applications/Antigravity.app"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        candidates.push(PathBuf::from("/opt/antigravity"));
        candidates.push(PathBuf::from("/usr/lib/antigravity"));
    }

    for root in candidates {
        if let Some(found) = probe_install_root(&root) {
            return Some(found);
        }
    }
    None
}

fn probe_install_root(root: &Path) -> Option<(PathBuf, PathBuf, Option<String>)> {
    #[cfg(windows)]
    {
        let exe = root.join("Antigravity.exe");
        let resources = root.join("resources");
        if exe.is_file() && resources.is_dir() {
            let version = fs::read_to_string(root.join("version"))
                .ok()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
            return Some((exe, resources, version));
        }
        None
    }

    #[cfg(target_os = "macos")]
    {
        let exe = root.join("Contents/MacOS/Antigravity");
        let resources = root.join("Contents/Resources");
        if exe.is_file() && resources.is_dir() {
            return Some((exe, resources, None));
        }
        None
    }

    #[cfg(target_os = "linux")]
    {
        let exe = root.join("antigravity");
        let resources = root.join("resources");
        if exe.is_file() && resources.is_dir() {
            return Some((exe, resources, None));
        }
        None
    }
}

fn inspect_ls_log_route() -> Option<String> {
    let log_path = default_ls_log_path()?;
    let raw = fs::read_to_string(log_path).ok()?;
    for line in raw.lines().rev().take(200) {
        if line.contains("CCPA routed this account to AICode")
            || line.contains("UseAICodeMendel routing switch changed: false -> true")
        {
            return Some("aicode".to_owned());
        }
        if line.contains("v1internal:listExperiments") {
            return Some("cloud_code".to_owned());
        }
    }
    None
}

fn default_ls_log_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let appdata = std::env::var("APPDATA").ok()?;
        Some(PathBuf::from(appdata).join("Antigravity/logs/language_server.log"))
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var("HOME").ok()?;
        Some(PathBuf::from(home).join("Library/Logs/Antigravity/language_server.log"))
    }
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var("HOME").ok()?;
        Some(PathBuf::from(home).join(".config/Antigravity/logs/language_server.log"))
    }
}
