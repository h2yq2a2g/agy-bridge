//! Remote Linux SSH host discovery, probing, and 1-click headless `agy-bridge` deployment.
//!
//! Installs a standalone Linux `agy-bridge` binary onto a remote SSH host, imports
//! encrypted routing/provider config over stdin, runs `agy-bridge serve --no-tray` in the
//! background (`systemd --user` with detached `setsid`/`nohup` fallback), and hooks
//! Antigravity's remote `language_server` via login-shell environment variables so remote
//! agents continue running 24/7 even when Antigravity Desktop or the local machine is off.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
#[cfg(windows)]
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use url::Url;

use crate::config::BridgeConfig;
use crate::updater::{fetch_expected_sha256, is_checksums_filename, is_trusted_github_download};

const LATEST_RELEASE_API: &str = "https://api.github.com/repos/h2yq2a2g/agy-bridge/releases/latest";
const DEFAULT_SSH_TIMEOUT: Duration = Duration::from_secs(20);
const INSTALL_SSH_TIMEOUT: Duration = Duration::from_secs(120);
const MIN_ELF_BYTES: u64 = 64 * 1024;
const MAX_LINUX_BIN_BYTES: u64 = 100 * 1024 * 1024;
const DOWNLOAD_TOTAL_TIMEOUT: Duration = Duration::from_secs(180);
const MAX_CACHED_BINARIES_PER_ARCH: usize = 2;
const ELF_MAGIC: [u8; 4] = [0x7F, b'E', b'L', b'F'];

/// Discovered SSH host from `~/.ssh/config` or Antigravity's recent SSH list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostEntry {
    pub host: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hostname: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
}

/// Response payload for `GET /api/ssh/hosts`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostsList {
    pub ssh_available: bool,
    pub default_port: u16,
    pub hosts: Vec<SshHostEntry>,
    pub loopback_warnings: Vec<String>,
}

/// Live inspection snapshot of a single remote SSH host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshHostProbe {
    pub host: String,
    pub reachable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub os: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub arch: Option<String>,
    pub supported: bool,
    pub bridge_installed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bridge_version: Option<String>,
    pub bridge_running: bool,
    pub bridge_port: u16,
    pub env_hooked: bool,
    pub ls_running: bool,
    pub ls_hooked: bool,
    pub has_systemd_user: bool,
}

/// Result returned after installing or syncing `agy-bridge` on a remote SSH host.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SshDeployResult {
    pub ok: bool,
    pub host: String,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_source: Option<String>,
    pub restarted_ls: bool,
    pub warnings: Vec<String>,
    pub probe: SshHostProbe,
}

/// Validated SSH destination plus optional `-p <port>` flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedSshTarget {
    pub destination: String,
    pub port: Option<u16>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
}

/// Check whether an `ssh` client executable is reachable on the local machine.
#[must_use]
pub fn is_ssh_available() -> bool {
    resolve_ssh_binary().is_some()
}

fn resolve_ssh_binary() -> Option<PathBuf> {
    if let Ok(explicit) = std::env::var("ANTIGRAVITY_SSH_BIN") {
        let trimmed = explicit.trim();
        if !trimmed.is_empty() && Path::new(trimmed).is_file() {
            return Some(PathBuf::from(trimmed));
        }
    }
    #[cfg(windows)]
    {
        if let Ok(sys_root) = std::env::var("SystemRoot") {
            let builtin = PathBuf::from(sys_root)
                .join("System32")
                .join("OpenSSH")
                .join("ssh.exe");
            if builtin.is_file() {
                return Some(builtin);
            }
        }
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join("ssh.exe");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }
    #[cfg(not(windows))]
    {
        if let Ok(path_var) = std::env::var("PATH") {
            for dir in std::env::split_paths(&path_var) {
                let candidate = dir.join("ssh");
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
        None
    }
}

/// Validate and split an SSH host target (`alias`, `user@host`, `user@host:2222`, or `[::1]:2222`).
///
/// Rejects leading `-`, whitespace, control characters, and shell metacharacters to
/// prevent SSH option or command injection.
///
/// # Errors
/// Returns a descriptive error string when the target is empty or unsafe.
pub fn parse_ssh_target(raw: &str) -> std::result::Result<ParsedSshTarget, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("SSH host cannot be empty".to_owned());
    }
    if trimmed.len() > 253 {
        return Err("SSH host is too long".to_owned());
    }
    if trimmed.starts_with('-') {
        return Err("SSH host cannot start with '-'".to_owned());
    }
    if !trimmed.bytes().all(|b| {
        b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'@' | b':' | b'[' | b']')
    }) {
        return Err("SSH host contains unsupported characters".to_owned());
    }

    let (user_prefix, host_part) = if let Some((user, host)) = trimmed.split_once('@') {
        if host.contains('@') {
            return Err("SSH host cannot contain multiple '@' characters".to_owned());
        }
        if user.is_empty() || host.is_empty() {
            return Err("SSH user and host around '@' cannot be empty".to_owned());
        }
        if user.starts_with('-') || user.contains([':', '[', ']']) {
            return Err("invalid SSH username".to_owned());
        }
        (format!("{user}@"), host)
    } else {
        (String::new(), trimmed)
    };

    // Handle optional [ipv6]:port or [ipv6] (strip brackets for OpenSSH CLI).
    if let Some(after_open) = host_part.strip_prefix('[') {
        let Some((ipv6, rest)) = after_open.split_once(']') else {
            return Err("unmatched '[' in SSH host".to_owned());
        };
        if ipv6.is_empty()
            || !ipv6.contains(':')
            || !ipv6.bytes().all(|b| b.is_ascii_hexdigit() || b == b':')
        {
            return Err("invalid IPv6 address in SSH host".to_owned());
        }
        let destination = format!("{user_prefix}{ipv6}");
        if rest.is_empty() {
            return Ok(ParsedSshTarget {
                destination,
                port: None,
            });
        }
        if let Some(port_str) = rest.strip_prefix(':') {
            let port: u16 = port_str
                .parse()
                .ok()
                .filter(|&p| p > 0)
                .ok_or_else(|| "SSH port must be between 1 and 65535".to_owned())?;
            return Ok(ParsedSshTarget {
                destination,
                port: Some(port),
            });
        }
        return Err("invalid bracketed SSH host syntax".to_owned());
    }
    if host_part.contains(['[', ']']) {
        return Err("unexpected '[' or ']' in SSH host".to_owned());
    }
    if host_part.starts_with('-') {
        return Err("SSH hostname cannot start with '-'".to_owned());
    }

    // Handle single trailing :port (e.g. user@host:2222 or host:2222)
    let colon_count = host_part.bytes().filter(|&b| b == b':').count();
    if colon_count == 1
        && let Some((dest, port_str)) = host_part.rsplit_once(':')
    {
        if dest.is_empty() || dest.starts_with('-') {
            return Err("invalid SSH hostname before ':'".to_owned());
        }
        let port: u16 = port_str
            .parse()
            .ok()
            .filter(|&p| p > 0)
            .ok_or_else(|| "SSH port must be between 1 and 65535".to_owned())?;
        return Ok(ParsedSshTarget {
            destination: format!("{user_prefix}{dest}"),
            port: Some(port),
        });
    }
    if colon_count > 1 {
        return Err("wrap IPv6 addresses in brackets, e.g. [::1]:22".to_owned());
    }

    Ok(ParsedSshTarget {
        destination: format!("{user_prefix}{host_part}"),
        port: None,
    })
}

