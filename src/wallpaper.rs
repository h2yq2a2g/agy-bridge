//! 0-patch Antigravity Desktop background image storage, CSS injector, and loopback CDP helper.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rand::RngCore;
use serde::Deserialize;
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;
use url::Url;

use crate::config::WallpaperConfig;
use crate::error::{BridgeError, Result};

/// Maximum accepted wallpaper upload size (`50 MiB`).
pub const MAX_WALLPAPER_BYTES: usize = 50 * 1024 * 1024;
const INLINE_DATA_URI_MAX: usize = 8 * 1024 * 1024;
/// Maximum accepted pre-rendered blurred wallpaper size (`8 MiB`).
pub const MAX_BLURRED_WALLPAPER_BYTES: usize = INLINE_DATA_URI_MAX;

const WALLPAPER_EXTENSIONS: &[&str] = &["png", "jpg", "webp", "gif", "mp4", "webm"];
const BLUR_EXTENSIONS: &[&str] = &["webp", "png", "jpg"];
const WALLPAPER_STYLE_ID: &str = "agy-bridge-wallpaper";
const WALLPAPER_VIDEO_ID: &str = "agy-bridge-wallpaper-video";
const WALLPAPER_BLUR_PREFIX: &str = "wallpaper_blur_";
const WALLPAPER_VIS_HANDLER: &str = "__agyBridgeWpVis";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CdpTarget {
    id: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    web_socket_debugger_url: Option<String>,
}

/// Map an accepted image or video MIME type to a canonical file extension.
#[must_use]
pub fn ext_for_mime(mime: &str) -> Option<&'static str> {
    let base = mime
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    match base.as_str() {
        "image/png" => Some("png"),
        "image/jpeg" | "image/jpg" => Some("jpg"),
        "image/webp" => Some("webp"),
        "image/gif" => Some("gif"),
        "video/mp4" => Some("mp4"),
        "video/webm" => Some("webm"),
        _ => None,
    }
}

/// Infer MIME type from a stored wallpaper filename.
#[must_use]
pub fn mime_for_filename(name: &str) -> &'static str {
    let lower = name.trim().to_ascii_lowercase();
    if lower.ends_with(".png") {
        "image/png"
    } else if lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        "image/jpeg"
    } else if lower.ends_with(".webp") {
        "image/webp"
    } else if lower.ends_with(".gif") {
        "image/gif"
    } else if lower.ends_with(".mp4") {
        "video/mp4"
    } else if lower.ends_with(".webm") {
        "video/webm"
    } else {
        "application/octet-stream"
    }
}

/// Return `true` when `name` refers to a looping video wallpaper (`MP4` or `WebM`).
#[must_use]
pub fn is_video_filename(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.ends_with(".mp4") || lower.ends_with(".webm")
}

/// Return `true` when `name` refers to a static raster image (`PNG`, `JPG`, `JPEG`, or `WebP`).
#[must_use]
pub fn is_static_image_filename(name: &str) -> bool {
    let lower = name.trim().to_ascii_lowercase();
    lower.ends_with(".png")
        || lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".webp")
}

/// Resolve a safe path inside `data_dir` for `filename`, rejecting path traversal.
#[must_use]
pub fn wallpaper_path(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    let trimmed = filename.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
    {
        return None;
    }
    Some(data_dir.join(trimmed))
}

fn matches_media_magic(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
        "jpg" => bytes.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP",
        "gif" => bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a"),
        "mp4" => bytes.len() >= 12 && &bytes[4..8] == b"ftyp",
        "webm" => bytes.starts_with(&[0x1A, 0x45, 0xDF, 0xA3]),
        _ => false,
    }
}

