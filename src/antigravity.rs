//! Antigravity Desktop installation detection, 0-patch launcher, and log diagnostics.

use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::Read;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::error::{BridgeError, Result};
use crate::logs::RuntimeLog;

static LAUNCH_GENERATION: AtomicU64 = AtomicU64::new(0);
const RUNTIME_HOOK_FILE: &str = "runtime_hook.json";
const WSL_PROXY_ENV_ENTRIES: [&str; 5] = [
    "CLOUD_CODE_URL/u",
    "AICODE_ENDPOINT_URL/u",
    "BAICODE_MANAGEMENT_ENDPOINT_URL/u",
    "BAICODE_PREDICTION_ENDPOINT_URL/u",
    "GOOGLE_GEMINI_BASE_URL/u",
];

/// Windows Subsystem for Linux (WSL2) integration and `mirrored` networking status.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WslStatus {
    /// Whether `wsl.exe` is available on this Windows host.
    pub available: bool,
    /// Active WSL distro persisted in Antigravity's `wsl_state.json`, when connected to WSL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_distro: Option<String>,
    /// Whether `%USERPROFILE%\.wslconfig` configures `networkingMode=mirrored` under `[wsl2]`.
    pub mirrored_enabled: bool,
    /// Path to `%USERPROFILE%\.wslconfig` on Windows.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wslconfig_path: Option<String>,
}

/// Outcome of enabling `networkingMode=mirrored` in `%USERPROFILE%\.wslconfig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WslMirroredResult {
    pub path: String,
    pub already_enabled: bool,
    pub wsl_shutdown_ran: bool,
}

/// Live bridge attachment state for the running Antigravity Desktop session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookState {
    #[default]
    Off,
    Hooked,
    ProxyOnly,
    Unhooked,
    Hooking,
}

/// Process details returned when launching Antigravity Desktop.
#[derive(Debug, Clone)]
pub struct LaunchResult {
    pub executable: String,
    pub pid: u32,
}

/// Persisted hook metadata so an `agy-bridge` restart can re-attach to a running Antigravity.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeHookRecord {
    pub pid: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cdp_port: Option<u16>,
    pub proxy_url: String,
    pub launched_at_ms: u64,
}

/// Latest Antigravity process and hook status maintained by the background monitor.
#[derive(Debug, Clone, Default)]
pub struct LiveMonitorSnapshot {
    pub running: bool,
    pub pid: Option<u32>,
    pub hook_state: HookState,
    pub proxy_connected: Option<bool>,
    pub detected_log_route: Option<String>,
    pub cdp_port: Option<u16>,
    pub cdp_active: bool,
    pub cdp_targets: usize,
}

/// Detected Antigravity Desktop installation details and live hook telemetry.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AntigravityStatus {
    pub found: bool,
    pub executable: Option<String>,
    pub resources_dir: Option<String>,
    pub version: Option<String>,
    pub has_asar: bool,
    pub running: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub hook_state: HookState,
    pub detected_log_route: Option<String>,
    pub proxy_connected: Option<bool>,
    pub cdp_active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cdp_port: Option<u16>,
    pub cdp_targets: usize,
    pub auto_hook: bool,
    pub proxy_url: String,
    pub wsl: WslStatus,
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
    detect_status_inner(explicit_resources, proxy_url, true)
}

/// Inspect the local machine while skipping `language_server.log` parsing (for callers that
/// already overlay live monitor status).
#[must_use]
pub fn detect_status_without_log(
    explicit_resources: Option<&str>,
    proxy_url: &str,
) -> AntigravityStatus {
    detect_status_inner(explicit_resources, proxy_url, false)
}