/// List SSH hosts discovered from Antigravity's recent connections and `~/.ssh/config`.
#[must_use]
pub fn list_ssh_hosts(cfg: &BridgeConfig) -> SshHostsList {
    let mut entries: Vec<SshHostEntry> = Vec::new();
    let mut index_by_host: HashMap<String, usize> = HashMap::new();

    if let Some(app_storage) = antigravity_app_storage_path()
        && let Ok(raw) = fs::read_to_string(app_storage)
    {
        for host in parse_antigravity_recent_ssh_hosts(&raw) {
            if parse_ssh_target(&host).is_err() || index_by_host.contains_key(&host) {
                continue;
            }
            index_by_host.insert(host.clone(), entries.len());
            entries.push(SshHostEntry {
                host,
                source: "recent".to_owned(),
                hostname: None,
                user: None,
                port: None,
            });
        }
    }

    if let Some(ssh_cfg) = user_ssh_config_path()
        && let Ok(raw) = fs::read_to_string(ssh_cfg)
    {
        for entry in parse_ssh_config_hosts(&raw) {
            if let Some(&idx) = index_by_host.get(&entry.host) {
                entries[idx].source = "both".to_owned();
                entries[idx].hostname = entry.hostname;
                entries[idx].user = entry.user;
                entries[idx].port = entry.port;
            } else {
                index_by_host.insert(entry.host.clone(), entries.len());
                entries.push(entry);
            }
        }
    }

    SshHostsList {
        ssh_available: is_ssh_available(),
        default_port: cfg.server.port,
        hosts: entries,
        loopback_warnings: find_loopback_remote_warnings(cfg),
    }
}

fn user_ssh_config_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join(".ssh").join("config"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(|p| PathBuf::from(p).join(".ssh").join("config"))
    }
}

fn antigravity_app_storage_path() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(|p| PathBuf::from(p).join("Antigravity").join("app_storage.json"))
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME").map(|p| {
            PathBuf::from(p)
                .join(".config")
                .join("Antigravity")
                .join("app_storage.json")
        })
    }
}

/// Extract recent SSH host names from Antigravity's `app_storage.json`.
#[must_use]
pub fn parse_antigravity_recent_ssh_hosts(raw: &str) -> Vec<String> {
    let Ok(root) = serde_json::from_str::<serde_json::Value>(raw) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();

    if let Some(val) = root.get("ssh.recentConnections") {
        let parsed = val
            .as_str()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .unwrap_or_else(|| val.clone());
        if let Some(arr) = parsed.as_array() {
            for item in arr {
                if let Some(host) = item.get("host").and_then(|v| v.as_str()) {
                    let h = host.trim();
                    if !h.is_empty() && seen.insert(h.to_owned()) {
                        out.push(h.to_owned());
                    }
                }
            }
        }
    }

    if let Some(val) = root.get("ssh.recentHosts") {
        let parsed = val
            .as_str()
            .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
            .unwrap_or_else(|| val.clone());
        if let Some(arr) = parsed.as_array() {
            for item in arr {
                if let Some(host) = item.as_str() {
                    let h = host.trim();
                    if !h.is_empty() && seen.insert(h.to_owned()) {
                        out.push(h.to_owned());
                    }
                }
            }
        }
    }

    out
}

/// Parse concrete `Host` entries from an OpenSSH client config file (ignoring wildcard patterns).
#[must_use]
pub fn parse_ssh_config_hosts(raw: &str) -> Vec<SshHostEntry> {
    let mut entries: Vec<SshHostEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut current_indices: Vec<usize> = Vec::new();

    for line in raw.trim_start_matches('\u{FEFF}').lines() {
        let stripped = strip_unquoted_hash_comment(line);
        let trimmed = stripped.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((key, rest)) = split_ssh_config_directive(trimmed) else {
            continue;
        };
        if key.eq_ignore_ascii_case("Host") {
            current_indices.clear();
            for token in rest.split_whitespace() {
                let alias = token.trim_matches('"');
                if alias.is_empty()
                    || alias.contains('*')
                    || alias.contains('?')
                    || alias.starts_with('!')
                    || parse_ssh_target(alias).is_err()
                {
                    continue;
                }
                if seen.insert(alias.to_owned()) {
                    let idx = entries.len();
                    entries.push(SshHostEntry {
                        host: alias.to_owned(),
                        source: "ssh_config".to_owned(),
                        hostname: None,
                        user: None,
                        port: None,
                    });
                    current_indices.push(idx);
                }
            }
        } else if key.eq_ignore_ascii_case("Match") {
            current_indices.clear();
        } else if !current_indices.is_empty() {
            let value = rest.trim_matches('"').trim();
            if key.eq_ignore_ascii_case("HostName") && !value.is_empty() {
                for &idx in &current_indices {
                    if entries[idx].hostname.is_none() {
                        entries[idx].hostname = Some(value.to_owned());
                    }
                }
            } else if key.eq_ignore_ascii_case("User") && !value.is_empty() {
                for &idx in &current_indices {
                    if entries[idx].user.is_none() {
                        entries[idx].user = Some(value.to_owned());
                    }
                }
            } else if key.eq_ignore_ascii_case("Port")
                && let Ok(port) = value.parse::<u16>()
                && port > 0
            {
                for &idx in &current_indices {
                    if entries[idx].port.is_none() {
                        entries[idx].port = Some(port);
                    }
                }
            }
        }
    }

    entries
}

fn strip_unquoted_hash_comment(line: &str) -> &str {
    let mut in_quotes = false;
    for (idx, ch) in line.char_indices() {
        match ch {
            '"' => in_quotes = !in_quotes,
            '#' if !in_quotes => return &line[..idx],
            _ => {}
        }
    }
    line
}

fn split_ssh_config_directive(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut split_at = None;
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_whitespace() || b == b'=' {
            split_at = Some(i);
            break;
        }
    }
    let idx = split_at?;
    let key = line[..idx].trim();
    let rest = line[idx..].trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '=');
    if key.is_empty() || rest.is_empty() {
        return None;
    }
    Some((key, rest))
}

/// Find enabled remote providers whose `base_url` points to a local loopback address
/// (unreachable from an independent remote SSH host).
#[must_use]
pub fn find_loopback_remote_warnings(cfg: &BridgeConfig) -> Vec<String> {
    let mut warnings = Vec::new();
    for remote in &cfg.remotes {
        if !remote.enabled {
            continue;
        }
        if let Ok(parsed) = Url::parse(remote.base_url.trim())
            && let Some(host) = parsed.host_str()
        {
            let lower = host.trim_matches(['[', ']']).to_ascii_lowercase();
            if matches!(lower.as_str(), "localhost" | "127.0.0.1" | "::1" | "0.0.0.0") {
                warnings.push(format!(
                    "Provider '{}' uses local URL ({}) which a remote SSH host cannot reach directly unless it runs on that same host.",
                    remote.name, remote.base_url
                ));
            }
        }
    }
    warnings
}

/// Prepare a headless Linux `BridgeConfig` snapshot suitable for importing on a remote SSH host.
#[must_use]
pub fn prepare_remote_config(cfg: &BridgeConfig, port: u16) -> (BridgeConfig, Vec<String>) {
    let warnings = find_loopback_remote_warnings(cfg);
    let mut out = cfg.clone();
    out.server.host = "127.0.0.1".to_owned();
    out.server.port = port;
    out.auto_hook_antigravity = false;
    out.antigravity_resources = None;
    out.wallpaper.enabled = false;
    out.wallpaper.filename = None;
    out.chat_effects.mascot_enabled = false;
    out.chat_effects.mascot_filename = None;
    (out, warnings)
}

/// Inspect a remote SSH host's OS/arch, `agy-bridge` install/runtime state, env hooks, and remote LS.
pub async fn probe_ssh_host(host: &str, port: u16) -> SshHostProbe {
    let target = match parse_ssh_target(host) {
        Ok(t) => t,
        Err(err) => {
            return SshHostProbe {
                host: host.trim().to_owned(),
                error: Some(err),
                bridge_port: port,
                ..SshHostProbe::default()
            };
        }
    };

    let script = build_probe_script(port);
    match run_ssh_command(&target, "sh -s", script.as_bytes(), DEFAULT_SSH_TIMEOUT).await {
        Ok(out) => parse_probe_output(host.trim(), port, &out.stdout),
        Err(err) => SshHostProbe {
            host: host.trim().to_owned(),
            reachable: false,
            error: Some(err),
            bridge_port: port,
            ..SshHostProbe::default()
        },
    }
}