fn remove_blurred_variants(data_dir: &Path) {
    let Ok(entries) = fs::read_dir(data_dir) else {
        return;
    };
    for entry in entries.flatten() {
        if entry
            .file_name()
            .to_str()
            .is_some_and(|name| name.starts_with(WALLPAPER_BLUR_PREFIX))
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

fn remove_all_wallpaper_variants(data_dir: &Path) {
    for ext in WALLPAPER_EXTENSIONS {
        let candidate = data_dir.join(format!("wallpaper.{ext}"));
        let _ = fs::remove_file(candidate);
    }
    remove_blurred_variants(data_dir);
}

fn validate_media_payload(
    mime: &str,
    bytes: &[u8],
    max_bytes: usize,
    allowed_exts: &[&str],
    unsupported_msg: &str,
) -> Result<&'static str> {
    if bytes.is_empty() {
        return Err(BridgeError::InvalidConfig("media body is empty".to_owned()));
    }
    if bytes.len() > max_bytes {
        return Err(BridgeError::InvalidConfig(format!(
            "media exceeds {} MiB limit",
            max_bytes / (1024 * 1024)
        )));
    }
    let Some(ext) = ext_for_mime(mime).filter(|e| allowed_exts.contains(e)) else {
        return Err(BridgeError::InvalidConfig(unsupported_msg.to_owned()));
    };
    if !matches_media_magic(ext, bytes) {
        return Err(BridgeError::InvalidConfig(
            "media file signature does not match content type".to_owned(),
        ));
    }
    Ok(ext)
}

fn write_atomic_bytes(data_dir: &Path, filename: &str, bytes: &[u8]) -> Result<()> {
    let target = data_dir.join(filename);
    let tmp = data_dir.join(format!("{filename}.tmp"));
    fs::write(&tmp, bytes)?;
    if fs::rename(&tmp, &target).is_err() {
        let _ = fs::remove_file(&target);
        fs::rename(&tmp, &target)?;
    }
    Ok(())
}

/// Validate magic bytes and atomically save `bytes` as `wallpaper.<ext>` under `data_dir`.
///
/// # Errors
/// Returns [`BridgeError::InvalidConfig`] on unsupported format/empty/oversized payload,
/// or [`BridgeError::Io`] on disk write failure.
pub fn save_wallpaper_bytes(data_dir: &Path, mime: &str, bytes: &[u8]) -> Result<String> {
    let ext = validate_media_payload(
        mime,
        bytes,
        MAX_WALLPAPER_BYTES,
        WALLPAPER_EXTENSIONS,
        "unsupported media type (use PNG, JPG, WebP, GIF, MP4, or WebM)",
    )?;

    fs::create_dir_all(data_dir)?;
    remove_all_wallpaper_variants(data_dir);

    let filename = format!("wallpaper.{ext}");
    write_atomic_bytes(data_dir, &filename, bytes)?;
    Ok(filename)
}

/// Validate and atomically save a pre-rendered blurred copy (`wallpaper_blur_{blur_px}.{ext}`).
///
/// # Errors
/// Returns [`BridgeError::InvalidConfig`] when `blur_px` is `0` / `> 32` or the payload is invalid,
/// or [`BridgeError::Io`] on disk write failure.
pub fn save_blurred_wallpaper_bytes(
    data_dir: &Path,
    blur_px: u8,
    mime: &str,
    bytes: &[u8],
) -> Result<String> {
    if blur_px == 0 || blur_px > 32 {
        return Err(BridgeError::InvalidConfig(
            "blurPx must be between 1 and 32".to_owned(),
        ));
    }
    let ext = validate_media_payload(
        mime,
        bytes,
        MAX_BLURRED_WALLPAPER_BYTES,
        BLUR_EXTENSIONS,
        "unsupported blurred image type (use WebP, PNG, or JPG)",
    )?;

    fs::create_dir_all(data_dir)?;
    remove_blurred_variants(data_dir);

    let filename = format!("{WALLPAPER_BLUR_PREFIX}{blur_px}.{ext}");
    write_atomic_bytes(data_dir, &filename, bytes)?;
    Ok(filename)
}

/// Locate a cached pre-rendered blurred wallpaper file matching `blur_px` if present.
#[must_use]
pub fn find_blurred_wallpaper(data_dir: &Path, blur_px: u8) -> Option<(PathBuf, &'static str)> {
    if blur_px == 0 || blur_px > 32 {
        return None;
    }
    for ext in BLUR_EXTENSIONS {
        let name = format!("{WALLPAPER_BLUR_PREFIX}{blur_px}.{ext}");
        let path = data_dir.join(&name);
        if fs::metadata(&path)
            .ok()
            .is_some_and(|m| m.len() > 0 && m.len() <= MAX_BLURRED_WALLPAPER_BYTES as u64)
        {
            return Some((path, mime_for_filename(&name)));
        }
    }
    None
}

/// Remove stored wallpaper file(s) from `data_dir`.
pub fn delete_wallpaper_file(data_dir: &Path, filename: Option<&str>) {
    if let Some(name) = filename
        && let Some(path) = wallpaper_path(data_dir, name)
    {
        let _ = fs::remove_file(path);
    }
    remove_all_wallpaper_variants(data_dir);
}

fn filter_css(blur: u8) -> String {
    if blur > 0 {
        format!("blur({blur}px)")
    } else {
        "none".to_owned()
    }
}

/// Build the DOM JS expression that applies or removes the background style / video overlay.
#[must_use]
pub fn build_injection_js(cfg: &WallpaperConfig, data_dir: &Path, media_url: Option<&str>) -> String {
    let cleanup_video_and_vis = format!(
        "const v = document.getElementById('{WALLPAPER_VIDEO_ID}'); if (v) {{ try {{ v.pause(); }} catch (_) {{}} v.removeAttribute('src'); try {{ v.load(); }} catch (_) {{}} v.remove(); }} if (window.{WALLPAPER_VIS_HANDLER}) {{ document.removeEventListener('visibilitychange', window.{WALLPAPER_VIS_HANDLER}); delete window.{WALLPAPER_VIS_HANDLER}; }}"
    );
    let remove_js = format!(
        "(() => {{ const el = document.getElementById('{WALLPAPER_STYLE_ID}'); if (el) el.remove(); {cleanup_video_and_vis} }})()"
    );
    if !cfg.enabled {
        return remove_js;
    }
    let Some(filename) = cfg.filename.as_deref() else {
        return remove_js;
    };
    let Some(path) = wallpaper_path(data_dir, filename) else {
        return remove_js;
    };
    let Ok(meta) = fs::metadata(&path) else {
        return remove_js;
    };
    let file_len = meta.len();
    if file_len == 0 {
        return remove_js;
    }

    let opacity = f64::from(cfg.opacity.clamp(1, 80)) / 100.0;
    let blur = cfg.blur_px.min(32);

    if is_video_filename(filename) {
        let Some(video_src) = media_url else {
            return remove_js;
        };
        let (inset_css, size_css) = if blur > 0 {
            let pad = usize::from(blur) * 2;
            let pad2 = pad * 2;
            (
                format!("inset: -{pad}px !important;"),
                format!("width: calc(100vw + {pad2}px) !important;height: calc(100vh + {pad2}px) !important;"),
            )
        } else {
            (
                "inset: 0 !important;".to_owned(),
                "width: 100vw !important;height: 100vh !important;".to_owned(),
            )
        };
        let filter = filter_css(blur);
        return format!(
            r#"(() => {{
  const styleId = {style_id};
  const videoId = {video_id};
  const src = {src};
  let s = document.getElementById(styleId);
  if (!s) {{
    s = document.createElement('style');
    s.id = styleId;
    (document.head || document.documentElement).appendChild(s);
  }}
  let blend = 'screen';
  try {{
    const bg = getComputedStyle(document.body || document.documentElement).backgroundColor;
    const m = bg && bg.match(/\d+/g);
    if (m && m.length >= 3) {{
      const lum = 0.299 * +m[0] + 0.587 * +m[1] + 0.114 * +m[2];
      blend = lum < 128 ? 'screen' : 'multiply';
    }}
  }} catch (_) {{}}
  s.textContent = '#' + videoId + ' {{'
    + 'position: fixed !important;'
    + '{inset_css}'
    + '{size_css}'
    + 'max-width: none !important;'
    + 'max-height: none !important;'
    + 'margin: 0 !important;'
    + 'padding: 0 !important;'
    + 'border: 0 !important;'
    + 'object-fit: cover !important;'
    + 'z-index: 2147483640 !important;'
    + 'pointer-events: none !important;'
    + 'contain: strict !important;'
    + 'transform: translateZ(0) !important;'
    + 'opacity: ' + {opacity:.2} + ' !important;'
    + 'filter: {filter} !important;'
    + 'mix-blend-mode: ' + blend + ' !important;'
    + '}}';
  let v = document.getElementById(videoId);
  if (!v) {{
    v = document.createElement('video');
    v.id = videoId;
    v.autoplay = true;
    v.loop = true;
    v.muted = true;
    v.playsInline = true;
    v.disablePictureInPicture = true;
    v.setAttribute('aria-hidden', 'true');
    document.documentElement.appendChild(v);
  }}
  if (v.dataset.agySrc !== src) {{
    v.dataset.agySrc = src;
    v.src = src;
  }}
  if (!window.{vis_handler}) {{
    window.{vis_handler} = () => {{
      const vid = document.getElementById(videoId);
      if (!vid) return;
      if (document.hidden) {{
        try {{ vid.pause(); }} catch (_) {{}}
      }} else {{
        const p = vid.play();
        if (p && typeof p.catch === 'function') p.catch(() => {{}});
      }}
    }};
    document.addEventListener('visibilitychange', window.{vis_handler});
  }}
  if (document.hidden) {{
    try {{ v.pause(); }} catch (_) {{}}
  }} else {{
    const p = v.play();
    if (p && typeof p.catch === 'function') p.catch(() => {{}});
  }}
}})()"#,
            style_id = json!(WALLPAPER_STYLE_ID),
            video_id = json!(WALLPAPER_VIDEO_ID),
            src = json!(video_src),
            vis_handler = WALLPAPER_VIS_HANDLER,
            inset_css = inset_css,
            size_css = size_css,
            opacity = opacity,
            filter = filter,
        );
    }

    let (bg_url, effective_blur) = if blur > 0
        && is_static_image_filename(filename)
        && let Some((blur_path, blur_mime)) = find_blurred_wallpaper(data_dir, blur)
        && let Ok(blur_bytes) = fs::read(&blur_path)
        && !blur_bytes.is_empty()
    {
        (
            format!("data:{blur_mime};base64,{}", STANDARD.encode(&blur_bytes)),
            0,
        )
    } else if file_len <= INLINE_DATA_URI_MAX as u64 || media_url.is_none() {
        let Ok(bytes) = fs::read(&path) else {
            return remove_js;
        };
        if bytes.is_empty() {
            return remove_js;
        }
        let mime = mime_for_filename(filename);
        (format!("data:{mime};base64,{}", STANDARD.encode(&bytes)), blur)
    } else {
        (media_url.unwrap_or("").to_owned(), blur)
    };

    let inset_css = if effective_blur > 0 {
        let eff_pad = usize::from(effective_blur) * 2;
        format!("inset: -{eff_pad}px !important;")
    } else {
        "inset: 0 !important;".to_owned()
    };
    let filter = filter_css(effective_blur);

    format!(
        r#"(() => {{
  const id = {id};
  {cleanup_video_and_vis}
  let s = document.getElementById(id);
  if (!s) {{
    s = document.createElement('style');
    s.id = id;
    (document.head || document.documentElement).appendChild(s);
  }}
  let blend = 'screen';
  try {{
    const bg = getComputedStyle(document.body || document.documentElement).backgroundColor;
    const m = bg && bg.match(/\d+/g);
    if (m && m.length >= 3) {{
      const lum = 0.299 * +m[0] + 0.587 * +m[1] + 0.114 * +m[2];
      blend = lum < 128 ? 'screen' : 'multiply';
    }}
  }} catch (_) {{}}
  s.textContent = 'html::after {{'
    + 'content: "" !important;'
    + 'position: fixed !important;'
    + '{inset_css}'
    + 'max-width: none !important;'
    + 'max-height: none !important;'
    + 'z-index: 2147483640 !important;'
    + 'pointer-events: none !important;'
    + 'contain: strict !important;'
    + 'transform: translateZ(0) !important;'
    + 'background-image: url(' + {url} + ') !important;'
    + 'background-size: cover !important;'
    + 'background-position: center !important;'
    + 'background-repeat: no-repeat !important;'
    + 'opacity: ' + {opacity:.2} + ' !important;'
    + 'filter: {filter} !important;'
    + 'mix-blend-mode: ' + blend + ' !important;'
    + '}}';
}})()"#,
        id = json!(WALLPAPER_STYLE_ID),
        cleanup_video_and_vis = cleanup_video_and_vis,
        inset_css = inset_css,
        url = json!(bg_url),
        opacity = opacity,
        filter = filter,
    )
}