fn detect_status_inner(
    explicit_resources: Option<&str>,
    proxy_url: &str,
    read_log: bool,
) -> AntigravityStatus {
    let found_paths = locate_antigravity(explicit_resources);
    let (log_route, proxy_connected) = if read_log {
        inspect_ls_log(proxy_url)
    } else {
        (None, None)
    };
    let wsl = detect_wsl_status();
    match found_paths {
        Some((exe, resources, version)) => AntigravityStatus {
            found: true,
            executable: Some(exe.display().to_string()),
            resources_dir: Some(resources.display().to_string()),
            version,
            has_asar: resources.join("app.asar").is_file(),
            running: false,
            pid: None,
            hook_state: HookState::Off,
            detected_log_route: log_route,
            proxy_connected,
            cdp_active: false,
            cdp_port: None,
            cdp_targets: 0,
            auto_hook: true,
            proxy_url: proxy_url.to_owned(),
            wsl,
        },
        None => AntigravityStatus {
            found: false,
            executable: None,
            resources_dir: None,
            version: None,
            has_asar: false,
            running: false,
            pid: None,
            hook_state: HookState::Off,
            detected_log_route: log_route,
            proxy_connected,
            cdp_active: false,
            cdp_port: None,
            cdp_targets: 0,
            auto_hook: true,
            proxy_url: proxy_url.to_owned(),
            wsl,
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
    launch_with_proxy_detailed(explicit_resources, proxy_url, None, None, false, true)
        .map(|r| r.executable)
}

/// Persist the latest bridge launch PID & CDP port so restarts can seamlessly re-attach.
pub fn save_runtime_hook(data_dir: &Path, record: &RuntimeHookRecord) {
    let Ok(json) = serde_json::to_string_pretty(record) else {
        return;
    };
    let _ = fs::create_dir_all(data_dir);
    let target = data_dir.join(RUNTIME_HOOK_FILE);
    let nonce: u32 = rand::random();
    let tmp = data_dir.join(format!(
        ".{RUNTIME_HOOK_FILE}.{}.{nonce:08x}.tmp",
        std::process::id()
    ));
    if fs::write(&tmp, format!("{json}\n")).is_ok() && fs::rename(&tmp, &target).is_err() {
        let _ = fs::remove_file(&target);
        if fs::rename(&tmp, &target).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
}

/// Load persisted launch PID & CDP port metadata if available.
#[must_use]
pub fn load_runtime_hook(data_dir: &Path) -> Option<RuntimeHookRecord> {
    let raw = fs::read_to_string(data_dir.join(RUNTIME_HOOK_FILE)).ok()?;
    serde_json::from_str(&raw).ok()
}

/// Choose the root Electron `Antigravity.exe` PID from `(pid, parent_pid)` tuples.
#[must_use]
pub fn select_main_antigravity_pid(agy_procs: &[(u32, u32)], ls_parents: &HashSet<u32>) -> Option<u32> {
    if agy_procs.is_empty() {
        return None;
    }
    let agy_pids: HashSet<u32> = agy_procs.iter().map(|&(pid, _)| pid).collect();
    if let Some(&(pid, _)) = agy_procs
        .iter()
        .find(|&&(pid, ppid)| !agy_pids.contains(&ppid) && ls_parents.contains(&pid))
    {
        return Some(pid);
    }
    let agy_parents: HashSet<u32> = agy_procs.iter().map(|&(_, ppid)| ppid).collect();
    if let Some(&(pid, _)) = agy_procs
        .iter()
        .find(|&&(pid, ppid)| !agy_pids.contains(&ppid) && agy_parents.contains(&pid))
    {
        return Some(pid);
    }
    agy_procs
        .iter()
        .copied()
        .filter(|&(_, ppid)| !agy_pids.contains(&ppid))
        .map(|(pid, _)| pid)
        .min()
        .or_else(|| agy_procs.iter().map(|&(pid, _)| pid).min())
}

#[cfg(windows)]
fn utf16_eq_ignore_ascii_case(wide: &[u16], ascii: &str) -> bool {
    let bytes = ascii.as_bytes();
    wide.len() == bytes.len()
        && wide.iter().zip(bytes.iter()).all(|(&w, &b)| {
            u8::try_from(w).is_ok_and(|wb| wb.eq_ignore_ascii_case(&b))
        })
}

/// Detect whether Antigravity Desktop is currently running and return its main Electron PID.
#[must_use]
pub fn find_running_antigravity_pid() -> Option<u32> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
            TH32CS_SNAPPROCESS,
        };

        #[expect(
            unsafe_code,
            reason = "Win32 ToolHelp process snapshot enumerates running Antigravity.exe without spawning shell processes"
        )]
        // SAFETY: Snapshot handle is checked against INVALID_HANDLE_VALUE, PROCESSENTRY32W.dwSize is initialized before FFI calls, and handle is closed cleanly.
        let (agy_procs, ls_parents) = unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap.is_null() {
                return None;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            #[allow(clippy::cast_possible_truncation)]
            {
                entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            }
            let mut agy: Vec<(u32, u32)> = Vec::new();
            let mut ls: HashSet<u32> = HashSet::new();
            if Process32FirstW(snap, &raw mut entry) != 0 {
                loop {
                    let end = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let exe_slice = &entry.szExeFile[..end];
                    if utf16_eq_ignore_ascii_case(exe_slice, "antigravity.exe") {
                        agy.push((entry.th32ProcessID, entry.th32ParentProcessID));
                    } else if utf16_eq_ignore_ascii_case(exe_slice, "language_server.exe")
                        || utf16_eq_ignore_ascii_case(exe_slice, "wsl.exe")
                    {
                        ls.insert(entry.th32ParentProcessID);
                    }
                    if Process32NextW(snap, &raw mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snap);
            (agy, ls)
        };
        select_main_antigravity_pid(&agy_procs, &ls_parents)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Return `true` when `pid` owns at least one visible top-level window (i.e. not hidden in tray).
#[must_use]
pub fn process_has_visible_window(pid: u32) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{BOOL, HWND, LPARAM};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowThreadProcessId, IsWindowVisible,
        };

        struct WindowSearch {
            target_pid: u32,
            found: bool,
        }

        #[expect(
            unsafe_code,
            reason = "Win32 EnumWindows checks whether the target Antigravity PID owns a visible window"
        )]
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            // SAFETY: lparam points to a live WindowSearch initialized by process_has_visible_window for the synchronous EnumWindows call.
            let state = unsafe { &mut *(lparam as *mut WindowSearch) };
            // SAFETY: hwnd is a valid window handle supplied by EnumWindows.
            if unsafe { IsWindowVisible(hwnd) } != 0 {
                let mut win_pid = 0_u32;
                // SAFETY: win_pid is a valid stack u32 pointer for GetWindowThreadProcessId.
                unsafe {
                    GetWindowThreadProcessId(hwnd, &raw mut win_pid);
                }
                if win_pid == state.target_pid {
                    state.found = true;
                    return 0;
                }
            }
            1
        }

        let mut search = WindowSearch {
            target_pid: pid,
            found: false,
        };
        #[expect(
            unsafe_code,
            reason = "Win32 EnumWindows iterates top-level windows synchronously without allocating"
        )]
        // SAFETY: enum_cb has matching calling convention and search stays alive on stack for the entire EnumWindows call.
        unsafe {
            EnumWindows(Some(enum_cb), (&raw mut search) as LPARAM);
        }
        search.found
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        true
    }
}