fn build_probe_script(port: u16) -> String {
    format!(
        r#"#!/bin/sh
set +e
unset http_proxy HTTP_PROXY https_proxy HTTPS_PROXY all_proxy ALL_PROXY
export NO_PROXY='*' no_proxy='*'
PORT={port}
URL="http://127.0.0.1:$PORT"
MY_UID=$(id -u 2>/dev/null || echo "")
if [ -z "$XDG_RUNTIME_DIR" ] && [ -n "$MY_UID" ] && [ -d "/run/user/$MY_UID" ]; then
  export XDG_RUNTIME_DIR="/run/user/$MY_UID"
fi
OS=$(uname -s 2>/dev/null || echo unknown)
ARCH=$(uname -m 2>/dev/null || echo unknown)
echo "OS=$OS"
echo "ARCH=$ARCH"
BIN="$HOME/.local/bin/agy-bridge"
if [ -x "$BIN" ]; then
  echo "BRIDGE_INSTALLED=1"
  VER=$("$BIN" --version 2>/dev/null | head -n 1)
  echo "BRIDGE_VERSION=$VER"
else
  echo "BRIDGE_INSTALLED=0"
  echo "BRIDGE_VERSION="
fi
HEALTH=0
if command -v curl >/dev/null 2>&1; then
  curl -fsS --max-time 2 "$URL/healthz" >/dev/null 2>&1 && HEALTH=1
elif command -v wget >/dev/null 2>&1; then
  wget -qO- --timeout=2 "$URL/healthz" >/dev/null 2>&1 && HEALTH=1
elif command -v python3 >/dev/null 2>&1; then
  python3 -c "import urllib.request; urllib.request.urlopen('$URL/healthz', timeout=2)" >/dev/null 2>&1 && HEALTH=1
fi
echo "BRIDGE_RUNNING=$HEALTH"
ENV_HOOKED=0
for f in "$HOME/.profile" "$HOME/.bash_profile" "$HOME/.bashrc" "$HOME/.zshenv" "$HOME/.zshrc"; do
  if [ -f "$f" ] && grep -Fq "CLOUD_CODE_URL=\"$URL\"" "$f" 2>/dev/null; then
    ENV_HOOKED=1
    break
  fi
done
echo "ENV_HOOKED=$ENV_HOOKED"
LS_RUNNING=0
LS_HOOKED=0
for p in /proc/[0-9]*; do
  [ -r "$p/comm" ] || continue
  if [ -n "$MY_UID" ] && [ -r "$p/status" ]; then
    awk -v u="$MY_UID" '/^Uid:/{{exit($2==u?0:1)}}' "$p/status" 2>/dev/null || continue
  fi
  COMM=$(cat "$p/comm" 2>/dev/null)
  case "$COMM" in
    language_server*)
      LS_RUNNING=1
      if [ -r "$p/environ" ] && tr '\0' '\n' < "$p/environ" 2>/dev/null | grep -Fqx "CLOUD_CODE_URL=$URL"; then
        LS_HOOKED=1
      fi
      ;;
  esac
done
echo "LS_RUNNING=$LS_RUNNING"
echo "LS_HOOKED=$LS_HOOKED"
if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
  echo "SYSTEMD_USER=1"
else
  echo "SYSTEMD_USER=0"
fi
"#
    )
}

/// Parse key=value output produced by [`build_probe_script`].
#[must_use]
pub fn parse_probe_output(host: &str, port: u16, stdout: &str) -> SshHostProbe {
    let mut kv: HashMap<&str, &str> = HashMap::new();
    for line in stdout.lines() {
        if let Some((k, v)) = line.trim().split_once('=') {
            kv.insert(k.trim(), v.trim());
        }
    }
    let os = kv.get("OS").copied().filter(|s| !s.is_empty()).map(ToOwned::to_owned);
    let raw_arch = kv.get("ARCH").copied().unwrap_or("");
    let arch = normalize_linux_arch(raw_arch).or_else(|| {
        if raw_arch.is_empty() {
            None
        } else {
            Some(raw_arch.to_owned())
        }
    });
    let is_linux = os
        .as_deref()
        .is_some_and(|s| s.eq_ignore_ascii_case("linux"));
    let supported = is_linux && matches!(arch.as_deref(), Some("x86_64" | "aarch64"));
    let bridge_installed = kv.get("BRIDGE_INSTALLED").copied() == Some("1");
    let bridge_version = kv
        .get("BRIDGE_VERSION")
        .copied()
        .map(|s| s.trim_start_matches("agy-bridge").trim())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    SshHostProbe {
        host: host.to_owned(),
        reachable: true,
        error: None,
        os,
        arch,
        supported,
        bridge_installed,
        bridge_version,
        bridge_running: kv.get("BRIDGE_RUNNING").copied() == Some("1"),
        bridge_port: port,
        env_hooked: kv.get("ENV_HOOKED").copied() == Some("1"),
        ls_running: kv.get("LS_RUNNING").copied() == Some("1"),
        ls_hooked: kv.get("LS_HOOKED").copied() == Some("1"),
        has_systemd_user: kv.get("SYSTEMD_USER").copied() == Some("1"),
    }
}

fn normalize_linux_arch(raw: &str) -> Option<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "x86_64" | "amd64" => Some("x86_64".to_owned()),
        "aarch64" | "arm64" => Some("aarch64".to_owned()),
        _ => None,
    }
}

/// Install `agy-bridge` onto a remote Linux SSH host, import config, enable background service,
/// hook login-shell proxy env vars, and optionally restart a stale unhooked `language_server`.
///
/// # Errors
/// Returns an error if the host is unreachable, unsupported, binary provisioning fails, or remote setup fails.
pub async fn install_ssh_host(
    http: &reqwest::Client,
    data_dir: &Path,
    cfg: &BridgeConfig,
    host: &str,
    port: u16,
    restart_ls: bool,
) -> std::result::Result<SshDeployResult, String> {
    let target = parse_ssh_target(host)?;
    let initial = probe_ssh_host(host, port).await;
    if !initial.reachable {
        return Err(initial
            .error
            .unwrap_or_else(|| format!("cannot reach SSH host '{host}'")));
    }
    if !initial.supported {
        return Err(format!(
            "unsupported remote host ({} / {}); Linux x86_64 or aarch64 is required",
            initial.os.as_deref().unwrap_or("unknown"),
            initial.arch.as_deref().unwrap_or("unknown")
        ));
    }
    let arch = initial
        .arch
        .as_deref()
        .ok_or_else(|| "could not detect remote CPU architecture".to_owned())?;

    let (bin_path, binary_source) = resolve_linux_binary(http, data_dir, arch).await?;
    let bin_bytes = tokio::fs::read(&bin_path)
        .await
        .map_err(|e| format!("failed reading Linux binary {}: {e}", bin_path.display()))?;
    validate_elf_binary(&bin_bytes, arch)?;

    // 1. Upload Linux binary atomically to ~/.local/bin/agy-bridge (via POSIX sh so fish/csh login shells work)
    let upload_cmd = concat!(
        "sh -c 'set -e; mkdir -p \"$HOME/.local/bin\"; ",
        "TMP=\"$HOME/.local/bin/.agy-bridge.tmp.$$\"; ",
        "trap \"rm -f \\\"$TMP\\\"\" EXIT; ",
        "cat > \"$TMP\"; chmod 755 \"$TMP\"; ",
        "mv -f \"$TMP\" \"$HOME/.local/bin/agy-bridge\"; ",
        "trap - EXIT'"
    );
    run_ssh_command(&target, upload_cmd, &bin_bytes, INSTALL_SSH_TIMEOUT)
        .await
        .map_err(|e| format!("failed uploading agy-bridge binary: {e}"))?;

    // 2. Import encrypted config via stdin (never leaks API keys in argv or ps)
    let (remote_cfg, warnings) = prepare_remote_config(cfg, port);
    let cfg_json = serde_json::to_vec(&remote_cfg)
        .map_err(|e| format!("failed serializing remote config: {e}"))?;
    run_ssh_command(
        &target,
        "sh -c '\"$HOME/.local/bin/agy-bridge\" import-config'",
        &cfg_json,
        DEFAULT_SSH_TIMEOUT,
    )
    .await
    .map_err(|e| format!("failed importing config on remote host: {e}"))?;

    // 3. Hook shell env, start/restart background service, and optionally restart stale LS
    let setup_script = build_setup_service_and_env_script(
        port,
        restart_ls,
        cfg.hook_aicode_endpoint,
        cfg.hook_baicode_prediction_endpoint,
    );
    let setup_out = run_ssh_command(&target, "sh -s", setup_script.as_bytes(), DEFAULT_SSH_TIMEOUT)
        .await
        .map_err(|e| format!("failed starting remote agy-bridge service: {e}"))?;
    let restarted_ls = setup_out
        .stdout
        .lines()
        .any(|l| l.trim() == "RESTARTED_LS=1");

    let final_probe = probe_ssh_host(host, port).await;
    if !final_probe.bridge_running {
        return Err(format!(
            "agy-bridge was installed on '{host}' but health check on 127.0.0.1:{port} did not respond. Check ~/.local/state/agy-bridge/bridge.log on the remote host."
        ));
    }

    Ok(SshDeployResult {
        ok: true,
        host: host.trim().to_owned(),
        port,
        binary_source: Some(binary_source),
        restarted_ls,
        warnings,
        probe: final_probe,
    })
}