fn encode_client_text_frame(payload: &[u8], mask: [u8; 4]) -> Vec<u8> {
    let len = payload.len();
    let header_len = if len < 126 {
        2
    } else if len <= usize::from(u16::MAX) {
        4
    } else {
        10
    };
    let mut out = Vec::with_capacity(header_len + 4 + len);
    out.push(0x81); // FIN + text frame
    if len < 126 {
        #[allow(clippy::cast_possible_truncation)]
        out.push(0x80 | (len as u8));
    } else if len <= usize::from(u16::MAX) {
        out.push(0x80 | 126);
        #[allow(clippy::cast_possible_truncation)]
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x80 | 127);
        out.extend_from_slice(&(len as u64).to_be_bytes());
    }
    out.extend_from_slice(&mask);
    for (idx, &b) in payload.iter().enumerate() {
        out.push(b ^ mask[idx & 3]);
    }
    out
}

fn validate_loopback_ws_url(ws_url: &str) -> std::result::Result<(String, u16, String), String> {
    let parsed = Url::parse(ws_url).map_err(|e| format!("invalid ws url: {e}"))?;
    if parsed.scheme() != "ws" {
        return Err("only ws:// scheme is permitted for loopback CDP".to_owned());
    }
    let Some(host) = parsed.host_str() else {
        return Err("missing CDP host".to_owned());
    };
    if !matches!(host, "127.0.0.1" | "localhost") {
        return Err(format!("refusing non-loopback CDP host {host}"));
    }
    let port = parsed
        .port()
        .ok_or_else(|| "missing CDP port".to_owned())?;
    let mut path = parsed.path().to_owned();
    if path.is_empty() {
        path.push('/');
    }
    if let Some(q) = parsed.query() {
        path.push('?');
        path.push_str(q);
    }
    let host_header = format!("{host}:{port}");
    Ok((host_header, port, path))
}