/// Extract `--remote-debugging-port=<N>` from a process command line if present.
#[must_use]
pub fn parse_cdp_port_from_cmdline(cmdline: &str) -> Option<u16> {
    let needle = "--remote-debugging-port=";
    let (_, rest) = cmdline.split_once(needle)?;
    let digits: String = rest
        .trim_start_matches(['"', '\''])
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse::<u16>().ok().filter(|&p| p > 0)
}

/// Perform a one-shot command-line inspection for `pid` to recover its loopback CDP port.
#[must_use]
pub fn inspect_process_cdp_port(pid: u32) -> Option<u16> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let ps = format!(
            "(Get-CimInstance Win32_Process -Filter 'ProcessId={pid}').CommandLine"
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        parse_cdp_port_from_cmdline(&stdout)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}

/// Launch Antigravity Desktop silently and return both executable path and child PID.
///
/// # Errors
/// Returns [`BridgeError::Antigravity`] if the executable cannot be found or spawned.
pub fn launch_with_proxy_detailed(
    explicit_resources: Option<&str>,
    proxy_url: &str,
    logs: Option<Arc<RuntimeLog>>,
    cdp_port: Option<u16>,
    hook_aicode_endpoint: bool,
    hook_baicode_prediction_endpoint: bool,
) -> Result<LaunchResult> {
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
        .env("BAICODE_MANAGEMENT_ENDPOINT_URL", proxy_url)
        .env("GOOGLE_GEMINI_BASE_URL", proxy_url)
        .stdin(Stdio::null());
    if hook_aicode_endpoint {
        cmd.env("AICODE_ENDPOINT_URL", proxy_url);
    } else {
        // Ensure a stale parent-shell AICODE_ENDPOINT_URL does not break gRPC-TLS Voice Dictation.
        cmd.env_remove("AICODE_ENDPOINT_URL");
    }
    if hook_baicode_prediction_endpoint {
        cmd.env("BAICODE_PREDICTION_ENDPOINT_URL", proxy_url);
    } else {
        cmd.env_remove("BAICODE_PREDICTION_ENDPOINT_URL");
    }
    #[cfg(windows)]
    {
        // Forward bridge proxy env vars across the Windows -> WSL boundary;
        // Antigravity appends its own entries to WSLENV without overwriting ours.
        let existing_wslenv = std::env::vars()
            .find(|(k, _)| k.eq_ignore_ascii_case("WSLENV"))
            .map(|(_, v)| v);
        cmd.env(
            "WSLENV",
            build_wslenv_value_with_flags(
                existing_wslenv.as_deref(),
                hook_aicode_endpoint,
                hook_baicode_prediction_endpoint,
            ),
        );
    }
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
    let child_pid = child.id();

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

    Ok(LaunchResult {
        executable: exe.display().to_string(),
        pid: child_pid,
    })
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
        const PS_SCRIPT: &str = "$p = $env:AGY_TARGET_DIR; if ($p) { Get-CimInstance Win32_Process | Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($p, [System.StringComparison]::OrdinalIgnoreCase) } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue } }";
        let _ = Command::new("powershell")
            .env("AGY_TARGET_DIR", install_dir)
            .args(["-NoProfile", "-NonInteractive", "-Command", PS_SCRIPT])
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

struct LsLogCache {
    path: PathBuf,
    len: u64,
    modified: Option<SystemTime>,
    proxy_url: String,
    result: (Option<String>, Option<bool>),
}

static LS_LOG_CACHE: std::sync::Mutex<Option<LsLogCache>> = std::sync::Mutex::new(None);

fn inspect_ls_log(proxy_url: &str) -> (Option<String>, Option<bool>) {
    inspect_ls_log_since(proxy_url, None)
}

/// Inspect the tail (up to 256 KiB) of Antigravity's `language_server.log`,
/// returning `(None, None)` if the file predates `min_mtime`.
/// Caches the parsed result by `(path, len, mtime, proxy_url)` to avoid redundant 256 KiB reads.
#[must_use]
pub fn inspect_ls_log_since(
    proxy_url: &str,
    min_mtime: Option<SystemTime>,
) -> (Option<String>, Option<bool>) {
    use std::io::{Seek, SeekFrom};
    const TAIL_BYTES: u64 = 256 * 1024;

    let Some(log_path) = default_ls_log_path() else {
        return (None, None);
    };
    let Ok(meta) = fs::metadata(&log_path) else {
        return (None, None);
    };
    let modified = meta.modified().ok();
    if let Some(since) = min_mtime
        && let Some(mtime) = modified
        && mtime < since
    {
        return (None, None);
    }
    let len = meta.len();
    if let Ok(guard) = LS_LOG_CACHE.lock()
        && let Some(cached) = guard.as_ref()
        && cached.path == log_path
        && cached.len == len
        && cached.modified == modified
        && cached.proxy_url == proxy_url
    {
        return cached.result.clone();
    }

    let Ok(mut file) = File::open(&log_path) else {
        return (None, None);
    };
    let start = len.saturating_sub(TAIL_BYTES);
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return (None, None);
    }
    let mut buf = Vec::with_capacity(usize::try_from(len.min(TAIL_BYTES)).unwrap_or(64 * 1024));
    if file.take(TAIL_BYTES).read_to_end(&mut buf).is_err() {
        return (None, None);
    }
    let raw = String::from_utf8_lossy(&buf);
    let result = inspect_ls_log_str(&raw, proxy_url);
    if let Ok(mut guard) = LS_LOG_CACHE.lock() {
        *guard = Some(LsLogCache {
            path: log_path,
            len,
            modified,
            proxy_url: proxy_url.to_owned(),
            result: result.clone(),
        });
    }
    result
}