/// Push the latest local `BridgeConfig` to an already-installed SSH host and restart remote `agy-bridge`.
///
/// # Errors
/// Returns an error if the host is unreachable, `agy-bridge` is not installed yet, or restart fails.
pub async fn sync_ssh_host_config(
    cfg: &BridgeConfig,
    host: &str,
    port: u16,
    restart_ls: bool,
) -> std::result::Result<SshDeployResult, String> {
    let target = parse_ssh_target(host)?;
    let initial = probe_ssh_host(host, port).await;
    if !initial.reachable {
        return Err(initial
            .error
            .unwrap_or_else(|| format!("cannot reach SSH host '{host}'")));
    }
    if !initial.bridge_installed {
        return Err(format!(
            "agy-bridge is not installed on '{host}' yet — click Install & Configure first"
        ));
    }

    let (remote_cfg, warnings) = prepare_remote_config(cfg, port);
    let cfg_json = serde_json::to_vec(&remote_cfg)
        .map_err(|e| format!("failed serializing remote config: {e}"))?;
    run_ssh_command(
        &target,
        "sh -c '\"$HOME/.local/bin/agy-bridge\" import-config'",
        &cfg_json,
        DEFAULT_SSH_TIMEOUT,
    )
    .await
    .map_err(|e| format!("failed importing config on remote host: {e}"))?;

    let setup_script = build_setup_service_and_env_script(
        port,
        restart_ls,
        cfg.hook_aicode_endpoint,
        cfg.hook_baicode_prediction_endpoint,
    );
    let setup_out = run_ssh_command(&target, "sh -s", setup_script.as_bytes(), DEFAULT_SSH_TIMEOUT)
        .await
        .map_err(|e| format!("failed restarting remote agy-bridge service: {e}"))?;
    let restarted_ls = setup_out
        .stdout
        .lines()
        .any(|l| l.trim() == "RESTARTED_LS=1");

    let final_probe = probe_ssh_host(host, port).await;
    if !final_probe.bridge_running {
        return Err(format!(
            "config synced to '{host}' but agy-bridge on 127.0.0.1:{port} did not become healthy"
        ));
    }

    Ok(SshDeployResult {
        ok: true,
        host: host.trim().to_owned(),
        port,
        binary_source: None,
        restarted_ls,
        warnings,
        probe: final_probe,
    })
}

/// Stop remote `agy-bridge`, remove its shell env hooks, and delete the installed binary/service.
///
/// # Errors
/// Returns an error if the host cannot be reached or the uninstall script fails.
pub async fn uninstall_ssh_host(
    host: &str,
    port: u16,
) -> std::result::Result<SshHostProbe, String> {
    let target = parse_ssh_target(host)?;
    let script = build_uninstall_script();
    run_ssh_command(&target, "sh -s", script.as_bytes(), DEFAULT_SSH_TIMEOUT)
        .await
        .map_err(|e| format!("failed uninstalling remote agy-bridge: {e}"))?;
    Ok(probe_ssh_host(host, port).await)
}