/// Evaluate a JavaScript `expression` on one loopback CDP target over RFC-6455 WebSocket.
///
/// # Errors
/// Returns an error if the URL is non-loopback or the CDP handshake/write fails.
pub async fn send_cdp_evaluate(ws_url: &str, expression: &str) -> std::result::Result<(), String> {
    let (host_header, port, path) = validate_loopback_ws_url(ws_url)?;
    let addr = format!("127.0.0.1:{port}");
    let mut stream = timeout(Duration::from_secs(3), TcpStream::connect(&addr))
        .await
        .map_err(|_| "CDP connect timeout".to_owned())?
        .map_err(|e| format!("CDP connect failed: {e}"))?;

    let mut key_raw = [0_u8; 16];
    rand::thread_rng().fill_bytes(&mut key_raw);
    let sec_key = STANDARD.encode(key_raw);

    let handshake = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_header}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {sec_key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    timeout(Duration::from_secs(3), stream.write_all(handshake.as_bytes()))
        .await
        .map_err(|_| "CDP handshake write timeout".to_owned())?
        .map_err(|e| format!("CDP handshake write failed: {e}"))?;

    let mut resp_buf = Vec::with_capacity(1024);
    let mut tmp = [0_u8; 512];
    let header_end = loop {
        let n = timeout(Duration::from_secs(3), stream.read(&mut tmp))
            .await
            .map_err(|_| "CDP handshake read timeout".to_owned())?
            .map_err(|e| format!("CDP handshake read failed: {e}"))?;
        if n == 0 {
            return Err("CDP closed during handshake".to_owned());
        }
        resp_buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = resp_buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
        if resp_buf.len() > 16 * 1024 {
            return Err("CDP handshake response too large".to_owned());
        }
    };

    let status_line = String::from_utf8_lossy(&resp_buf[..header_end]);
    if !status_line.starts_with("HTTP/1.1 101") && !status_line.starts_with("HTTP/1.0 101") {
        let first = status_line.lines().next().unwrap_or("");
        return Err(format!("CDP upgrade rejected: {first}"));
    }

    let cdp_msg = json!({
        "id": 1,
        "method": "Runtime.evaluate",
        "params": {
            "expression": expression,
            "returnByValue": false
        }
    })
    .to_string();
    let mut mask = [0_u8; 4];
    rand::thread_rng().fill_bytes(&mut mask);
    let frame = encode_client_text_frame(cdp_msg.as_bytes(), mask);

    timeout(Duration::from_secs(5), stream.write_all(&frame))
        .await
        .map_err(|_| "CDP frame write timeout".to_owned())?
        .map_err(|e| format!("CDP frame write failed: {e}"))?;

    // Wait briefly so Chromium processes the evaluation before we close the socket.
    if resp_buf.len() == header_end {
        let mut ack = [0_u8; 256];
        let _ = timeout(Duration::from_secs(2), stream.read(&mut ack)).await;
    }
    let close_mask = [0_u8; 4];
    let _ = stream
        .write_all(&[0x88, 0x80, close_mask[0], close_mask[1], close_mask[2], close_mask[3]])
        .await;
    let _ = stream.shutdown().await;
    Ok(())
}