fn matches_proxy_url_prefix(candidate: &str, base: &str) -> bool {
    if base.is_empty() {
        return false;
    }
    let Some(rest) = candidate.strip_prefix(base) else {
        return false;
    };
    rest.is_empty() || rest.starts_with('/') || rest.starts_with('?') || rest.starts_with('#')
}

fn inspect_ls_log_str(raw: &str, proxy_url: &str) -> (Option<String>, Option<bool>) {
    let proxy_base = proxy_url.trim().trim_end_matches('/');
    let alt_proxy_base = if proxy_base.contains("127.0.0.1") {
        Some(proxy_base.replace("127.0.0.1", "localhost"))
    } else if proxy_base.contains("[::1]") {
        Some(proxy_base.replace("[::1]", "localhost"))
    } else if proxy_base.contains("localhost") {
        Some(proxy_base.replace("localhost", "127.0.0.1"))
    } else {
        None
    };

    let mut detected_route: Option<String> = None;
    let mut proxy_connected: Option<bool> = None;

    for line in raw.lines().rev().take(3000) {
        if detected_route.is_none() {
            if line.contains("CCPA routed this account to AICode")
                || line.contains("UseAICodeMendel routing switch changed: false -> true")
            {
                detected_route = Some("aicode".to_owned());
            } else if line.contains("v1internal:listExperiments") {
                detected_route = Some("cloud_code".to_owned());
            }
        }
        if proxy_connected.is_none() {
            let candidate = line
                .split_once("URL: ")
                .and_then(|(_, rest)| rest.split_whitespace().next())
                .or_else(|| {
                    line.split_once("UpdateEndpointURL called with CLOUD_CODE_URL: ")
                        .and_then(|(_, rest)| rest.trim().trim_matches('"').split_whitespace().next())
                });
            if let Some(token) = candidate {
                let clean = token.trim_matches(['"', '\'']);
                if matches_proxy_url_prefix(clean, proxy_base)
                    || alt_proxy_base
                        .as_deref()
                        .is_some_and(|alt| matches_proxy_url_prefix(clean, alt))
                {
                    proxy_connected = Some(true);
                } else if clean.contains("cloudcode-pa.googleapis.com")
                    || clean.contains("aicode.googleapis.com")
                    || clean.contains("businessaicode.googleapis.com")
                    || clean.contains("generativelanguage.googleapis.com")
                {
                    proxy_connected = Some(false);
                }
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

/// Build a `WSLENV` string preserving existing entries while ensuring bridge proxy vars use `/u`.
#[must_use]
pub fn build_wslenv_value(existing: Option<&str>) -> String {
    build_wslenv_value_with_flags(existing, true, true)
}

/// Build a `WSLENV` string, optionally omitting `AICODE_ENDPOINT_URL/u` when AICode hooking is disabled.
#[must_use]
pub fn build_wslenv_value_with_aicode(existing: Option<&str>, include_aicode: bool) -> String {
    build_wslenv_value_with_flags(existing, include_aicode, true)
}

/// Build a `WSLENV` string, optionally omitting `AICODE_ENDPOINT_URL/u` and/or
/// `BAICODE_PREDICTION_ENDPOINT_URL/u` when gRPC-TLS Voice Dictation endpoints are left direct.
#[must_use]
pub fn build_wslenv_value_with_flags(
    existing: Option<&str>,
    include_aicode: bool,
    include_baicode_prediction: bool,
) -> String {
    let required_entries: Vec<&str> = WSL_PROXY_ENV_ENTRIES
        .iter()
        .copied()
        .filter(|entry| {
            (include_aicode || *entry != "AICODE_ENDPOINT_URL/u")
                && (include_baicode_prediction || *entry != "BAICODE_PREDICTION_ENDPOINT_URL/u")
        })
        .collect();
    let required_names: Vec<&str> = required_entries
        .iter()
        .map(|entry| entry.split('/').next().unwrap_or(entry))
        .collect();
    let mut entries: Vec<String> = Vec::new();
    if let Some(raw) = existing {
        for part in raw.trim().trim_end_matches(':').split(':') {
            let trimmed = part.trim();
            if trimmed.is_empty() {
                continue;
            }
            let var_name = trimmed.split('/').next().unwrap_or(trimmed);
            if required_names
                .iter()
                .any(|req| req.eq_ignore_ascii_case(var_name))
            {
                continue;
            }
            // Also drop stale forwarded entries for disabled proxy overrides so WSL matches Windows.
            if (!include_aicode && var_name.eq_ignore_ascii_case("AICODE_ENDPOINT_URL"))
                || (!include_baicode_prediction
                    && var_name.eq_ignore_ascii_case("BAICODE_PREDICTION_ENDPOINT_URL"))
            {
                continue;
            }
            if !entries.iter().any(|e| {
                e.split('/')
                    .next()
                    .unwrap_or(e)
                    .eq_ignore_ascii_case(var_name)
            }) {
                entries.push(trimmed.to_owned());
            }
        }
    }
    for required in required_entries {
        entries.push(required.to_owned());
    }
    entries.join(":")
}

/// Inspect Windows Subsystem for Linux (WSL2) availability, active Antigravity distro, and mirrored mode.
#[must_use]
pub fn detect_wsl_status() -> WslStatus {
    #[cfg(windows)]
    {
        let wsl_exe = default_wsl_exe_path();
        let available = wsl_exe.is_file();
        let active_distro = default_wsl_state_path()
            .and_then(|p| fs::read_to_string(p).ok())
            .and_then(|raw| parse_wsl_state_distro(&raw));
        let wslconfig = default_wslconfig_path();
        let mirrored_enabled = wslconfig
            .as_deref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| decode_wslconfig_bytes(&bytes))
            .is_some_and(|raw| is_wsl_mirrored_configured(&raw));
        WslStatus {
            available,
            active_distro,
            mirrored_enabled,
            wslconfig_path: wslconfig.map(|p| p.display().to_string()),
        }
    }
    #[cfg(not(windows))]
    {
        WslStatus::default()
    }
}

/// Enable `networkingMode=mirrored` under `[wsl2]` in `%USERPROFILE%\.wslconfig` and optionally run `wsl --shutdown`.
///
/// # Errors
/// Returns [`BridgeError::Antigravity`] on non-Windows hosts or when `.wslconfig` cannot be read or written.
pub fn enable_wsl_mirrored(shutdown_wsl: bool) -> Result<WslMirroredResult> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        use std::time::Instant;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;

        let Some(cfg_path) = default_wslconfig_path() else {
            return Err(BridgeError::Antigravity(
                "cannot resolve USERPROFILE for .wslconfig".to_owned(),
            ));
        };

        let existing = if cfg_path.exists() {
            let bytes = fs::read(&cfg_path).map_err(|e| {
                BridgeError::Antigravity(format!("failed to read {}: {e}", cfg_path.display()))
            })?;
            decode_wslconfig_bytes(&bytes).ok_or_else(|| {
                BridgeError::Antigravity(format!(
                    "{} is not valid UTF-8/UTF-16 text",
                    cfg_path.display()
                ))
            })?
        } else {
            String::new()
        };

        let already_enabled = is_wsl_mirrored_configured(&existing);
        if !already_enabled {
            let updated = upsert_wsl_mirrored_config(&existing);
            let nonce: u32 = rand::random();
            let tmp_name = format!(".wslconfig.{}.{nonce:08x}.tmp", std::process::id());
            let tmp_path = cfg_path
                .parent()
                .map_or_else(|| PathBuf::from(&tmp_name), |p| p.join(&tmp_name));
            fs::write(&tmp_path, updated.as_bytes()).map_err(|e| {
                BridgeError::Antigravity(format!("failed to write {}: {e}", tmp_path.display()))
            })?;
            if fs::rename(&tmp_path, &cfg_path).is_err() {
                // On Windows rename fails when target exists; overwrite directly without deleting first.
                let write_res = fs::write(&cfg_path, updated.as_bytes());
                let _ = fs::remove_file(&tmp_path);
                write_res.map_err(|e| {
                    BridgeError::Antigravity(format!(
                        "failed to update {}: {e}",
                        cfg_path.display()
                    ))
                })?;
            }
        }

        let mut wsl_shutdown_ran = false;
        let wsl_exe = default_wsl_exe_path();
        if !already_enabled
            && shutdown_wsl
            && wsl_exe.is_file()
            && let Ok(mut child) = Command::new(&wsl_exe)
                .arg("--shutdown")
                .creation_flags(CREATE_NO_WINDOW)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
        {
            let deadline = Instant::now() + Duration::from_secs(15);
            loop {
                match child.try_wait() {
                    Ok(Some(status)) => {
                        wsl_shutdown_ran = status.success();
                        break;
                    }
                    Ok(None) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    _ => {
                        let _ = child.kill();
                        let _ = child.wait();
                        break;
                    }
                }
            }
        }

        Ok(WslMirroredResult {
            path: cfg_path.display().to_string(),
            already_enabled,
            wsl_shutdown_ran,
        })
    }
    #[cfg(not(windows))]
    {
        let _ = shutdown_wsl;
        Err(BridgeError::Antigravity(
            "WSL mirrored networking is only supported on Windows".to_owned(),
        ))
    }
}

#[cfg(windows)]
fn default_wsl_exe_path() -> PathBuf {
    let sys_root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".to_owned());
    PathBuf::from(sys_root).join("System32").join("wsl.exe")
}

#[cfg(windows)]
fn default_wsl_state_path() -> Option<PathBuf> {
    let appdata = std::env::var("APPDATA").ok()?;
    Some(PathBuf::from(appdata).join("Antigravity/wsl_state.json"))
}

#[cfg(windows)]
fn default_wslconfig_path() -> Option<PathBuf> {
    let profile = std::env::var("USERPROFILE").ok()?;
    Some(PathBuf::from(profile).join(".wslconfig"))
}

/// Extract the active WSL distro name from Antigravity's `wsl_state.json`.
#[must_use]
pub fn parse_wsl_state_distro(raw: &str) -> Option<String> {
    let val: serde_json::Value = serde_json::from_str(raw).ok()?;
    let distro = val.get("distro")?.as_str()?.trim();
    if distro.is_empty() {
        None
    } else {
        Some(distro.to_owned())
    }
}

/// Decode `.wslconfig` bytes supporting UTF-8 (with optional BOM) and UTF-16LE (with BOM).
#[must_use]
pub fn decode_wslconfig_bytes(bytes: &[u8]) -> Option<String> {
    if let Some(rest) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return std::str::from_utf8(rest).ok().map(ToOwned::to_owned);
    }
    if let Some(rest) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let (pairs, rem) = rest.as_chunks::<2>();
        if !rem.is_empty() {
            return None;
        }
        let units: Vec<u16> = pairs.iter().map(|&c| u16::from_le_bytes(c)).collect();
        return String::from_utf16(&units).ok();
    }
    std::str::from_utf8(bytes).ok().map(ToOwned::to_owned)
}