fn build_setup_service_and_env_script(
    port: u16,
    restart_ls: bool,
    hook_aicode_endpoint: bool,
    hook_baicode_prediction_endpoint: bool,
) -> String {
    let restart_flag = if restart_ls { 1 } else { 0 };
    let mut env_lines = vec![
        r#"export CLOUD_CODE_URL="$URL""#,
        r#"export BAICODE_MANAGEMENT_ENDPOINT_URL="$URL""#,
        r#"export GOOGLE_GEMINI_BASE_URL="$URL""#,
    ];
    if hook_aicode_endpoint {
        env_lines.push(r#"export AICODE_ENDPOINT_URL="$URL""#);
    }
    if hook_baicode_prediction_endpoint {
        env_lines.push(r#"export BAICODE_PREDICTION_ENDPOINT_URL="$URL""#);
    }
    let env_block = env_lines.join("\n");
    format!(
        r##"#!/bin/sh
set -e
umask 077
unset http_proxy HTTP_PROXY https_proxy HTTPS_PROXY all_proxy ALL_PROXY
export NO_PROXY='*' no_proxy='*'
PORT={port}
RESTART_LS={restart_flag}
URL="http://127.0.0.1:$PORT"
MY_UID=$(id -u 2>/dev/null || echo "")
if [ -z "$XDG_RUNTIME_DIR" ] && [ -n "$MY_UID" ] && [ -d "/run/user/$MY_UID" ]; then
  export XDG_RUNTIME_DIR="/run/user/$MY_UID"
fi
BIN="$HOME/.local/bin/agy-bridge"
STATE_DIR="$HOME/.local/state/agy-bridge"
PID_FILE="$STATE_DIR/bridge.pid"
LOG_FILE="$STATE_DIR/bridge.log"
mkdir -p "$STATE_DIR"

upsert_env_block() {{
  TARGET_FILE="$1"
  PREPEND="$2"
  DEST_FILE="$TARGET_FILE"
  if [ -L "$TARGET_FILE" ]; then
    RESOLVED=$(readlink -f "$TARGET_FILE" 2>/dev/null || true)
    if [ -n "$RESOLVED" ]; then DEST_FILE="$RESOLVED"; fi
  fi
  TMP_FILE="$DEST_FILE.agy-bridge.tmp.$$"
  CLEAN_FILE="$STATE_DIR/rc.clean.$$"
  if [ -f "$DEST_FILE" ]; then
    cp -p "$DEST_FILE" "$TMP_FILE"
    if grep -Fqx "# >>> agy-bridge >>>" "$DEST_FILE" 2>/dev/null && grep -Fqx "# <<< agy-bridge <<<" "$DEST_FILE" 2>/dev/null; then
      if ! awk '
        /^# >>> agy-bridge >>>$/ {{ skip=1; next }}
        /^# <<< agy-bridge <<<$/ {{ skip=0; next }}
        !skip {{ print }}
      ' "$DEST_FILE" > "$CLEAN_FILE"; then
        rm -f "$TMP_FILE" "$CLEAN_FILE"
        return 1
      fi
    else
      if ! cat "$DEST_FILE" > "$CLEAN_FILE"; then
        rm -f "$TMP_FILE" "$CLEAN_FILE"
        return 1
      fi
    fi
  else
    : > "$TMP_FILE"
    : > "$CLEAN_FILE"
  fi
  if [ "$PREPEND" = "1" ]; then
    if ! cat <<EOF > "$TMP_FILE"
# >>> agy-bridge >>>
{env_block}
# <<< agy-bridge <<<
EOF
    then
      rm -f "$TMP_FILE" "$CLEAN_FILE"
      return 1
    fi
    if ! cat "$CLEAN_FILE" >> "$TMP_FILE"; then
      rm -f "$TMP_FILE" "$CLEAN_FILE"
      return 1
    fi
  else
    if ! cat "$CLEAN_FILE" > "$TMP_FILE"; then
      rm -f "$TMP_FILE" "$CLEAN_FILE"
      return 1
    fi
    if ! cat <<EOF >> "$TMP_FILE"
# >>> agy-bridge >>>
{env_block}
# <<< agy-bridge <<<
EOF
    then
      rm -f "$TMP_FILE" "$CLEAN_FILE"
      return 1
    fi
  fi
  if ! mv -f "$TMP_FILE" "$DEST_FILE"; then
    rm -f "$TMP_FILE" "$CLEAN_FILE"
    return 1
  fi
  rm -f "$CLEAN_FILE"
}}

upsert_env_block "$HOME/.profile" 0
if [ -f "$HOME/.bash_profile" ]; then upsert_env_block "$HOME/.bash_profile" 0; fi
if [ -f "$HOME/.bashrc" ]; then upsert_env_block "$HOME/.bashrc" 1; fi
if [ -f "$HOME/.zshrc" ] || [ -f "$HOME/.zshenv" ] || command -v zsh >/dev/null 2>&1; then
  upsert_env_block "$HOME/.zshenv" 0
fi

# Stop any running agy-bridge owned by current user (systemd unit + standalone PIDs) so no stale binary holds $PORT.
HAS_SYSTEMD=0
if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
  HAS_SYSTEMD=1
  systemctl --user stop agy-bridge.service >/dev/null 2>&1 || true
fi

stop_owned_bridges() {{
  if [ -f "$PID_FILE" ]; then
    OLD_PID=$(cat "$PID_FILE" 2>/dev/null || true)
    if [ -n "$OLD_PID" ] && kill -0 "$OLD_PID" 2>/dev/null; then
      COMM=$(cat "/proc/$OLD_PID/comm" 2>/dev/null || true)
      case "$COMM" in
        agy-bridge*) kill "$OLD_PID" 2>/dev/null || true ;;
      esac
    fi
    rm -f "$PID_FILE"
  fi
  for p in /proc/[0-9]*; do
    [ -r "$p/comm" ] || continue
    if [ -n "$MY_UID" ] && [ -r "$p/status" ]; then
      awk -v u="$MY_UID" '/^Uid:/{{exit($2==u?0:1)}}' "$p/status" 2>/dev/null || continue
    fi
    COMM=$(cat "$p/comm" 2>/dev/null || true)
    case "$COMM" in
      agy-bridge*)
        PID_NUM=$(basename "$p")
        kill "$PID_NUM" 2>/dev/null || true
        ;;
    esac
  done
  w=0
  while [ "$w" -lt 15 ]; do
    STILL=0
    for p in /proc/[0-9]*; do
      [ -r "$p/comm" ] || continue
      if [ -n "$MY_UID" ] && [ -r "$p/status" ]; then
        awk -v u="$MY_UID" '/^Uid:/{{exit($2==u?0:1)}}' "$p/status" 2>/dev/null || continue
      fi
      COMM=$(cat "$p/comm" 2>/dev/null || true)
      case "$COMM" in
        agy-bridge*) STILL=1; break ;;
      esac
    done
    [ "$STILL" = "0" ] && break
    sleep 0.2 2>/dev/null || sleep 1
    w=$((w + 1))
  done
}}
stop_owned_bridges

if [ "$HAS_SYSTEMD" = "1" ]; then
  UNIT_DIR="$HOME/.config/systemd/user"
  mkdir -p "$UNIT_DIR"
  cat > "$UNIT_DIR/agy-bridge.service" <<EOF
[Unit]
Description=agy-bridge local Gemini proxy for Antigravity
After=network-online.target

[Service]
Type=simple
ExecStart=%h/.local/bin/agy-bridge serve --no-tray
Restart=always
RestartSec=2

[Install]
WantedBy=default.target
EOF
  systemctl --user daemon-reload
  systemctl --user enable agy-bridge.service >/dev/null 2>&1 || true
  systemctl --user restart agy-bridge.service
  if command -v loginctl >/dev/null 2>&1; then
    loginctl enable-linger "$(id -un)" >/dev/null 2>&1 || true
  fi
else
  # Detach completely so ssh closes cleanly and record the exact exec'd agy-bridge PID.
  if command -v setsid >/dev/null 2>&1; then
    setsid sh -c 'echo $$ > "$1"; exec "$2" serve --no-tray' _ "$PID_FILE" "$BIN" </dev/null >>"$LOG_FILE" 2>&1 &
  else
    nohup sh -c 'echo $$ > "$1"; exec "$2" serve --no-tray' _ "$PID_FILE" "$BIN" </dev/null >>"$LOG_FILE" 2>&1 &
  fi
fi

# Wait up to ~5 seconds for healthz without exceeding SSH timeout on BusyBox sleep
if sleep 0.2 2>/dev/null; then
  NAP_CMD="0.2"
  MAX_TRIES=25
else
  NAP_CMD="1"
  MAX_TRIES=5
fi
READY=0
i=0
while [ "$i" -lt "$MAX_TRIES" ]; do
  if command -v curl >/dev/null 2>&1; then
    curl -fsS --max-time 1 "$URL/healthz" >/dev/null 2>&1 && READY=1 && break
  elif command -v wget >/dev/null 2>&1; then
    wget -qO- --timeout=1 "$URL/healthz" >/dev/null 2>&1 && READY=1 && break
  elif command -v python3 >/dev/null 2>&1; then
    python3 -c "import urllib.request; urllib.request.urlopen('$URL/healthz', timeout=1)" >/dev/null 2>&1 && READY=1 && break
  fi
  sleep "$NAP_CMD"
  i=$((i + 1))
done
echo "READY=$READY"

RESTARTED_LS=0
if [ "$RESTART_LS" = "1" ]; then
  for p in /proc/[0-9]*; do
    [ -r "$p/comm" ] || continue
    if [ -n "$MY_UID" ] && [ -r "$p/status" ]; then
      awk -v u="$MY_UID" '/^Uid:/{{exit($2==u?0:1)}}' "$p/status" 2>/dev/null || continue
    fi
    COMM=$(cat "$p/comm" 2>/dev/null || true)
    case "$COMM" in
      language_server*)
        PID_NUM=$(basename "$p")
        if [ -r "$p/environ" ] && tr '\0' '\n' < "$p/environ" 2>/dev/null | grep -Fqx "CLOUD_CODE_URL=$URL"; then
          :
        else
          kill -TERM "$PID_NUM" 2>/dev/null && RESTARTED_LS=1 || true
        fi
        ;;
    esac
  done
fi
echo "RESTARTED_LS=$RESTARTED_LS"
"##
    )
}

fn build_uninstall_script() -> String {
    r##"#!/bin/sh
set +e
MY_UID=$(id -u 2>/dev/null || echo "")
if [ -z "$XDG_RUNTIME_DIR" ] && [ -n "$MY_UID" ] && [ -d "/run/user/$MY_UID" ]; then
  export XDG_RUNTIME_DIR="/run/user/$MY_UID"
fi
STATE_DIR="$HOME/.local/state/agy-bridge"
PID_FILE="$STATE_DIR/bridge.pid"

if command -v systemctl >/dev/null 2>&1 && systemctl --user show-environment >/dev/null 2>&1; then
  systemctl --user disable --now agy-bridge.service >/dev/null 2>&1 || true
  rm -f "$HOME/.config/systemd/user/agy-bridge.service"
  systemctl --user daemon-reload >/dev/null 2>&1 || true
fi

if [ -f "$PID_FILE" ]; then
  OLD_PID=$(cat "$PID_FILE" 2>/dev/null || true)
  if [ -n "$OLD_PID" ] && kill -0 "$OLD_PID" 2>/dev/null; then
    COMM=$(cat "/proc/$OLD_PID/comm" 2>/dev/null || true)
    case "$COMM" in
      agy-bridge*) kill "$OLD_PID" 2>/dev/null || true ;;
    esac
  fi
  rm -f "$PID_FILE"
fi
for p in /proc/[0-9]*; do
  [ -r "$p/comm" ] || continue
  if [ -n "$MY_UID" ] && [ -r "$p/status" ]; then
    awk -v u="$MY_UID" '/^Uid:/{exit($2==u?0:1)}' "$p/status" 2>/dev/null || continue
  fi
  COMM=$(cat "$p/comm" 2>/dev/null || true)
  case "$COMM" in
    agy-bridge*) kill "$(basename "$p")" 2>/dev/null || true ;;
  esac