fn is_injectable_target_url(url: &str) -> bool {
    let lower = url.trim().to_ascii_lowercase();
    !lower.is_empty()
        && !lower.starts_with("devtools://")
        && !lower.starts_with("chrome-extension://")
        && !lower.starts_with("about:")
        && !lower.starts_with("data:")
}

/// Poll `http://127.0.0.1:{cdp_port}/json/list` and inject `js` into any changed page target.
///
/// # Errors
/// Returns an error if `/json/list` cannot be reached or decoded.
pub async fn sync_cdp_targets(
    http: &reqwest::Client,
    cdp_port: u16,
    js: &str,
    rev: u64,
    applied: &mut HashMap<String, (String, u64)>,
) -> std::result::Result<usize, String> {
    let list_url = format!("http://127.0.0.1:{cdp_port}/json/list");
    let resp = http
        .get(&list_url)
        .timeout(Duration::from_secs(2))
        .send()
        .await
        .map_err(|e| format!("CDP /json/list failed: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("CDP /json/list HTTP {}", resp.status().as_u16()));
    }
    let targets: Vec<CdpTarget> = resp
        .json()
        .await
        .map_err(|e| format!("CDP /json/list decode failed: {e}"))?;

    let mut live_ids = std::collections::HashSet::with_capacity(targets.len());
    let mut injected = 0usize;
    for target in targets {
        if target.kind != "page" || !is_injectable_target_url(&target.url) {
            continue;
        }
        let Some(ws_url) = target.web_socket_debugger_url.as_deref() else {
            continue;
        };
        live_ids.insert(target.id.clone());
        let needs_eval = applied
            .get(&target.id)
            .is_none_or(|(prev_url, prev_rev)| prev_url != &target.url || *prev_rev != rev);
        if !needs_eval {
            continue;
        }
        if send_cdp_evaluate(ws_url, js).await.is_ok() {
            applied.insert(target.id, (target.url, rev));
            injected += 1;
        }
    }
    applied.retain(|id, _| live_ids.contains(id));
    Ok(injected)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use tokio::net::TcpListener;

    #[test]
    fn validates_image_magic_bytes_and_saves_safely() {
        let dir = tempfile::tempdir().expect("tempdir");

        assert!(save_wallpaper_bytes(dir.path(), "image/png", b"").is_err());
        assert!(save_wallpaper_bytes(dir.path(), "image/svg+xml", b"<svg/>").is_err());
        assert!(save_wallpaper_bytes(dir.path(), "image/png", b"not-a-png").is_err());

        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        let saved_png = save_wallpaper_bytes(dir.path(), "image/png", &png).expect("save png");
        assert_eq!(saved_png, "wallpaper.png");
        assert!(dir.path().join("wallpaper.png").is_file());

        // Replacing with JPG cleans old PNG file.
        let jpg = [0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10];
        let saved_jpg = save_wallpaper_bytes(dir.path(), "image/jpeg", &jpg).expect("save jpg");
        assert_eq!(saved_jpg, "wallpaper.jpg");
        assert!(!dir.path().join("wallpaper.png").exists());
        assert!(dir.path().join("wallpaper.jpg").is_file());

        // Replacing with MP4 and WebM validates container signatures.
        assert!(save_wallpaper_bytes(dir.path(), "video/mp4", b"not-an-mp4-container").is_err());
        let mp4 = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00";
        let saved_mp4 = save_wallpaper_bytes(dir.path(), "video/mp4", mp4).expect("save mp4");
        assert_eq!(saved_mp4, "wallpaper.mp4");
        assert!(!dir.path().join("wallpaper.jpg").exists());
        assert!(is_video_filename(&saved_mp4));

        let webm = [0x1A, 0x45, 0xDF, 0xA3, 0x9F, 0x42, 0x86, 0x81];
        let saved_webm = save_wallpaper_bytes(dir.path(), "video/webm", &webm).expect("save webm");
        assert_eq!(saved_webm, "wallpaper.webm");
        assert!(!dir.path().join("wallpaper.mp4").exists());
        assert!(is_video_filename(&saved_webm));

        assert!(wallpaper_path(dir.path(), "../secret.txt").is_none());
        assert!(wallpaper_path(dir.path(), "sub/wallpaper.webm").is_none());
        assert!(wallpaper_path(dir.path(), &saved_webm).is_some());

        delete_wallpaper_file(dir.path(), Some(&saved_webm));
        assert!(!dir.path().join("wallpaper.webm").exists());
    }

    #[test]
    fn builds_apply_and_remove_injection_scripts() {
        let dir = tempfile::tempdir().expect("tempdir");
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4];
        let filename = save_wallpaper_bytes(dir.path(), "image/png", &png).expect("save png");

        let cfg = WallpaperConfig {
            enabled: true,
            filename: Some(filename.clone()),
            opacity: 25,
            blur_px: 6,
        };
        let apply_js = build_injection_js(&cfg, dir.path(), None);
        assert!(apply_js.contains("agy-bridge-wallpaper"));
        assert!(apply_js.contains("data:image/png;base64,"));
        assert!(apply_js.contains("0.25"));
        assert!(apply_js.contains("filter: blur(6px) !important;"));
        assert!(apply_js.contains("inset: -12px !important;"));
        assert!(apply_js.contains("max-width: none !important;"));
        assert!(apply_js.contains("max-height: none !important;"));
        assert!(apply_js.contains("contain: strict !important;"));
        assert!(apply_js.contains("transform: translateZ(0) !important;"));

        let zero_blur_cfg = WallpaperConfig {
            blur_px: 0,
            ..cfg.clone()
        };
        let zero_blur_js = build_injection_js(&zero_blur_cfg, dir.path(), None);
        assert!(zero_blur_js.contains("filter: none !important;"));
        assert!(zero_blur_js.contains("inset: 0 !important;"));
        assert!(!zero_blur_js.contains("inset: -24px"));

        let webp = b"RIFF\x10\x00\x00\x00WEBPVP8 ";
        let blur_name = save_blurred_wallpaper_bytes(dir.path(), 6, "image/webp", webp).expect("save blur");
        assert_eq!(blur_name, "wallpaper_blur_6.webp");
        let preblurred_js = build_injection_js(&cfg, dir.path(), None);
        assert!(preblurred_js.contains("data:image/webp;base64,"));
        assert!(preblurred_js.contains("filter: none !important;"));
        assert!(preblurred_js.contains("inset: 0 !important;"));
        assert!(!preblurred_js.contains("filter: blur(6px)"));

        let gif = b"GIF89a\x01\x00\x01\x00";
        let gif_name = save_wallpaper_bytes(dir.path(), "image/gif", gif).expect("save gif");
        assert!(!is_static_image_filename(&gif_name));
        assert!(find_blurred_wallpaper(dir.path(), 6).is_none());

        let mp4 = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00";
        let video_name = save_wallpaper_bytes(dir.path(), "video/mp4", mp4).expect("save mp4");
        let video_cfg = WallpaperConfig {
            enabled: true,
            filename: Some(video_name),
            opacity: 30,
            blur_px: 0,
        };
        let media_url = "http://127.0.0.1:24190/wallpaper-media?k=abc&v=2";
        let video_js = build_injection_js(&video_cfg, dir.path(), Some(media_url));
        assert!(video_js.contains(WALLPAPER_VIDEO_ID));
        assert!(video_js.contains(media_url));
        assert!(video_js.contains("v.dataset.agySrc !== src"));
        assert!(video_js.contains("visibilitychange"));
        assert!(video_js.contains(WALLPAPER_VIS_HANDLER));
        assert!(video_js.contains("filter: none !important;"));
        assert!(video_js.contains("inset: 0 !important;"));
        assert!(video_js.contains("max-width: none !important;"));
        assert!(video_js.contains("max-height: none !important;"));
        assert!(video_js.contains("0.30"));

        let blurred_video_cfg = WallpaperConfig {
            blur_px: 4,
            ..video_cfg.clone()
        };
        let blurred_video_js = build_injection_js(&blurred_video_cfg, dir.path(), Some(media_url));
        assert!(blurred_video_js.contains("inset: -8px !important;"));
        assert!(blurred_video_js.contains("width: calc(100vw + 16px) !important;"));
        assert!(blurred_video_js.contains("height: calc(100vh + 16px) !important;"));
        assert!(blurred_video_js.contains("max-width: none !important;"));
        assert!(blurred_video_js.contains("max-height: none !important;"));

        let disabled_cfg = WallpaperConfig {
            enabled: false,
            ..video_cfg
        };
        let remove_js = build_injection_js(&disabled_cfg, dir.path(), Some(media_url));
        assert!(remove_js.contains("el.remove()"));
        assert!(remove_js.contains("v.remove()"));
        assert!(remove_js.contains("removeEventListener('visibilitychange'"));
        assert!(!remove_js.contains("data:image/png;base64,"));
    }

    #[test]
    fn blurred_wallpaper_cache_validates_and_cleans_on_upload_or_delete() {
        let dir = tempfile::tempdir().expect("tempdir");
        let png = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        let orig = save_wallpaper_bytes(dir.path(), "image/png", &png).expect("save png");

        assert!(save_blurred_wallpaper_bytes(dir.path(), 0, "image/webp", b"RIFF1234WEBP").is_err());
        assert!(save_blurred_wallpaper_bytes(dir.path(), 33, "image/webp", b"RIFF1234WEBP").is_err());
        assert!(save_blurred_wallpaper_bytes(dir.path(), 8, "video/mp4", b"\x00\x00\x00\x18ftypmp42").is_err());

        let webp1 = b"RIFF\x10\x00\x00\x00WEBPVP8 ";
        save_blurred_wallpaper_bytes(dir.path(), 8, "image/webp", webp1).expect("save blur 8");
        assert!(find_blurred_wallpaper(dir.path(), 8).is_some());

        // Saving blur at new radius removes the older cached blur file.
        save_blurred_wallpaper_bytes(dir.path(), 12, "image/png", &png).expect("save blur 12");
        assert!(find_blurred_wallpaper(dir.path(), 8).is_none());
        assert!(!dir.path().join("wallpaper_blur_8.webp").exists());
        assert_eq!(
            find_blurred_wallpaper(dir.path(), 12).map(|(p, m)| (p.file_name().expect("name").to_os_string(), m)),
            Some((std::ffi::OsString::from("wallpaper_blur_12.png"), "image/png"))
        );

        // Deleting wallpaper removes stale blurred variants too.
        delete_wallpaper_file(dir.path(), Some(&orig));
        assert!(find_blurred_wallpaper(dir.path(), 12).is_none());
        assert!(!dir.path().join("wallpaper_blur_12.png").exists());
    }

    #[test]
    fn encodes_rfc6455_masked_frames_for_small_medium_and_large_payloads() {
        let mask = [0x12, 0x34, 0x56, 0x78];

        let small = vec![b'a'; 10];
        let f_small = encode_client_text_frame(&small, mask);
        assert_eq!(f_small[0], 0x81);
        assert_eq!(f_small[1], 0x80 | 10);
        assert_eq!(f_small.len(), 2 + 4 + 10);

        let medium = vec![b'b'; 300];
        let f_med = encode_client_text_frame(&medium, mask);
        assert_eq!(f_med[1], 0x80 | 126);
        assert_eq!(u16::from_be_bytes([f_med[2], f_med[3]]), 300);
        assert_eq!(f_med.len(), 4 + 4 + 300);

        let large = vec![b'c'; 70_000];
        let f_large = encode_client_text_frame(&large, mask);
        assert_eq!(f_large[1], 0x80 | 127);
        assert_eq!(
            u64::from_be_bytes(f_large[2..10].try_into().expect("8 bytes")),
            70_000
        );
        assert_eq!(f_large.len(), 10 + 4 + 70_000);
    }

    #[tokio::test]
    async fn send_cdp_evaluate_roundtrip_over_loopback_ws() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();

        let server = tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.expect("accept");
            let mut req_buf = Vec::new();
            let mut tmp = [0_u8; 512];
            loop {
                let n = sock.read(&mut tmp).await.expect("read handshake");
                if n == 0 {
                    break;
                }
                req_buf.extend_from_slice(&tmp[..n]);
                if req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let handshake_resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: dummy\r\n\r\n";
            sock.write_all(handshake_resp.as_bytes())
                .await
                .expect("write 101");

            let mut hdr = [0_u8; 2];
            sock.read_exact(&mut hdr).await.expect("frame hdr");
            assert_eq!(hdr[0], 0x81);
            let mut len = usize::from(hdr[1] & 0x7F);
            if len == 126 {
                let mut ext = [0_u8; 2];
                sock.read_exact(&mut ext).await.expect("ext16");
                len = usize::from(u16::from_be_bytes(ext));
            }
            let mut mask = [0_u8; 4];
            sock.read_exact(&mut mask).await.expect("mask");
            let mut masked = vec![0_u8; len];
            sock.read_exact(&mut masked).await.expect("payload");
            let unmasked: Vec<u8> = masked
                .iter()
                .enumerate()
                .map(|(i, b)| b ^ mask[i & 3])
                .collect();
            let parsed: Value = serde_json::from_slice(&unmasked).expect("cdp json");
            assert_eq!(parsed["method"], "Runtime.evaluate");
            assert_eq!(parsed["params"]["expression"], "window.__test = 1");

            let ack_payload = br#"{"id":1,"result":{}}"#;
            #[allow(clippy::cast_possible_truncation)]
            let mut ack_frame = vec![0x81, ack_payload.len() as u8];
            ack_frame.extend_from_slice(ack_payload);
            let _ = sock.write_all(&ack_frame).await;
        });

        let ws_url = format!("ws://127.0.0.1:{port}/devtools/page/TEST1");
        send_cdp_evaluate(&ws_url, "window.__test = 1")
            .await
            .expect("cdp eval ok");
        server.await.expect("server join");

        assert!(
            send_cdp_evaluate("ws://example.com:9222/devtools/page/1", "1")
                .await
                .is_err()
        );
    }
}