fn parse_ini_section(trimmed: &str) -> Option<&str> {
    let without_comment = trimmed.split(['#', ';']).next().unwrap_or("").trim();
    without_comment
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .map(str::trim)
}

/// Return `true` when `.wslconfig` sets `networkingMode=mirrored` inside `[wsl2]`.
#[must_use]
pub fn is_wsl_mirrored_configured(raw: &str) -> bool {
    let mut in_wsl2 = false;
    let mut mirrored = false;
    for line in raw.trim_start_matches('\u{FEFF}').lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(section) = parse_ini_section(trimmed) {
            in_wsl2 = section.eq_ignore_ascii_case("wsl2");
            continue;
        }
        if in_wsl2
            && let Some((k, v)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("networkingMode")
        {
            let value = v.split(['#', ';']).next().unwrap_or("").trim();
            mirrored = value.eq_ignore_ascii_case("mirrored");
        }
    }
    mirrored
}

/// Insert or update `networkingMode=mirrored` under `[wsl2]` while preserving all other settings and comments.
#[must_use]
pub fn upsert_wsl_mirrored_config(raw: &str) -> String {
    let clean = raw.trim_start_matches('\u{FEFF}');
    let newline = if clean.contains("\r\n") || cfg!(windows) {
        "\r\n"
    } else {
        "\n"
    };
    if clean.trim().is_empty() {
        return format!("[wsl2]{newline}networkingMode=mirrored{newline}");
    }

    let mut lines: Vec<String> = clean.lines().map(ToOwned::to_owned).collect();
    let mut in_wsl2 = false;
    let mut wsl2_header_idx: Option<usize> = None;
    let mut mode_indices: Vec<usize> = Vec::new();

    for (idx, line) in lines.iter().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some(section) = parse_ini_section(trimmed) {
            in_wsl2 = section.eq_ignore_ascii_case("wsl2");
            if in_wsl2 && wsl2_header_idx.is_none() {
                wsl2_header_idx = Some(idx);
            }
            continue;
        }
        if in_wsl2
            && let Some((k, _)) = trimmed.split_once('=')
            && k.trim().eq_ignore_ascii_case("networkingMode")
        {
            mode_indices.push(idx);
        }
    }

    if let Some(&first_idx) = mode_indices.first() {
        lines[first_idx] = "networkingMode=mirrored".to_owned();
        for &dup_idx in mode_indices.iter().skip(1).rev() {
            lines.remove(dup_idx);
        }
    } else if let Some(header_idx) = wsl2_header_idx {
        lines.insert(header_idx + 1, "networkingMode=mirrored".to_owned());
    } else {
        if lines.last().is_some_and(|l| !l.trim().is_empty()) {
            lines.push(String::new());
        }
        lines.push("[wsl2]".to_owned());
        lines.push("networkingMode=mirrored".to_owned());
    }

    let mut out = lines.join(newline);
    out.push_str(newline);
    out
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

        let mut noisy = String::from(
            "I1209 UpdateEndpointURL called with CLOUD_CODE_URL: \"http://127.0.0.1:24190\"\n",
        );
        for i in 0..400 {
            noisy.push_str(&format!("W1209 extract_searchable_content.go:{i} noise\n"));
        }
        assert_eq!(
            inspect_ls_log_str(&noisy, "http://127.0.0.1:24190"),
            (None, Some(true))
        );
    }

    #[test]
    fn select_main_antigravity_pid_picks_browser_root_over_renderer_and_sidecar() {
        let agy_procs = vec![
            (10172, 13744), // main Electron browser
            (16068, 10172), // gpu
            (12864, 10172), // renderer
            (17244, 2272),  // sidecar/MCP child
        ];
        let mut ls_parents = HashSet::new();
        ls_parents.insert(10172);
        assert_eq!(select_main_antigravity_pid(&agy_procs, &ls_parents), Some(10172));

        let no_ls = HashSet::new();
        assert_eq!(select_main_antigravity_pid(&agy_procs, &no_ls), Some(10172));
        assert_eq!(select_main_antigravity_pid(&[], &no_ls), None);
    }

    #[test]
    fn parse_cdp_port_from_cmdline_extracts_valid_ports() {
        assert_eq!(
            parse_cdp_port_from_cmdline(
                r#""C:\Antigravity.exe" --remote-debugging-port=54653 --remote-debugging-address=127.0.0.1"#
            ),
            Some(54653)
        );
        assert_eq!(
            parse_cdp_port_from_cmdline("Antigravity.exe --remote-debugging-port=0"),
            None
        );
        assert_eq!(
            parse_cdp_port_from_cmdline("Antigravity.exe --other-flag"),
            None
        );
    }

    #[test]
    fn runtime_hook_record_round_trips_on_disk() {
        let dir = tempfile::tempdir().expect("tempdir");
        let rec = RuntimeHookRecord {
            pid: 10172,
            cdp_port: Some(54653),
            proxy_url: "http://127.0.0.1:24190".to_owned(),
            launched_at_ms: 1_765_000_000_000,
        };
        save_runtime_hook(dir.path(), &rec);
        assert_eq!(load_runtime_hook(dir.path()), Some(rec));
    }

    #[test]
    fn build_wslenv_value_preserves_existing_and_deduplicates() {
        assert_eq!(
            build_wslenv_value(None),
            "CLOUD_CODE_URL/u:AICODE_ENDPOINT_URL/u:BAICODE_MANAGEMENT_ENDPOINT_URL/u:BAICODE_PREDICTION_ENDPOINT_URL/u:GOOGLE_GEMINI_BASE_URL/u"
        );
        assert_eq!(
            build_wslenv_value(Some("WT_SESSION:CLOUD_CODE_URL/u:")),
            "WT_SESSION:CLOUD_CODE_URL/u:AICODE_ENDPOINT_URL/u:BAICODE_MANAGEMENT_ENDPOINT_URL/u:BAICODE_PREDICTION_ENDPOINT_URL/u:GOOGLE_GEMINI_BASE_URL/u"
        );
        assert_eq!(
            build_wslenv_value(Some("cloud_code_url/w:FOO/p:AICODE_ENDPOINT_URL/p")),
            "FOO/p:CLOUD_CODE_URL/u:AICODE_ENDPOINT_URL/u:BAICODE_MANAGEMENT_ENDPOINT_URL/u:BAICODE_PREDICTION_ENDPOINT_URL/u:GOOGLE_GEMINI_BASE_URL/u"
        );
        assert_eq!(
            build_wslenv_value_with_aicode(Some("WT_SESSION:CLOUD_CODE_URL/u:"), false),
            "WT_SESSION:CLOUD_CODE_URL/u:BAICODE_MANAGEMENT_ENDPOINT_URL/u:BAICODE_PREDICTION_ENDPOINT_URL/u:GOOGLE_GEMINI_BASE_URL/u"
        );
        assert_eq!(
            build_wslenv_value_with_flags(
                Some("WT_SESSION:AICODE_ENDPOINT_URL/u:BAICODE_PREDICTION_ENDPOINT_URL/u"),
                false,
                false
            ),
            "WT_SESSION:CLOUD_CODE_URL/u:BAICODE_MANAGEMENT_ENDPOINT_URL/u:GOOGLE_GEMINI_BASE_URL/u"
        );
    }

    #[test]
    fn parse_wsl_state_distro_handles_empty_and_active_values() {
        assert_eq!(parse_wsl_state_distro(r#"{"distro":""}"#), None);
        assert_eq!(parse_wsl_state_distro(r#"{"distro":"  "}"#), None);
        assert_eq!(
            parse_wsl_state_distro(r#"{"distro":"Ubuntu-24.04"}"#),
            Some("Ubuntu-24.04".to_owned())
        );
        assert_eq!(parse_wsl_state_distro("not json"), None);
    }

    #[test]
    fn wsl_mirrored_config_detects_and_upserts_cleanly() {
        assert!(!is_wsl_mirrored_configured(""));
        assert!(!is_wsl_mirrored_configured("[wsl2]\nnetworkingMode=nat\n"));
        assert!(!is_wsl_mirrored_configured("[wsl2]\n# networkingMode=mirrored\n"));
        assert!(!is_wsl_mirrored_configured("[experimental]\nnetworkingMode=mirrored\n"));
        assert!(is_wsl_mirrored_configured("\u{FEFF}[WSL2]\r\nnetworkingMode = Mirrored ; ok\r\n"));

        let created = upsert_wsl_mirrored_config("");
        assert!(is_wsl_mirrored_configured(&created));

        let updated_nat = upsert_wsl_mirrored_config("[wsl2]\nmemory=8GB\nnetworkingMode=nat\nprocessors=4\n");
        assert!(is_wsl_mirrored_configured(&updated_nat));
        assert!(updated_nat.contains("memory=8GB"));
        assert!(updated_nat.contains("processors=4"));
        assert!(!updated_nat.contains("networkingMode=nat"));

        let added_in_section = upsert_wsl_mirrored_config("[wsl2]\nmemory=8GB\n[experimental]\nautoMemoryReclaim=gradual\n");
        assert!(is_wsl_mirrored_configured(&added_in_section));
        assert!(added_in_section.contains("memory=8GB"));
        assert!(added_in_section.contains("autoMemoryReclaim=gradual"));

        let added_section = upsert_wsl_mirrored_config("[experimental]\nsparseVhd=true\n");
        assert!(is_wsl_mirrored_configured(&added_section));
        assert!(added_section.contains("sparseVhd=true"));

        let commented_section = upsert_wsl_mirrored_config("[wsl2] # comment\nnetworkingMode=nat\nnetworkingMode=virtioproxy\n");
        assert!(is_wsl_mirrored_configured(&commented_section));
        assert_eq!(commented_section.matches("networkingMode=").count(), 1);
    }

    #[test]
    fn decode_wslconfig_bytes_supports_utf8_bom_and_utf16le() {
        let utf8_bom = b"\xEF\xBB\xBF[wsl2]\nnetworkingMode=mirrored\n";
        assert!(is_wsl_mirrored_configured(
            &decode_wslconfig_bytes(utf8_bom).expect("utf8 bom")
        ));

        let mut utf16 = vec![0xFF_u8, 0xFE_u8];
        for unit in "[wsl2]\r\nnetworkingMode=mirrored\r\n".encode_utf16() {
            utf16.extend_from_slice(&unit.to_le_bytes());
        }
        assert!(is_wsl_mirrored_configured(
            &decode_wslconfig_bytes(&utf16).expect("utf16le")
        ));
    }
}
