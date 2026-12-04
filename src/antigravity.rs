//! Antigravity Desktop installation detection, 0-patch launcher, and log diagnostics.

use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::{BridgeError, Result};
use crate::logs::RuntimeLog;

static LAUNCH_GENERATION: AtomicU64 = AtomicU64::new(0);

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
    pub proxy_connected: Option<bool>,
    pub cdp_active: bool,
    pub proxy_url: String,
}

/// Bind and immediately release an ephemeral `127.0.0.1` port for loopback CDP injection.
#[must_use]
pub fn reserve_loopback_port() -> Option<u16> {
    TcpListener::bind("127.0.0.1:0")
        .ok()
        .and_then(|l| l.local_addr().ok())
        .map(|a| a.port())
}

/// Inspect the local machine for a standalone Antigravity Desktop installation.
#[must_use]
pub fn detect_status(explicit_resources: Option<&str>, proxy_url: &str) -> AntigravityStatus {
    let found_paths = locate_antigravity(explicit_resources);
    let (log_route, proxy_connected) = inspect_ls_log(proxy_url);
    match found_paths {
        Some((exe, resources, version)) => AntigravityStatus {
            found: true,
            executable: Some(exe.display().to_string()),
            resources_dir: Some(resources.display().to_string()),
            version,
            has_asar: resources.join("app.asar").is_file(),
            detected_log_route: log_route,
            proxy_connected,
            cdp_active: false,
            proxy_url: proxy_url.to_owned(),
        },
        None => AntigravityStatus {
            found: false,
            executable: None,
            resources_dir: None,
            version: None,
            has_asar: false,
            detected_log_route: log_route,
            proxy_connected,
            cdp_active: false,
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
    launch_with_proxy_options(explicit_resources, proxy_url, None, None)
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
    launch_with_proxy_options(explicit_resources, proxy_url, logs, None)
}

/// Launch Antigravity Desktop silently with proxy env vars, optional logs, and optional loopback CDP port.
///
/// # Errors
/// Returns [`BridgeError::Antigravity`] if the executable cannot be found or spawned.
pub fn launch_with_proxy_options(
    explicit_resources: Option<&str>,
    proxy_url: &str,
    logs: Option<Arc<RuntimeLog>>,
    cdp_port: Option<u16>,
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
    if let Some(port) = cdp_port.filter(|&p| p > 0) {
        cmd.arg(format!("--remote-debugging-port={port}"))
            .arg("--remote-debugging-address=127.0.0.1");
    }

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let (mut out_reader, mut err_reader) = if logs.is_some() {
        let out_reader = match open_child_log_pair("stdout") {
            Some((writer, reader)) => {
                cmd.stdout(Stdio::from(writer));
                Some(reader)
            }
            None => {
                cmd.stdout(Stdio::null());
                None
            }
        };
        let err_reader = match open_child_log_pair("stderr") {
            Some((writer, reader)) => {
                cmd.stderr(Stdio::from(writer));
                Some(reader)
            }
            None => {
                cmd.stderr(Stdio::null());
                None
            }
        };
        (out_reader, err_reader)
    } else {
        cmd.stdout(Stdio::null()).stderr(Stdio::null());
        (None, None)
    };

    let mut child = cmd
        .spawn()
        .map_err(|e| BridgeError::Antigravity(format!("failed to launch {}: {e}", exe.display())))?;

    if let Some(log_buf) = logs {
        log_buf.push("bridge", "INFO", &format!("launched {} -> {proxy_url}", exe.display()));
        let generation = LAUNCH_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        if out_reader.is_some() || err_reader.is_some() {
            std::thread::spawn(move || {
                let mut out_pending = Vec::new();
                let mut err_pending = Vec::new();
                loop {
                    if let Some(file) = out_reader.as_mut() {
                        drain_log_file(file, &mut out_pending, &log_buf, "OUT", false);
                    }
                    if let Some(file) = err_reader.as_mut() {
                        drain_log_file(file, &mut err_pending, &log_buf, "WARN", false);
                    }
                    let superseded = LAUNCH_GENERATION.load(Ordering::Acquire) != generation;
                    let exited = matches!(child.try_wait(), Ok(Some(_)));
                    if superseded || exited {
                        if let Some(file) = out_reader.as_mut() {
                            drain_log_file(file, &mut out_pending, &log_buf, "OUT", true);
                        }
                        if let Some(file) = err_reader.as_mut() {
                            drain_log_file(file, &mut err_pending, &log_buf, "WARN", true);
                        }
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
            });
        }
    }

    Ok(exe.display().to_string())
}

fn open_child_log_pair(stream_name: &str) -> Option<(File, File)> {
    let temp_dir = std::env::temp_dir();
    let primary = temp_dir.join(format!("agy-bridge-antigravity-{stream_name}.log"));
    let (chosen_path, write_file) = match OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&primary)
    {
        Ok(file) => (primary, file),
        Err(_) => {
            let nonce = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            let fallback = temp_dir.join(format!("agy-bridge-antigravity-{stream_name}-{nonce}.log"));
            let file = OpenOptions::new()
                .create(true)
                .write(true)
                .truncate(true)
                .open(&fallback)
                .ok()?;
            (fallback, file)
        }
    };
    let read_file = File::open(&chosen_path).ok()?;
    Some((write_file, read_file))
}

fn drain_log_file(
    file: &mut File,
    pending: &mut Vec<u8>,
    logs: &RuntimeLog,
    level: &str,
    flush_partial: bool,
) {
    let mut chunk = [0_u8; 8192];
    loop {
        match file.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                pending.extend_from_slice(&chunk[..n]);
                while let Some(pos) = pending.iter().position(|&b| b == b'\n') {
                    let line = String::from_utf8_lossy(&pending[..pos]);
                    logs.push("antigravity", level, &line);
                    pending.drain(..=pos);
                }
                if pending.len() > 64 * 1024 {
                    let line = String::from_utf8_lossy(pending);
                    logs.push("antigravity", level, &line);
                    pending.clear();
                }
            }
        }
    }
    if flush_partial && !pending.is_empty() {
        let line = String::from_utf8_lossy(pending);
        logs.push("antigravity", level, &line);
        pending.clear();
    }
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

fn inspect_ls_log(proxy_url: &str) -> (Option<String>, Option<bool>) {
    let Some(log_path) = default_ls_log_path() else {
        return (None, None);
    };
    let Ok(raw) = fs::read_to_string(log_path) else {
        return (None, None);
    };
    inspect_ls_log_str(&raw, proxy_url)
}

fn inspect_ls_log_str(raw: &str, proxy_url: &str) -> (Option<String>, Option<bool>) {
    let proxy_base = proxy_url.trim().trim_end_matches('/');
    let alt_proxy_base = if proxy_base.contains("127.0.0.1") {
        Some(proxy_base.replace("127.0.0.1", "localhost"))
    } else if proxy_base.contains("localhost") {
        Some(proxy_base.replace("localhost", "127.0.0.1"))
    } else {
        None
    };

    let mut detected_route: Option<String> = None;
    let mut proxy_connected: Option<bool> = None;

    for line in raw.lines().rev().take(250) {
        if detected_route.is_none() {
            if line.contains("CCPA routed this account to AICode")
                || line.contains("UseAICodeMendel routing switch changed: false -> true")
            {
                detected_route = Some("aicode".to_owned());
            } else if line.contains("v1internal:listExperiments") {
                detected_route = Some("cloud_code".to_owned());
            }
        }
        if proxy_connected.is_none()
            && let Some((_, rest)) = line.split_once("URL: ")
            && let Some(token) = rest.split_whitespace().next()
        {
            if !proxy_base.is_empty()
                && (token.starts_with(proxy_base)
                    || alt_proxy_base
                        .as_deref()
                        .is_some_and(|alt| token.starts_with(alt)))
            {
                proxy_connected = Some(true);
            } else if token.contains("cloudcode-pa.googleapis.com")
                || token.contains("aicode.googleapis.com")
                || token.contains("businessaicode.googleapis.com")
                || token.contains("generativelanguage.googleapis.com")
            {
                proxy_connected = Some(false);
            }
        }
        if detected_route.is_some() && proxy_connected.is_some() {
            break;
        }
    }

    (detected_route, proxy_connected)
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

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn drain_log_file_handles_partial_lines_and_non_utf8() {
        let mut writer = tempfile::NamedTempFile::new().expect("create temp log");
        let mut reader = File::open(writer.path()).expect("open log reader");
        let logs = RuntimeLog::new();
        let mut pending = Vec::new();

        writer
            .write_all(b"hello \xff world\npart1")
            .expect("write first chunk");
        writer.flush().expect("flush first chunk");

        drain_log_file(&mut reader, &mut pending, &logs, "OUT", false);
        let entries = logs.snapshot(Some("antigravity"));
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].message, "hello \u{FFFD} world");

        writer
            .write_all(b"-part2\ntail")
            .expect("write second chunk");
        writer.flush().expect("flush second chunk");

        drain_log_file(&mut reader, &mut pending, &logs, "OUT", false);
        let entries = logs.snapshot(Some("antigravity"));
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[1].message, "part1-part2");

        drain_log_file(&mut reader, &mut pending, &logs, "OUT", true);
        let entries = logs.snapshot(Some("antigravity"));
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[2].message, "tail");
    }

    #[test]
    fn file_backed_stdio_survives_reader_drop() {
        let dir = tempfile::tempdir().expect("create temp dir");
        let log_path = dir.path().join("child.log");
        let mut writer = OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&log_path)
            .expect("open log writer");
        let reader = File::open(&log_path).expect("open log reader");

        writer.write_all(b"before drop\n").expect("write before drop");
        writer.flush().expect("flush before drop");
        drop(reader);

        writer
            .write_all(b"after reader drop\n")
            .expect("write after reader drop");
        assert_eq!(writer.flush().map_err(|e| e.kind()), Ok(()));
    }

    #[test]
    fn inspect_ls_log_detects_connected_and_bypassed_proxy() {
        let connected = "http_helpers.go:816] URL: http://127.0.0.1:24190/v1internal:streamGenerateContent?alt=sse\n";
        assert_eq!(
            inspect_ls_log_str(connected, "http://127.0.0.1:24190"),
            (None, Some(true))
        );

        let bypassed = "I1204 URL: http://127.0.0.1:24190/v1internal:fetchAvailableModels\n\
                        I1204 URL: https://daily-cloudcode-pa.googleapis.com/v1internal:listExperiments\n";
        assert_eq!(
            inspect_ls_log_str(bypassed, "http://127.0.0.1:24190"),
            (Some("cloud_code".to_owned()), Some(false))
        );

        assert_eq!(
            inspect_ls_log_str("unrelated log line", "http://127.0.0.1:24190"),
            (None, None)
        );
    }
}