done

strip_env_block() {
  TARGET_FILE="$1"
  [ -f "$TARGET_FILE" ] || return 0
  DEST_FILE="$TARGET_FILE"
  if [ -L "$TARGET_FILE" ]; then
    RESOLVED=$(readlink -f "$TARGET_FILE" 2>/dev/null || true)
    if [ -n "$RESOLVED" ]; then DEST_FILE="$RESOLVED"; fi
  fi
  [ -f "$DEST_FILE" ] || return 0
  grep -Fqx "# >>> agy-bridge >>>" "$DEST_FILE" 2>/dev/null || return 0
  grep -Fqx "# <<< agy-bridge <<<" "$DEST_FILE" 2>/dev/null || return 0
  TMP_FILE="$DEST_FILE.agy-bridge.tmp.$$"
  if cp -p "$DEST_FILE" "$TMP_FILE" && awk '
    /^# >>> agy-bridge >>>$/ { skip=1; next }
    /^# <<< agy-bridge <<<$/ { skip=0; next }
    !skip { print }
  ' "$DEST_FILE" > "$TMP_FILE" && mv -f "$TMP_FILE" "$DEST_FILE"; then
    :
  else
    rm -f "$TMP_FILE"
  fi
}

strip_env_block "$HOME/.profile"
strip_env_block "$HOME/.bash_profile"
strip_env_block "$HOME/.bashrc"
strip_env_block "$HOME/.zshenv"
strip_env_block "$HOME/.zshrc"
rm -f "$HOME/.local/bin/agy-bridge"
echo "UNINSTALLED=1"
"##
    .to_owned()
}

fn validate_elf_binary(bytes: &[u8], arch: &str) -> std::result::Result<(), String> {
    if bytes.len() < usize::try_from(MIN_ELF_BYTES).unwrap_or(65_536) {
        return Err("Linux agy-bridge binary is unexpectedly small; aborted".to_owned());
    }
    if bytes.get(..4) != Some(&ELF_MAGIC) {
        return Err("Linux agy-bridge binary is not a valid ELF executable".to_owned());
    }
    // ELFCLASS64 (2), ELFDATA2LSB (1), and e_machine matching target arch (EM_X86_64=0x3E, EM_AARCH64=0xB7).
    if bytes.get(4) != Some(&2) || bytes.get(5) != Some(&1) {
        return Err("Linux agy-bridge binary is not a 64-bit little-endian ELF".to_owned());
    }
    let expected_machine: [u8; 2] = match arch {
        "x86_64" => [0x3E, 0x00],
        "aarch64" => [0xB7, 0x00],
        _ => return Err(format!("unsupported Linux target architecture: {arch}")),
    };
    if bytes.get(18..20) != Some(&expected_machine) {
        return Err(format!(
            "Linux agy-bridge binary architecture does not match remote host ({arch})"
        ));
    }
    Ok(())
}

async fn resolve_linux_binary(
    http: &reqwest::Client,
    data_dir: &Path,
    arch: &str,
) -> std::result::Result<(PathBuf, String), String> {
    let asset_name = format!("agy-bridge-linux-{arch}");

    if let Ok(override_path) = std::env::var("AGY_BRIDGE_LINUX_BIN") {
        let trimmed = override_path.trim();
        if !trimmed.is_empty() {
            let path = PathBuf::from(trimmed);
            if path.is_file() {
                return Ok((path, "local override (AGY_BRIDGE_LINUX_BIN)".to_owned()));
            }
            return Err(format!("AGY_BRIDGE_LINUX_BIN does not exist: {trimmed}"));
        }
    }

    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let bundled = dir.join(&asset_name);
        if bundled.is_file() {
            return Ok((bundled, format!("bundled ({asset_name})")));
        }
    }

    let cache_dir = data_dir.join("cache");
    let _ = fs::create_dir_all(&cache_dir);
    let version = env!("CARGO_PKG_VERSION");
    let cached = cache_dir.join(format!("{asset_name}-v{version}"));
    if cached.is_file() {
        return Ok((cached, format!("cached v{version}")));
    }

    // Download from GitHub Releases (official repository only).
    let resp = http
        .get(LATEST_RELEASE_API)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", format!("agy-bridge/{version}"))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| format!("GitHub Releases lookup failed: {}", e.without_url()))?;

    if !resp.status().is_success() {
        return Err(format!(
            "GitHub Releases returned HTTP {}; set AGY_BRIDGE_LINUX_BIN to use a local Linux binary",
            resp.status().as_u16()
        ));
    }

    let release: GitHubRelease = resp
        .json()
        .await
        .map_err(|e| format!("invalid GitHub release metadata: {e}"))?;

    let asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| {
            format!(
                "latest release ({}) has no '{asset_name}' asset yet; build/publish a release with Linux binaries or set AGY_BRIDGE_LINUX_BIN",
                release.tag_name
            )
        })?;

    if !is_trusted_github_download(&asset.browser_download_url) {
        return Err("refusing untrusted GitHub asset download URL".to_owned());
    }

    let checksums_asset = release
        .assets
        .iter()
        .find(|a| is_checksums_filename(&a.name))
        .ok_or_else(|| {
            format!(
                "release ({}) is missing SHA256SUMS.txt; refusing unverified Linux binary download",
                release.tag_name
            )
        })?;
    if !is_trusted_github_download(&checksums_asset.browser_download_url) {
        return Err("refusing untrusted SHA256SUMS download URL".to_owned());
    }

    let safe_tag: String = release
        .tag_name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
        .collect();
    if safe_tag.is_empty() {
        return Err("invalid GitHub release tag name".to_owned());
    }
    let dest = cache_dir.join(format!("{asset_name}-{safe_tag}"));
    if dest.is_file() {
        return Ok((dest, format!("cached GitHub Release {}", release.tag_name)));
    }

    let gh_client = crate::updater::build_github_download_client()?;
    let expected_sha256 =
        fetch_expected_sha256(&gh_client, &checksums_asset.browser_download_url, &asset_name)
            .await?
            .ok_or_else(|| {
                format!("SHA256SUMS.txt does not contain an entry for {asset_name}")
            })?;

    let dl = tokio::time::timeout(
        Duration::from_secs(30),
        gh_client
            .get(&asset.browser_download_url)
            .header("User-Agent", format!("agy-bridge/{version}"))
            .send(),
    )
    .await
    .map_err(|_| "Linux binary download connection timed out".to_owned())?
    .map_err(|e| format!("Linux binary download failed: {}", e.without_url()))?;

    if !dl.status().is_success() {
        return Err(format!(
            "Linux binary download returned HTTP {}",
            dl.status().as_u16()
        ));
    }
    if !is_trusted_github_download(dl.url().as_str()) {
        return Err("Linux binary redirect pointed to untrusted host".to_owned());
    }
    if dl
        .content_length()
        .is_some_and(|len| len > MAX_LINUX_BIN_BYTES)
    {
        return Err("Linux binary download exceeds 100 MiB size limit; aborted".to_owned());
    }

    let nonce: u32 = rand::random();
    let tmp = cache_dir.join(format!(
        ".{asset_name}.{}.{nonce:08x}.download.tmp",
        std::process::id()
    ));
    let mut file = tokio::fs::File::create(&tmp)
        .await
        .map_err(|e| format!("failed creating cache file: {e}"))?;
    let mut stream = dl.bytes_stream();
    let mut header = Vec::with_capacity(20);
    let mut written: u64 = 0;
    #[cfg(windows)]
    let mut hasher = Sha256::new();
    let deadline = tokio::time::Instant::now() + DOWNLOAD_TOTAL_TIMEOUT;
    loop {
        let now = tokio::time::Instant::now();
        if now >= deadline {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err("Linux binary download exceeded 180s deadline; aborted".to_owned());
        }
        let chunk_timeout = Duration::from_secs(25).min(deadline.saturating_duration_since(now));
        let next_chunk = tokio::time::timeout(chunk_timeout, stream.next())
            .await
            .map_err(|_| "Linux binary download stalled (timed out)".to_owned());
        let bytes = match next_chunk {
            Ok(Some(Ok(b))) => b,
            Ok(Some(Err(e))) => {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(format!("download stream error: {}", e.without_url()));
            }
            Ok(None) => break,
            Err(err) => {
                drop(file);
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(err);
            }
        };
        let chunk_len = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        if written.saturating_add(chunk_len) > MAX_LINUX_BIN_BYTES {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err("Linux binary download exceeded 100 MiB size limit; aborted".to_owned());
        }
        if header.len() < 20 {
            let need = 20 - header.len();
            header.extend_from_slice(&bytes[..bytes.len().min(need)]);
        }
        #[cfg(windows)]
        hasher.update(&bytes);
        if let Err(e) = file.write_all(&bytes).await {
            drop(file);
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(format!("failed writing cache file: {e}"));
        }
        written += chunk_len;
    }
    if let Err(e) = file.flush().await {
        drop(file);
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(format!("failed flushing cache file: {e}"));
    }
    drop(file);

    if written < MIN_ELF_BYTES {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err("downloaded Linux binary is unexpectedly small; aborted".to_owned());
    }
    let mut probe_buf = vec![0_u8; usize::try_from(MIN_ELF_BYTES).unwrap_or(65_536)];
    let copy_len = header.len().min(probe_buf.len());
    probe_buf[..copy_len].copy_from_slice(&header[..copy_len]);
    if let Err(err) = validate_elf_binary(&probe_buf, arch) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(err);
    }

    #[cfg(windows)]
    let computed_sha256 = hex::encode(hasher.finalize());
    #[cfg(not(windows))]
    let computed_sha256 = match compute_file_sha256_unix(&tmp).await {
        Ok(hash) => hash,
        Err(err) => {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(err);
        }
    };
    if !computed_sha256.eq_ignore_ascii_case(&expected_sha256) {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err("downloaded Linux binary SHA-256 checksum mismatch; aborted".to_owned());
    }

    if let Err(e) = tokio::fs::rename(&tmp, &dest).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(format!("failed finalizing cached binary: {e}"));
    }

    let _ = prune_cached_linux_binaries(&cache_dir, &asset_name, &dest, MAX_CACHED_BINARIES_PER_ARCH);

    Ok((dest, format!("GitHub Release {}", release.tag_name)))
}

#[cfg(not(windows))]
async fn compute_file_sha256_unix(path: &Path) -> std::result::Result<String, String> {
    let candidates: &[(&str, &[&str])] = &[
        ("sha256sum", &["--"]),
        ("shasum", &["-a", "256", "--"]),
    ];
    let mut last_err = String::new();
    for (tool, args) in candidates {
        let mut cmd = Command::new(tool);
        cmd.args(*args)
            .arg(path)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        match tokio::time::timeout(Duration::from_secs(30), cmd.output()).await {
            Ok(Ok(out)) if out.status.success() => {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if let Some(hash) = stdout.split_whitespace().next()
                    && hash.len() == 64
                    && hash.bytes().all(|b| b.is_ascii_hexdigit())
                {
                    return Ok(hash.to_ascii_lowercase());
                }
                return Err(format!("{tool} returned unexpected output"));
            }
            Ok(Ok(out)) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                last_err = format!("{tool} failed: {}", stderr.trim());
            }
            Ok(Err(err)) if err.kind() == std::io::ErrorKind::NotFound => {
                last_err = format!("{tool} not found");
            }
            Ok(Err(err)) => {
                last_err = format!("failed running {tool}: {err}");
            }
            Err(_) => {
                last_err = format!("{tool} timed out");
            }
        }
    }
    Err(format!(
        "cannot verify Linux binary SHA-256 ({last_err}); aborted"
    ))
}

fn prune_cached_linux_binaries(
    cache_dir: &Path,
    asset_name: &str,
    keep_path: &Path,
    keep_count: usize,
) -> usize {
    let prefix = format!("{asset_name}-");
    let Ok(entries) = fs::read_dir(cache_dir) else {
        return 0;
    };
    let mut matches: Vec<(std::time::SystemTime, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            if !path.is_file() {
                return None;
            }
            let name = entry.file_name().to_str()?.to_owned();
            if !name.starts_with(&prefix) {
                return None;
            }
            let mtime = entry
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            Some((mtime, path))
        })
        .collect();

    // Always keep `keep_path` first, then the newest remaining entries up to `keep_count`.
    matches.sort_by(|a, b| {
        let a_keep = a.1 == keep_path;
        let b_keep = b.1 == keep_path;
        b_keep.cmp(&a_keep).then_with(|| b.0.cmp(&a.0))
    });

    let mut removed = 0usize;
    for (_, path) in matches.into_iter().skip(keep_count) {
        if path != keep_path && fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    removed
}

struct SshOutput {
    stdout: String,
}

async fn run_ssh_command(
    target: &ParsedSshTarget,
    remote_cmd: &str,
    stdin_bytes: &[u8],
    timeout_dur: Duration,
) -> std::result::Result<SshOutput, String> {
    let ssh_bin = resolve_ssh_binary().ok_or_else(|| {
        "OpenSSH client ('ssh') not found in PATH or Windows System32\\OpenSSH".to_owned()
    })?;

    let mut cmd = Command::new(&ssh_bin);
    cmd.args([
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=5",
        "-o",
        "ServerAliveCountMax=2",
        "-o",
        "ForwardAgent=no",
        "-o",
        "ForwardX11=no",
        "-o",
        "RemoteCommand=none",
        "-o",
        "ControlMaster=no",
        "-o",
        "ControlPath=none",
    ]);
    if let Some(port) = target.port {
        cmd.args(["-p", &port.to_string()]);
    }
    cmd.args(["--", &target.destination, remote_cmd]);
    cmd.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);

    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to start ssh ({}): {e}", ssh_bin.display()))?;

    let payload = stdin_bytes.to_vec();
    let writer = child.stdin.take().map(|mut stdin| {
        tokio::spawn(async move {
            let _ = stdin.write_all(&payload).await;
            let _ = stdin.shutdown().await;
        })
    });

    let output = match tokio::time::timeout(timeout_dur, child.wait_with_output()).await {
        Ok(res) => res.map_err(|e| format!("ssh wait failed: {e}"))?,
        Err(_) => {
            if let Some(h) = writer {
                h.abort();
            }
            return Err(format!(
                "SSH command timed out after {}s",
                timeout_dur.as_secs()
            ));
        }
    };

    if let Some(h) = writer {
        let _ = h.await;
    }

    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_owned();

    if !output.status.success() {
        let lower = stderr.to_ascii_lowercase();
        if lower.contains("permission denied") || lower.contains("publickey") {
            return Err(format!(
                "SSH authentication failed (key-based login or ssh-agent required): {stderr}"
            ));
        }
        if lower.contains("host key verification failed") {
            return Err(format!(
                "SSH host key not trusted yet — connect once in a terminal to accept it: {stderr}"
            ));
        }
        let code = output
            .status
            .code()
            .map_or_else(|| "signal".to_owned(), |c| c.to_string());
        let detail = if stderr.is_empty() {
            format!("ssh exited with {code}")
        } else {
            stderr
        };
        return Err(detail);
    }

    Ok(SshOutput { stdout })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::config::{AuthStyle, RemoteConfig};

    #[test]
    fn parse_ssh_target_validates_destinations_and_blocks_option_injection() {
        assert_eq!(
            parse_ssh_target("my-vps").expect("alias"),
            ParsedSshTarget {
                destination: "my-vps".to_owned(),
                port: None
            }
        );
        assert_eq!(
            parse_ssh_target("ubuntu@10.0.0.5:2222").expect("user@host:port"),
            ParsedSshTarget {
                destination: "ubuntu@10.0.0.5".to_owned(),
                port: Some(2222)
            }
        );
        assert_eq!(
            parse_ssh_target("root@[::1]:2200").expect("ipv6"),
            ParsedSshTarget {
                destination: "root@::1".to_owned(),
                port: Some(2200)
            }
        );
        assert_eq!(
            parse_ssh_target("[2001:db8::1]").expect("bare ipv6"),
            ParsedSshTarget {
                destination: "2001:db8::1".to_owned(),
                port: None
            }
        );

        assert!(parse_ssh_target("").is_err());
        assert!(parse_ssh_target("bad[::1]").is_err());
        assert!(parse_ssh_target("[::1").is_err());
        assert!(parse_ssh_target("[-Ffoo]").is_err());
        assert!(parse_ssh_target("user@-foo").is_err());
        assert!(parse_ssh_target("@host").is_err());
        assert!(parse_ssh_target("user@").is_err());
        assert!(parse_ssh_target("a@b@c").is_err());
        assert!(parse_ssh_target("-oProxyCommand=calc").is_err());
        assert!(parse_ssh_target("host; rm -rf /").is_err());
        assert!(parse_ssh_target("host name").is_err());
        assert!(parse_ssh_target("host:0").is_err());
        assert!(parse_ssh_target("host:99999").is_err());
    }

    #[test]
    fn parse_ssh_config_hosts_skips_wildcards_and_extracts_metadata() {
        let cfg = r#"
# comment
Host *
  ServerAliveInterval 60

Host prod-box gpu-1 *.internal !blocked
  HostName 203.0.113.10
  User deploy
  Port 2222

Match host foo
  User bar

Host staging
  HostName=staging.example.com
"#;
        let hosts = parse_ssh_config_hosts(cfg);
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0].host, "prod-box");
        assert_eq!(hosts[0].hostname.as_deref(), Some("203.0.113.10"));
        assert_eq!(hosts[0].user.as_deref(), Some("deploy"));
        assert_eq!(hosts[0].port, Some(2222));
        assert_eq!(hosts[1].host, "gpu-1");
        assert_eq!(hosts[2].host, "staging");
        assert_eq!(hosts[2].hostname.as_deref(), Some("staging.example.com"));
        assert_eq!(hosts[2].user, None);
    }

    #[test]
    fn parse_antigravity_recent_ssh_hosts_reads_json_string_entries() {
        let raw = r#"{
            "ssh.recentConnections": "[{\"host\":\"dev-linux\"},{\"host\":\"ubuntu@10.0.0.2:2222\"}]",
            "ssh.recentHosts": "[\"dev-linux\",\"legacy-host\"]"
        }"#;
        let hosts = parse_antigravity_recent_ssh_hosts(raw);
        assert_eq!(hosts, vec!["dev-linux", "ubuntu@10.0.0.2:2222", "legacy-host"]);
    }

    #[test]
    fn prepare_remote_config_strips_desktop_visuals_and_flags_loopback_providers() {
        let mut cfg = BridgeConfig {
            auto_hook_antigravity: true,
            ..BridgeConfig::default()
        };
        cfg.wallpaper.enabled = true;
        cfg.wallpaper.filename = Some("bg.png".to_owned());
        cfg.chat_effects.mascot_enabled = true;
        cfg.chat_effects.mascot_filename = Some("m.gif".to_owned());
        cfg.remotes = vec![
            RemoteConfig {
                id: "local".to_owned(),
                name: "Local CPA".to_owned(),
                enabled: true,
                base_url: "http://127.0.0.1:8317/v1beta".to_owned(),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-1".to_owned(),
                custom_headers: BTreeMap::new(),
            },
            RemoteConfig {
                id: "vps".to_owned(),
                name: "Cloud CPA".to_owned(),
                enabled: true,
                base_url: "https://api.example.com/v1beta".to_owned(),
                auth_style: AuthStyle::GoogApiKey,
                api_key: "sk-2".to_owned(),
                custom_headers: BTreeMap::new(),
            },
        ];

        let (remote_cfg, warnings) = prepare_remote_config(&cfg, 41990);
        assert!(!remote_cfg.auto_hook_antigravity);
        assert!(!remote_cfg.wallpaper.enabled);
        assert!(remote_cfg.wallpaper.filename.is_none());
        assert!(!remote_cfg.chat_effects.mascot_enabled);
        assert_eq!(remote_cfg.server.host, "127.0.0.1");
        assert_eq!(remote_cfg.server.port, 41990);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("Local CPA"));
    }

    #[test]
    fn parse_probe_output_decodes_linux_state() {
        let out = "\
OS=Linux\n\
ARCH=x86_64\n\
BRIDGE_INSTALLED=1\n\
BRIDGE_VERSION=agy-bridge 1.0.13\n\
BRIDGE_RUNNING=1\n\
ENV_HOOKED=1\n\
LS_RUNNING=1\n\
LS_HOOKED=0\n\
SYSTEMD_USER=0\n";
        let probe = parse_probe_output("dev-box", 41990, out);
        assert!(probe.reachable);
        assert!(probe.supported);
        assert_eq!(probe.os.as_deref(), Some("Linux"));
        assert_eq!(probe.arch.as_deref(), Some("x86_64"));
        assert!(probe.bridge_installed);
        assert_eq!(probe.bridge_version.as_deref(), Some("1.0.13"));
        assert!(probe.bridge_running);
        assert!(probe.env_hooked);
        assert!(probe.ls_running);
        assert!(!probe.ls_hooked);
        assert!(!probe.has_systemd_user);
    }

    #[test]
    fn setup_script_honors_endpoint_hook_flags_and_uses_atomic_rc_replace() {
        let script_default = build_setup_service_and_env_script(41990, false, false, true);
        assert!(script_default.contains(r#"export CLOUD_CODE_URL="$URL""#));
        assert!(script_default.contains(r#"export BAICODE_MANAGEMENT_ENDPOINT_URL="$URL""#));
        assert!(script_default.contains(r#"export GOOGLE_GEMINI_BASE_URL="$URL""#));
        assert!(!script_default.contains("AICODE_ENDPOINT_URL"));
        assert!(script_default.contains(r#"export BAICODE_PREDICTION_ENDPOINT_URL="$URL""#));
        assert!(script_default.contains("cp -p \"$DEST_FILE\" \"$TMP_FILE\""));
        assert!(script_default.contains("mv -f \"$TMP_FILE\" \"$DEST_FILE\""));
        assert!(!script_default.contains("cat \"$TMP_FILE\" > \"$TARGET_FILE\""));

        let script_aicode = build_setup_service_and_env_script(41990, true, true, false);
        assert!(script_aicode.contains(r#"export CLOUD_CODE_URL="$URL""#));
        assert!(script_aicode.contains(r#"export BAICODE_MANAGEMENT_ENDPOINT_URL="$URL""#));
        assert!(script_aicode.contains(r#"export GOOGLE_GEMINI_BASE_URL="$URL""#));
        assert!(script_aicode.contains(r#"export AICODE_ENDPOINT_URL="$URL""#));
        assert!(!script_aicode.contains("BAICODE_PREDICTION_ENDPOINT_URL"));
        assert!(script_aicode.contains("RESTART_LS=1"));

        let uninstall = build_uninstall_script();
        assert!(uninstall.contains("cp -p \"$DEST_FILE\" \"$TMP_FILE\""));
        assert!(uninstall.contains("mv -f \"$TMP_FILE\" \"$DEST_FILE\""));
        assert!(!uninstall.contains("cat \"$TMP_FILE\" > \"$TARGET_FILE\""));
    }

    #[test]
    fn prune_cached_linux_binaries_keeps_latest_two_per_arch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let p1 = dir.path().join("agy-bridge-linux-x86_64-v1.0.1");
        let p2 = dir.path().join("agy-bridge-linux-x86_64-v1.0.2");
        let p3 = dir.path().join("agy-bridge-linux-x86_64-v1.0.3");
        let other = dir.path().join("agy-bridge-linux-aarch64-v1.0.1");
        fs::write(&p1, b"1").expect("write p1");
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&p2, b"2").expect("write p2");
        std::thread::sleep(Duration::from_millis(20));
        fs::write(&p3, b"3").expect("write p3");
        fs::write(&other, b"arm").expect("write other");

        let removed = prune_cached_linux_binaries(dir.path(), "agy-bridge-linux-x86_64", &p3, 2);
        assert_eq!(removed, 1);
        assert!(!p1.exists());
        assert!(p2.exists());
        assert!(p3.exists());
        assert!(other.exists());
    }
}
