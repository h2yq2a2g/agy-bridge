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

use crate::config::{ChatEffectsConfig, ChatParticlePreset, WallpaperConfig};
use crate::error::{BridgeError, Result};

/// Maximum accepted wallpaper upload size (`50 MiB`).
pub const MAX_WALLPAPER_BYTES: usize = 50 * 1024 * 1024;
const INLINE_DATA_URI_MAX: usize = 8 * 1024 * 1024;
/// Maximum accepted pre-rendered blurred wallpaper size (`8 MiB`).
pub const MAX_BLURRED_WALLPAPER_BYTES: usize = INLINE_DATA_URI_MAX;

pub const WALLPAPER_EXTENSIONS: &[&str] = &["png", "apng", "jpg", "webp", "gif", "mp4", "webm"];
const BLUR_EXTENSIONS: &[&str] = &["webp", "png", "jpg"];
const WALLPAPER_STYLE_ID: &str = "agy-bridge-wallpaper";
const WALLPAPER_VIDEO_ID: &str = "agy-bridge-wallpaper-video";
const WALLPAPER_BLUR_PREFIX: &str = "wallpaper_blur_";
const WALLPAPER_VIS_HANDLER: &str = "__agyBridgeWpVis";
const CHAT_FX_STYLE_ID: &str = "agy-bridge-chat-fx-style";
const CHAT_FX_CLASS: &str = "agy-bridge-chat-fx";
const CHAT_CANVAS_CLASS: &str = "agy-bridge-chat-canvas";
const CHAT_MASCOT_WRAP_CLASS: &str = "agy-bridge-mascot-wrap";
const CHAT_MASCOT_HOP_CLASS: &str = "agy-bridge-mascot-hop";
const CHAT_MASCOT_MEDIA_CLASS: &str = "agy-bridge-mascot-media";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct CdpTarget {
    id: String,
    #[serde(default, rename = "type")]
    kind: String,
    #[serde(default)]
    title: String,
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
        "image/apng" => Some("apng"),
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
    } else if lower.ends_with(".apng") {
        "image/apng"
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

/// Return `true` when `filename` strictly matches `<stem>.<ext>` with an allowed media extension.
#[must_use]
pub fn is_valid_prefixed_asset_filename(stem: &str, filename: &str) -> bool {
    let trimmed = filename.trim();
    let Some(ext) = trimmed
        .strip_prefix(stem)
        .and_then(|rest| rest.strip_prefix('.'))
    else {
        return false;
    };
    WALLPAPER_EXTENSIONS.contains(&ext)
}

/// Resolve a strictly validated `wallpaper.<ext>` path inside `data_dir`.
#[must_use]
pub fn wallpaper_asset_path(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    let trimmed = filename.trim();
    if !is_valid_prefixed_asset_filename("wallpaper", trimmed) {
        return None;
    }
    Some(data_dir.join(trimmed))
}

/// Resolve a strictly validated `mascot.<ext>` path inside `data_dir`.
#[must_use]
pub fn mascot_asset_path(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    let trimmed = filename.trim();
    if !is_valid_prefixed_asset_filename("mascot", trimmed) {
        return None;
    }
    Some(data_dir.join(trimmed))
}

/// Resolve a safe path inside `data_dir` for a strict `wallpaper.<ext>` or `mascot.<ext>` asset.
#[cfg(test)]
#[must_use]
pub fn wallpaper_path(data_dir: &Path, filename: &str) -> Option<PathBuf> {
    wallpaper_asset_path(data_dir, filename).or_else(|| mascot_asset_path(data_dir, filename))
}

fn matches_media_magic(ext: &str, bytes: &[u8]) -> bool {
    match ext {
        "png" | "apng" => bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]),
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

fn remove_prefixed_media_variants(data_dir: &Path, stem: &str, keep_filename: Option<&str>) {
    for ext in WALLPAPER_EXTENSIONS {
        let name = format!("{stem}.{ext}");
        if keep_filename == Some(name.as_str()) {
            continue;
        }
        let candidate = data_dir.join(name);
        let _ = fs::remove_file(candidate);
    }
}

fn remove_all_wallpaper_variants(data_dir: &Path, keep_filename: Option<&str>) {
    remove_prefixed_media_variants(data_dir, "wallpaper", keep_filename);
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
    let nonce: u32 = rand::random();
    let tmp = data_dir.join(format!(".{filename}.{}.{nonce:08x}.tmp", std::process::id()));
    fs::write(&tmp, bytes)?;
    if fs::rename(&tmp, &target).is_err() {
        let _ = fs::remove_file(&target);
        if let Err(err) = fs::rename(&tmp, &target) {
            let _ = fs::remove_file(&tmp);
            return Err(err.into());
        }
    }
    Ok(())
}

fn save_prefixed_media_asset(data_dir: &Path, stem: &str, mime: &str, bytes: &[u8]) -> Result<String> {
    let ext = validate_media_payload(
        mime,
        bytes,
        MAX_WALLPAPER_BYTES,
        WALLPAPER_EXTENSIONS,
        "unsupported media type (use PNG, APNG, JPG, WebP, GIF, MP4, or WebM)",
    )?;

    fs::create_dir_all(data_dir)?;
    let filename = format!("{stem}.{ext}");
    write_atomic_bytes(data_dir, &filename, bytes)?;
    if stem == "wallpaper" {
        remove_all_wallpaper_variants(data_dir, Some(&filename));
    } else {
        remove_prefixed_media_variants(data_dir, stem, Some(&filename));
    }
    Ok(filename)
}

/// Validate magic bytes and atomically save `bytes` as `wallpaper.<ext>` under `data_dir`.
///
/// # Errors
/// Returns [`BridgeError::InvalidConfig`] on unsupported format/empty/oversized payload,
/// or [`BridgeError::Io`] on disk write failure.
pub fn save_wallpaper_bytes(data_dir: &Path, mime: &str, bytes: &[u8]) -> Result<String> {
    save_prefixed_media_asset(data_dir, "wallpaper", mime, bytes)
}

/// Validate magic bytes and atomically save `bytes` as `mascot.<ext>` under `data_dir`.
///
/// # Errors
/// Returns [`BridgeError::InvalidConfig`] on unsupported format/empty/oversized payload,
/// or [`BridgeError::Io`] on disk write failure.
pub fn save_mascot_bytes(data_dir: &Path, mime: &str, bytes: &[u8]) -> Result<String> {
    save_prefixed_media_asset(data_dir, "mascot", mime, bytes)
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
pub fn delete_wallpaper_file(data_dir: &Path, _filename: Option<&str>) {
    remove_all_wallpaper_variants(data_dir, None);
}

/// Remove stored mascot file(s) from `data_dir`.
pub fn delete_mascot_file(data_dir: &Path, _filename: Option<&str>) {
    remove_prefixed_media_variants(data_dir, "mascot", None);
}

fn filter_css(blur: u8) -> String {
    if blur > 0 {
        format!("blur({blur}px)")
    } else {
        "none".to_owned()
    }
}

/// Build the combined DOM JS expression for desktop background and chat mascot/particles.
#[must_use]
pub fn build_injection_js(
    cfg: &WallpaperConfig,
    chat: &ChatEffectsConfig,
    data_dir: &Path,
    media_url: Option<&str>,
    mascot_media_url: Option<&str>,
) -> String {
    let wallpaper_js = build_wallpaper_js(cfg, data_dir, media_url);
    let chat_js = build_chat_effects_js(chat, data_dir, mascot_media_url);
    format!("(() => {{ {wallpaper_js}; {chat_js}; }})()")
}

fn build_wallpaper_js(cfg: &WallpaperConfig, data_dir: &Path, media_url: Option<&str>) -> String {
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
    let Some(path) = wallpaper_asset_path(data_dir, filename) else {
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

fn particle_preset_str(preset: ChatParticlePreset) -> &'static str {
    match preset {
        ChatParticlePreset::Native => "native",
        ChatParticlePreset::Off => "off",
        ChatParticlePreset::Sakura => "sakura",
        ChatParticlePreset::Fireflies => "fireflies",
        ChatParticlePreset::Stars => "stars",
        ChatParticlePreset::Snow => "snow",
    }
}

fn build_chat_effects_js(
    chat: &ChatEffectsConfig,
    data_dir: &Path,
    mascot_media_url: Option<&str>,
) -> String {
    let preset_str = particle_preset_str(chat.particle_preset);
    let has_particles = !matches!(
        chat.particle_preset,
        ChatParticlePreset::Native | ChatParticlePreset::Off
    );
    let hide_native = chat.particle_preset != ChatParticlePreset::Native;

    let mascot_info = if chat.mascot_enabled
        && let Some(name) = chat.mascot_filename.as_deref()
        && let Some(path) = mascot_asset_path(data_dir, name)
        && fs::metadata(&path).ok().is_some_and(|m| m.len() > 0)
        && let Some(url) = mascot_media_url
    {
        Some((url.to_owned(), is_video_filename(name)))
    } else {
        None
    };

    if !hide_native && mascot_info.is_none() {
        return format!(
            "(() => {{ try {{ window.__agyBridgeChatCleanup?.(false); }} catch (_) {{}} const s = document.getElementById('{CHAT_FX_STYLE_ID}'); if (s) s.remove(); }})()"
        );
    }

    let size_px = chat.mascot_size_px.clamp(36, 220);
    let pos_x = chat.mascot_pos_x.min(100);
    let offset_y = chat.mascot_offset_y.clamp(-40, 60);
    let flip = if chat.mascot_flip_x { "-1" } else { "1" };

    let hide_css = if hide_native {
        r#"[data-testid="holiday-snow-overlay"], [data-testid="holiday-frost-overlay"] { display: none !important; } "#
    } else {
        ""
    };

    let css_text = format!(
        "{hide_css}\
.{CHAT_FX_CLASS} {{ position: absolute !important; inset: 0 !important; z-index: 3 !important; pointer-events: none !important; overflow: visible !important; }}\
.{CHAT_CANVAS_CLASS} {{ position: absolute !important; left: -16px !important; top: -116px !important; pointer-events: none !important; display: block !important; contain: strict !important; }}\
.{CHAT_MASCOT_WRAP_CLASS} {{ position: absolute !important; bottom: calc(100% + {offset_y}px) !important; left: {pos_x}% !important; transform: translateX(-{pos_x}%) scaleX({flip}) !important; pointer-events: none !important; z-index: 4 !important; user-select: none !important; }}\
.{CHAT_MASCOT_HOP_CLASS}.is-hop {{ animation: agy-bridge-mascot-hop 320ms cubic-bezier(0.22, 1, 0.36, 1) !important; }}\
@keyframes agy-bridge-mascot-hop {{ 0% {{ transform: translateY(0) scaleY(1); }} 40% {{ transform: translateY(-7px) scaleY(1.03); }} 100% {{ transform: translateY(0) scaleY(1); }} }}\
.{CHAT_MASCOT_MEDIA_CLASS} {{ height: {size_px}px !important; width: auto !important; max-width: none !important; max-height: none !important; object-fit: contain !important; display: block !important; pointer-events: none !important; user-select: none !important; contain: layout style !important; }}"
    );

    let cfg_json = json!({
        "preset": preset_str,
        "hasParticles": has_particles,
        "density": chat.particle_density.clamp(10, 100),
        "speed": chat.particle_speed.clamp(30, 200),
        "color": chat.particle_color.trim(),
        "mascotSrc": mascot_info.as_ref().map(|(u, _)| u.as_str()),
        "mascotIsVideo": mascot_info.as_ref().is_some_and(|(_, v)| *v),
        "reactTyping": chat.mascot_react_typing,
    });

    format!(
        r#"(() => {{
  const styleId = {style_id};
  const fxClass = {fx_class};
  const canvasClass = {canvas_class};
  const mascotWrapClass = {mascot_wrap_class};
  const mascotHopClass = {mascot_hop_class};
  const mascotMediaClass = {mascot_media_class};
  const cssText = {css_text};
  window.__agyBridgeChatCfg = {cfg_json};

  let stEl = document.getElementById(styleId);
  if (!stEl) {{
    stEl = document.createElement('style');
    stEl.id = styleId;
    (document.head || document.documentElement).appendChild(stEl);
  }}
  if (stEl.textContent !== cssText) stEl.textContent = cssText;

  if (!window.__agyBridgeChatRuntime) {{
    const boxes = new Map();
    let mutObs = null;
    let mutScheduled = false;
    let visBound = false;

    const hexToRgb = (hex) => {{
      const s = String(hex || '').trim();
      if (!/^#[0-9a-fA-F]{{6}}$/.test(s)) return null;
      return parseInt(s.slice(1, 3), 16) + ',' + parseInt(s.slice(3, 5), 16) + ',' + parseInt(s.slice(5, 7), 16);
    }};

    const palettes = {{
      sakura: ['255,183,197', '255,158,181', '255,214,224'],
      fireflies: ['255,224,102', '184,242,138', '255,244,180'],
      stars: ['226,232,255', '255,244,184', '186,230,253'],
      snow: ['234,244,255', '210,232,255'],
    }};

    const targetCount = (preset, density) => {{
      const d = Math.max(10, Math.min(100, density || 55)) / 100;
      if (preset === 'fireflies') return Math.round(8 + d * 24);
      if (preset === 'snow') return Math.round(12 + d * 42);
      return Math.round(10 + d * 34);
    }};

    const makeParticle = (w, h, preset, rgbList, randomY) => {{
      const rgb = rgbList[Math.floor(Math.random() * rgbList.length)] || '255,255,255';
      const y = randomY ? Math.random() * (h - 14) : (preset === 'fireflies' || preset === 'stars' ? h - 18 : -8);
      if (preset === 'sakura') {{
        return {{
          x: Math.random() * w, y, rgb,
          r: 3 + Math.random() * 3.2,
          vx: 10 + Math.random() * 14,
          vy: 18 + Math.random() * 18,
          ph: Math.random() * Math.PI * 2,
          rot: Math.random() * Math.PI * 2,
          vrot: (Math.random() - 0.5) * 2.2,
          a: 0.45 + Math.random() * 0.4,
        }};
      }}
      if (preset === 'fireflies') {{
        return {{
          x: 12 + Math.random() * Math.max(20, w - 24),
          y: randomY ? 12 + Math.random() * (h - 24) : h - 16,
          rgb,
          r: 1.6 + Math.random() * 2.2,
          vx: (Math.random() - 0.5) * 18,
          vy: -(8 + Math.random() * 16),
          ph: Math.random() * Math.PI * 2,
          vrot: 1.4 + Math.random() * 2,
          a: 0.4 + Math.random() * 0.5,
        }};
      }}
      if (preset === 'stars') {{
        return {{
          x: 10 + Math.random() * Math.max(20, w - 20),
          y: randomY ? 8 + Math.random() * (h - 22) : h - 16,
          rgb,
          r: 2 + Math.random() * 3,
          vx: (Math.random() - 0.5) * 8,
          vy: -(4 + Math.random() * 8),
          ph: Math.random() * Math.PI * 2,
          vrot: 2 + Math.random() * 3,
          rot: Math.random() * Math.PI,
          a: 0.45 + Math.random() * 0.45,
        }};
      }}
      return {{
        x: Math.random() * w, y, rgb,
        r: 1.4 + Math.random() * 2.2,
        vx: (Math.random() - 0.5) * 10,
        vy: 16 + Math.random() * 20,
        ph: Math.random() * Math.PI * 2,
        a: 0.35 + Math.random() * 0.45,
      }};
    }};

    const stopRaf = (rec) => {{
      if (rec.raf) {{
        window.cancelAnimationFrame(rec.raf);
        rec.raf = 0;
      }}
      rec.lastTick = 0;
    }};

    const drawParticle = (ctx, p, preset, alpha) => {{
      ctx.globalAlpha = Math.max(0, Math.min(1, alpha));
      if (preset === 'sakura') {{
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rot);
        ctx.fillStyle = 'rgb(' + p.rgb + ')';
        ctx.beginPath();
        ctx.ellipse(0, 0, p.r, p.r * 0.58, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.restore();
      }} else if (preset === 'fireflies') {{
        ctx.fillStyle = 'rgb(' + p.rgb + ')';
        ctx.globalAlpha = Math.max(0, Math.min(1, alpha * 0.25));
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r * 3.1, 0, Math.PI * 2);
        ctx.fill();
        ctx.globalAlpha = Math.max(0, Math.min(1, alpha));
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }} else if (preset === 'stars') {{
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rot);
        ctx.fillStyle = 'rgb(' + p.rgb + ')';
        const s = p.r;
        ctx.beginPath();
        ctx.moveTo(0, -s);
        ctx.quadraticCurveTo(0, 0, s, 0);
        ctx.quadraticCurveTo(0, 0, 0, s);
        ctx.quadraticCurveTo(0, 0, -s, 0);
        ctx.quadraticCurveTo(0, 0, 0, -s);
        ctx.fill();
        ctx.restore();
      }} else {{
        ctx.fillStyle = 'rgb(' + p.rgb + ')';
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.r, 0, Math.PI * 2);
        ctx.fill();
      }}
    }};

    const ensureLoop = (rec) => {{
      const cfg = window.__agyBridgeChatCfg || {{}};
      if (!cfg.hasParticles || !rec.canvas || !rec.visible || document.hidden || !rec.box.isConnected) {{
        stopRaf(rec);
        return;
      }}
      if (rec.raf) return;
      const step = (now) => {{
        rec.raf = 0;
        const c = window.__agyBridgeChatCfg || {{}};
        if (!c.hasParticles || !rec.canvas || !rec.visible || document.hidden || !rec.box.isConnected) {{
          rec.lastTick = 0;
          return;
        }}
        if (rec.lastDraw && now - rec.lastDraw < 30) {{
          rec.raf = window.requestAnimationFrame(step);
          return;
        }}
        const dt = rec.lastTick ? Math.min(0.05, (now - rec.lastTick) / 1000) : 0.016;
        rec.lastTick = now;
        rec.lastDraw = now;

        const w = rec.cw;
        const h = rec.ch;
        if (w > 0 && h > 0 && rec.ctx) {{
          const customRgb = hexToRgb(c.color);
          const rgbList = customRgb ? [customRgb] : (palettes[c.preset] || palettes.snow);
          const seedKey = c.preset + '|' + c.density + '|' + (customRgb || '');
          if (rec.seedKey !== seedKey) {{
            rec.seedKey = seedKey;
            const n = targetCount(c.preset, c.density);
            rec.particles = Array.from({{ length: n }}, () => makeParticle(w, h, c.preset, rgbList, true));
          }}
          const spd = Math.max(0.3, Math.min(2, (c.speed || 100) / 100));
          const ctx = rec.ctx;
          ctx.clearRect(0, 0, w, h);

          const bottomEdge = h - 10;
          for (let i = 0; i < rec.particles.length; i++) {{
            const p = rec.particles[i];
            const sway = Math.sin((now / 1000) * 1.4 + p.ph) * 10;
            p.x += (p.vx + sway * (c.preset === 'sakura' ? 0.6 : 0.3)) * spd * dt;
            p.y += p.vy * spd * dt;
            if (p.vrot !== undefined && (c.preset === 'sakura' || c.preset === 'stars')) {{
              p.rot = (p.rot || 0) + p.vrot * spd * dt;
            }}
            const outOfBounds = (c.preset === 'fireflies' || c.preset === 'stars')
              ? (p.y < -10 || p.x < -12 || p.x > w + 12)
              : (p.y > bottomEdge || p.x > w + 14 || p.x < -14);
            if (outOfBounds) {{
              rec.particles[i] = makeParticle(w, h, c.preset, rgbList, false);
              continue;
            }}
            const topFade = Math.min(1, Math.max(0, p.y / 18));
            const botFade = Math.min(1, Math.max(0, (bottomEdge - p.y) / 18));
            const pulse = (c.preset === 'fireflies' || c.preset === 'stars')
              ? 0.35 + 0.65 * (0.5 + 0.5 * Math.sin((now / 1000) * p.vrot + p.ph))
              : 1;
            drawParticle(ctx, p, c.preset, p.a * topFade * botFade * pulse);
          }}

          for (let i = rec.puffs.length - 1; i >= 0; i--) {{
            const q = rec.puffs[i];
            q.life += dt;
            if (q.life >= q.max) {{
              rec.puffs.splice(i, 1);
              continue;
            }}
            q.vy += 45 * dt;
            q.x += q.vx * dt;
            q.y += q.vy * dt;
            drawParticle(ctx, q, c.preset, (1 - q.life / q.max) * 0.85);
          }}
          ctx.globalAlpha = 1;
        }}
        rec.raf = window.requestAnimationFrame(step);
      }};
      rec.raf = window.requestAnimationFrame(step);
    }};

    const spawnPuffs = (rec, count) => {{
      const c = window.__agyBridgeChatCfg || {{}};
      if (!c.hasParticles || !rec.visible || document.hidden || rec.cw <= 0) return;
      const customRgb = hexToRgb(c.color);
      const rgbList = customRgb ? [customRgb] : (palettes[c.preset] || palettes.snow);
      for (let i = 0; i < count; i++) {{
        if (rec.puffs.length >= 45) rec.puffs.shift();
        rec.puffs.push({{
          x: rec.cw * (0.15 + Math.random() * 0.7),
          y: rec.ch - 14,
          rgb: rgbList[Math.floor(Math.random() * rgbList.length)] || '255,255,255',
          r: 1.8 + Math.random() * 2.5,
          vx: (Math.random() - 0.5) * 60,
          vy: -(32 + Math.random() * 44),
          rot: Math.random() * Math.PI,
          life: 0,
          max: 0.65 + Math.random() * 0.45,
        }});
      }}
    }};

    const resizeCanvas = (rec) => {{
      if (!rec.canvas) return;
      const cw = rec.box.clientWidth;
      if (cw <= 0) return;
      const w = cw + 32;
      const h = 120;
      const dpr = Math.min(2, window.devicePixelRatio || 1);
      if (rec.cw !== w || rec.dpr !== dpr) {{
        rec.cw = w;
        rec.ch = h;
        rec.dpr = dpr;
        rec.canvas.width = Math.round(w * dpr);
        rec.canvas.height = Math.round(h * dpr);
        rec.canvas.style.width = w + 'px';
        rec.canvas.style.height = h + 'px';
        const ctx = rec.canvas.getContext('2d');
        if (ctx) {{
          ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
          rec.ctx = ctx;
        }}
        rec.seedKey = '';
      }}
    }};

    const teardownRec = (box, rec) => {{
      stopRaf(rec);
      try {{ rec.ro?.disconnect(); }} catch (_) {{}}
      try {{ rec.io?.disconnect(); }} catch (_) {{}}
      if (rec.onInput) {{
        box.removeEventListener('input', rec.onInput, true);
        box.removeEventListener('keydown', rec.onKeyDown, true);
      }}
      if (rec.mascotMedia && rec.mascotMedia.tagName === 'VIDEO') {{
        try {{ rec.mascotMedia.pause(); }} catch (_) {{}}
        rec.mascotMedia.removeAttribute('src');
        try {{ rec.mascotMedia.load(); }} catch (_) {{}}
      }}
      try {{ rec.fx.remove(); }} catch (_) {{}}
      boxes.delete(box);
    }};

    const sync = () => {{
      const cfg = window.__agyBridgeChatCfg || {{}};
      for (const [box, rec] of [...boxes.entries()]) {{
        if (!box.isConnected) teardownRec(box, rec);
      }}
      if (!cfg.hasParticles && !cfg.mascotSrc) {{
        for (const [box, rec] of [...boxes.entries()]) teardownRec(box, rec);
        return;
      }}

      const found = new Set(document.querySelectorAll('.surface-composer, [id="antigravity.agentSidePanelInputBox"]'));
      for (const [box, rec] of [...boxes.entries()]) {{
        if (!found.has(box)) teardownRec(box, rec);
      }}

      for (const box of found) {{
        let rec = boxes.get(box);
        if (!rec) {{
          if (getComputedStyle(box).position === 'static') box.style.position = 'relative';
          const fx = document.createElement('div');
          fx.className = fxClass;
          fx.setAttribute('aria-hidden', 'true');
          box.appendChild(fx);
          rec = {{
            box, fx,
            canvas: null, ctx: null, cw: 0, ch: 120, dpr: 1,
            mascotWrap: null, mascotHop: null, mascotMedia: null,
            visible: true, raf: 0, lastTick: 0, lastDraw: 0, lastReact: 0,
            seedKey: '', particles: [], puffs: [], ro: null, io: null,
            onInput: null, onKeyDown: null,
          }};
          rec.onInput = () => {{
            const now = performance.now();
            if (now - rec.lastReact < 140) return;
            rec.lastReact = now;
            const c = window.__agyBridgeChatCfg || {{}};
            if (c.reactTyping && rec.mascotHop) {{
              rec.mascotHop.classList.remove('is-hop');
              void rec.mascotHop.offsetWidth;
              rec.mascotHop.classList.add('is-hop');
            }}
            spawnPuffs(rec, 3);
          }};
          rec.onKeyDown = (ev) => {{
            if (ev.key === 'Enter' && !ev.shiftKey) spawnPuffs(rec, 10);
          }};
          box.addEventListener('input', rec.onInput, true);
          box.addEventListener('keydown', rec.onKeyDown, true);
          rec.ro = new ResizeObserver(() => resizeCanvas(rec));
          rec.ro.observe(box);
          rec.io = new IntersectionObserver((entries) => {{
            const last = entries[entries.length - 1];
            rec.visible = !!(last && last.isIntersecting);
            ensureLoop(rec);
          }}, {{ rootMargin: '120px' }});
          rec.io.observe(box);
          boxes.set(box, rec);
        }}

        if (cfg.hasParticles) {{
          if (!rec.canvas) {{
            const cv = document.createElement('canvas');
            cv.className = canvasClass;
            cv.setAttribute('aria-hidden', 'true');
            rec.fx.appendChild(cv);
            rec.canvas = cv;
          }}
          resizeCanvas(rec);
          ensureLoop(rec);
        }} else if (rec.canvas) {{
          stopRaf(rec);
          rec.canvas.remove();
          rec.canvas = null;
          rec.ctx = null;
          rec.particles = [];
          rec.puffs = [];
        }}

        if (cfg.mascotSrc) {{
          if (!rec.mascotWrap) {{
            const wrap = document.createElement('div');
            wrap.className = mascotWrapClass;
            const hop = document.createElement('div');
            hop.className = mascotHopClass;
            wrap.appendChild(hop);
            rec.fx.appendChild(wrap);
            rec.mascotWrap = wrap;
            rec.mascotHop = hop;
          }}
          const wantTag = cfg.mascotIsVideo ? 'VIDEO' : 'IMG';
          if (!rec.mascotMedia || rec.mascotMedia.tagName !== wantTag) {{
            if (rec.mascotMedia) {{
              if (rec.mascotMedia.tagName === 'VIDEO') {{
                try {{ rec.mascotMedia.pause(); }} catch (_) {{}}
                rec.mascotMedia.removeAttribute('src');
                try {{ rec.mascotMedia.load(); }} catch (_) {{}}
              }}
              rec.mascotMedia.remove();
            }}
            const el = document.createElement(cfg.mascotIsVideo ? 'video' : 'img');
            el.className = mascotMediaClass;
            el.setAttribute('aria-hidden', 'true');
            if (cfg.mascotIsVideo) {{
              el.autoplay = true;
              el.loop = true;
              el.muted = true;
              el.playsInline = true;
              el.disablePictureInPicture = true;
            }} else {{
              el.alt = '';
              el.decoding = 'async';
            }}
            rec.mascotHop.appendChild(el);
            rec.mascotMedia = el;
          }}
          if (rec.mascotMedia.dataset.agySrc !== cfg.mascotSrc) {{
            rec.mascotMedia.dataset.agySrc = cfg.mascotSrc;
            rec.mascotMedia.src = cfg.mascotSrc;
          }}
          if (rec.mascotMedia.tagName === 'VIDEO') {{
            if (document.hidden) {{ try {{ rec.mascotMedia.pause(); }} catch (_) {{}} }}
            else {{ const p = rec.mascotMedia.play(); if (p && typeof p.catch === 'function') p.catch(() => {{}}); }}
          }}
        }} else if (rec.mascotWrap) {{
          if (rec.mascotMedia && rec.mascotMedia.tagName === 'VIDEO') {{
            try {{ rec.mascotMedia.pause(); }} catch (_) {{}}
            rec.mascotMedia.removeAttribute('src');
            try {{ rec.mascotMedia.load(); }} catch (_) {{}}
          }}
          rec.mascotWrap.remove();
          rec.mascotWrap = null;
          rec.mascotHop = null;
          rec.mascotMedia = null;
        }}
      }}
    }};

    const onVisibility = () => {{
      for (const [, rec] of boxes) {{
        ensureLoop(rec);
        if (rec.mascotMedia && rec.mascotMedia.tagName === 'VIDEO') {{
          if (document.hidden) {{ try {{ rec.mascotMedia.pause(); }} catch (_) {{}} }}
          else {{ const p = rec.mascotMedia.play(); if (p && typeof p.catch === 'function') p.catch(() => {{}}); }}
        }}
      }}
    }};

    if (document.body) {{
      mutObs = new MutationObserver(() => {{
        if (mutScheduled) return;
        mutScheduled = true;
        window.requestAnimationFrame(() => {{
          mutScheduled = false;
          sync();
        }});
      }});
      mutObs.observe(document.body, {{ childList: true, subtree: true }});
    }}
    document.addEventListener('visibilitychange', onVisibility);
    visBound = true;

    window.__agyBridgeChatSync = sync;
    window.__agyBridgeChatCleanup = (keepStyle) => {{
      for (const [box, rec] of [...boxes.entries()]) teardownRec(box, rec);
      try {{ mutObs?.disconnect(); }} catch (_) {{}}
      mutObs = null;
      if (visBound) {{
        document.removeEventListener('visibilitychange', onVisibility);
        visBound = false;
      }}
      if (!keepStyle) {{
        const s = document.getElementById(styleId);
        if (s) s.remove();
      }}
      delete window.__agyBridgeChatRuntime;
      delete window.__agyBridgeChatSync;
      delete window.__agyBridgeChatCleanup;
    }};
    window.__agyBridgeChatRuntime = true;
  }}
  window.__agyBridgeChatSync();
}})()"#,
        style_id = json!(CHAT_FX_STYLE_ID),
        fx_class = json!(CHAT_FX_CLASS),
        canvas_class = json!(CHAT_CANVAS_CLASS),
        mascot_wrap_class = json!(CHAT_MASCOT_WRAP_CLASS),
        mascot_hop_class = json!(CHAT_MASCOT_HOP_CLASS),
        mascot_media_class = json!(CHAT_MASCOT_MEDIA_CLASS),
        css_text = json!(css_text),
        cfg_json = cfg_json,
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

fn sha1_digest(data: &[u8]) -> [u8; 20] {
    let mut h0: u32 = 0x6745_2301;
    let mut h1: u32 = 0xEFCD_AB89;
    let mut h2: u32 = 0x98BA_DCFE;
    let mut h3: u32 = 0x1032_5476;
    let mut h4: u32 = 0xC3D2_E1F0;

    let bit_len = u64::try_from(data.len()).unwrap_or(0).wrapping_mul(8);
    let mut msg = Vec::with_capacity(data.len() + 9 + (64 - (data.len() + 9) % 64) % 64);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0x00);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0_u32; 80];
        for (dst, src) in w[..16].iter_mut().zip(chunk.as_chunks::<4>().0) {
            *dst = u32::from_be_bytes(*src);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999_u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1_u32),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC_u32),
                _ => (b ^ c ^ d, 0xCA62_C1D6_u32),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0_u8; 20];
    for (dst, word) in out.as_chunks_mut::<4>().0.iter_mut().zip([h0, h1, h2, h3, h4]) {
        *dst = word.to_be_bytes();
    }
    out
}

fn ws_accept_key(sec_key: &str) -> String {
    const WS_GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
    let mut combined = String::with_capacity(sec_key.len() + WS_GUID.len());
    combined.push_str(sec_key.trim());
    combined.push_str(WS_GUID);
    STANDARD.encode(sha1_digest(combined.as_bytes()))
}

fn decode_server_text_frame(buf: &[u8]) -> Option<&[u8]> {
    if buf.len() < 2 {
        return None;
    }
    let opcode = buf[0] & 0x0F;
    let masked = (buf[1] & 0x80) != 0;
    if opcode != 0x01 || masked {
        return None;
    }
    let short_len = usize::from(buf[1] & 0x7F);
    let (payload_len, hdr_len): (usize, usize) = if short_len < 126 {
        (short_len, 2)
    } else if short_len == 126 {
        if buf.len() < 4 {
            return None;
        }
        (usize::from(u16::from_be_bytes([buf[2], buf[3]])), 4)
    } else {
        if buf.len() < 10 {
            return None;
        }
        let len_u64 = u64::from_be_bytes([
            buf[2], buf[3], buf[4], buf[5], buf[6], buf[7], buf[8], buf[9],
        ]);
        (usize::try_from(len_u64).ok()?, 10)
    };
    let end = hdr_len.checked_add(payload_len)?;
    buf.get(hdr_len..end)
}

fn validate_loopback_ws_url(ws_url: &str) -> std::result::Result<(String, String, String), String> {
    let parsed = Url::parse(ws_url).map_err(|e| format!("invalid ws url: {e}"))?;
    if parsed.scheme() != "ws" {
        return Err("only ws:// scheme is permitted for loopback CDP".to_owned());
    }
    let port = parsed
        .port()
        .ok_or_else(|| "missing CDP port".to_owned())?;
    let (connect_addr, host_header) = match parsed.host() {
        Some(url::Host::Domain(domain)) if domain.eq_ignore_ascii_case("localhost") => {
            (format!("127.0.0.1:{port}"), format!("{domain}:{port}"))
        }
        Some(url::Host::Ipv4(ip)) if ip.is_loopback() => {
            (format!("{ip}:{port}"), format!("{ip}:{port}"))
        }
        Some(url::Host::Ipv6(ip)) if ip.is_loopback() => {
            (format!("[{ip}]:{port}"), format!("[{ip}]:{port}"))
        }
        Some(other) => return Err(format!("refusing non-loopback CDP host {other}")),
        None => return Err("missing CDP host".to_owned()),
    };
    let mut path = parsed.path().to_owned();
    if path.is_empty() {
        path.push('/');
    }
    if let Some(q) = parsed.query() {
        path.push('?');
        path.push_str(q);
    }
    Ok((connect_addr, host_header, path))
}

/// Evaluate a JavaScript `expression` on one loopback CDP target over RFC-6455 WebSocket.
///
/// # Errors
/// Returns an error if the URL is non-loopback or the CDP handshake/write fails.
pub async fn send_cdp_evaluate(ws_url: &str, expression: &str) -> std::result::Result<(), String> {
    let (addr, host_header, path) = validate_loopback_ws_url(ws_url)?;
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

    let resp_headers = String::from_utf8_lossy(&resp_buf[..header_end]);
    let mut lines = resp_headers.split("\r\n");
    let status_line = lines.next().unwrap_or("");
    if !status_line.starts_with("HTTP/1.1 101") && !status_line.starts_with("HTTP/1.0 101") {
        return Err(format!("CDP upgrade rejected: {status_line}"));
    }
    let expected_accept = ws_accept_key(&sec_key);
    let mut accept_value = None;
    for line in lines {
        if let Some((name, val)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("sec-websocket-accept")
        {
            accept_value = Some(val.trim());
            break;
        }
    }
    match accept_value {
        Some(actual) if actual == expected_accept => {}
        Some(_) => return Err("CDP handshake invalid Sec-WebSocket-Accept".to_owned()),
        None => return Err("CDP handshake missing Sec-WebSocket-Accept".to_owned()),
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

    // Wait briefly so Chromium processes the evaluation and capture any exceptionDetails for debug logging.
    let mut ack_buf = Vec::with_capacity(512);
    let mut ack_chunk = [0_u8; 1024];
    let ack_deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while ack_buf.len() < 16 * 1024 {
        let Some(remaining) = ack_deadline.checked_duration_since(tokio::time::Instant::now()) else {
            break;
        };
        if remaining.is_zero() {
            break;
        }
        match timeout(remaining, stream.read(&mut ack_chunk)).await {
            Ok(Ok(0)) | Ok(Err(_)) | Err(_) => break,
            Ok(Ok(n)) => {
                ack_buf.extend_from_slice(&ack_chunk[..n]);
                if ack_buf.len() >= 2 && (ack_buf[0] & 0x0F) != 0x01 {
                    break;
                }
                if decode_server_text_frame(&ack_buf).is_some() {
                    break;
                }
            }
        }
    }
    if let Some(payload) = decode_server_text_frame(&ack_buf)
        && let Ok(val) = serde_json::from_slice::<serde_json::Value>(payload)
    {
        if let Some(exc) = val.get("result").and_then(|r| r.get("exceptionDetails")) {
            tracing::debug!(exception = %exc, "CDP Runtime.evaluate threw exceptionDetails");
        } else if let Some(err) = val.get("error") {
            tracing::debug!(error = %err, "CDP Runtime.evaluate returned error");
        }
    }
    let close_mask = [0_u8; 4];
    let _ = stream
        .write_all(&[0x88, 0x80, close_mask[0], close_mask[1], close_mask[2], close_mask[3]])
        .await;
    let _ = stream.shutdown().await;
    Ok(())
}

fn is_loopback_http_url(parsed: &Url) -> bool {
    if parsed.scheme() != "http" || parsed.port().is_none() {
        return false;
    }
    match parsed.host() {
        Some(url::Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => ip.is_loopback(),
        Some(url::Host::Ipv6(ip)) => ip.is_loopback(),
        None => false,
    }
}

fn is_antigravity_bundle_file_url(parsed: &Url) -> bool {
    if parsed.scheme() != "file" {
        return false;
    }
    let lower_path = parsed.path().to_ascii_lowercase();
    (lower_path.contains("/resources/app/") || lower_path.contains("/resources/app.asar/"))
        && (lower_path.ends_with(".html") || lower_path.ends_with(".htm"))
}

fn same_target_origin(a: &str, b: &str) -> bool {
    let (Ok(ua), Ok(ub)) = (Url::parse(a.trim()), Url::parse(b.trim())) else {
        return false;
    };
    if ua.scheme() != ub.scheme() {
        return false;
    }
    match ua.scheme() {
        "file" => ua.path().eq_ignore_ascii_case(ub.path()),
        _ => ua.host() == ub.host() && ua.port_or_known_default() == ub.port_or_known_default(),
    }
}

fn is_antigravity_title_token(segment: &str) -> bool {
    const GOOGLE_PREFIX: &str = "google ";
    const BRAND: &str = "antigravity";

    let mut trimmed = segment.trim();
    if let Some(gp) = trimmed.get(..GOOGLE_PREFIX.len())
        && gp.eq_ignore_ascii_case(GOOGLE_PREFIX)
    {
        trimmed = trimmed[GOOGLE_PREFIX.len()..].trim_start();
    }

    let Some(prefix) = trimmed.get(..BRAND.len()) else {
        return false;
    };
    if !prefix.eq_ignore_ascii_case(BRAND) {
        return false;
    }
    let rest = &trimmed[BRAND.len()..];
    if rest.is_empty() {
        return true;
    }
    // Allow trailing window qualifiers like "Antigravity [Administrator]" or "Antigravity (WSL)"
    // while rejecting unrelated titles like "Antigravity Control Panel" or "Antigravity Docs".
    let after_space = rest.trim_start();
    rest.len() > after_space.len()
        && (after_space.starts_with('[') || after_space.starts_with('('))
}

fn is_antigravity_window_title(title: &str) -> bool {
    let trimmed = title.trim();
    if is_antigravity_title_token(trimmed) {
        return true;
    }
    for sep in [" - ", " — ", " – ", " | ", " · "] {
        if let Some((_, suffix)) = trimmed.rsplit_once(sep)
            && is_antigravity_title_token(suffix)
        {
            return true;
        }
    }
    false
}

/// Return `true` only for Antigravity Desktop / IDE app shell pages, excluding built-in browser tabs
/// (external websites, local dev servers, local HTML files, and browser internal pages).
fn is_injectable_target(target: &CdpTarget, prev_applied_url: Option<&str>) -> bool {
    if target.kind != "page" {
        return false;
    }
    let trimmed_url = target.url.trim();
    let Ok(parsed) = Url::parse(trimmed_url) else {
        return false;
    };
    match parsed.scheme() {
        // VS Code-based Antigravity IDE workbench.
        "vscode-file" => parsed
            .host_str()
            .is_some_and(|h| h.eq_ignore_ascii_case("vscode-app")),
        // Standalone Antigravity Desktop serves its own UI on an ephemeral loopback HTTP port.
        "http" => {
            is_loopback_http_url(&parsed)
                && (is_antigravity_window_title(&target.title)
                    || prev_applied_url.is_some_and(|prev| same_target_origin(prev, trimmed_url)))
        }
        // Packaged Electron app shell loaded via custom `app://` protocol.
        "app" => {
            is_antigravity_window_title(&target.title)
                || prev_applied_url.is_some_and(|prev| same_target_origin(prev, trimmed_url))
        }
        // Packaged Electron workbench HTML under `.../resources/app/...` (excludes user `file://` pages).
        "file" => {
            is_antigravity_bundle_file_url(&parsed)
                && (is_antigravity_window_title(&target.title)
                    || prev_applied_url.is_some_and(|prev| same_target_origin(prev, trimmed_url)))
        }
        _ => false,
    }
}

/// Poll `http://127.0.0.1:{cdp_port}/json/list` and inject `js` into any changed Antigravity UI target.
///
/// Built-in browser tabs (external websites, local dev servers, local files, etc.) are intentionally skipped.
///
/// # Errors
/// Returns an error if `/json/list` cannot be reached or decoded.
pub async fn sync_cdp_targets(
    http: &reqwest::Client,
    cdp_port: u16,
    js: &str,
    rev: u64,
    applied: &mut HashMap<String, (String, u64)>,
) -> std::result::Result<(usize, usize), String> {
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
        let prev_url = applied.get(&target.id).map(|(url, _)| url.as_str());
        if !is_injectable_target(&target, prev_url) {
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
        match send_cdp_evaluate(ws_url, js).await {
            Ok(()) => {
                applied.insert(target.id, (target.url, rev));
                injected += 1;
            }
            Err(err) => {
                tracing::debug!(target_id = %target.id, error = %err, "CDP evaluate failed");
            }
        }
    }
    applied.retain(|id, _| live_ids.contains(id));
    Ok((live_ids.len(), injected))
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
        let chat_default = ChatEffectsConfig::default();
        let apply_js = build_injection_js(&cfg, &chat_default, dir.path(), None, None);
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
        let zero_blur_js = build_injection_js(&zero_blur_cfg, &chat_default, dir.path(), None, None);
        assert!(zero_blur_js.contains("filter: none !important;"));
        assert!(zero_blur_js.contains("inset: 0 !important;"));
        assert!(!zero_blur_js.contains("inset: -24px"));

        let webp = b"RIFF\x10\x00\x00\x00WEBPVP8 ";
        let blur_name = save_blurred_wallpaper_bytes(dir.path(), 6, "image/webp", webp).expect("save blur");
        assert_eq!(blur_name, "wallpaper_blur_6.webp");
        let preblurred_js = build_injection_js(&cfg, &chat_default, dir.path(), None, None);
        assert!(preblurred_js.contains("data:image/webp;base64,"));
        assert!(preblurred_js.contains("filter: none !important;"));
        assert!(preblurred_js.contains("inset: 0 !important;"));
        assert!(!preblurred_js.contains("filter: blur(6px)"));

        let gif = b"GIF89a\x01\x00\x01\x00";
        let gif_name = save_wallpaper_bytes(dir.path(), "image/gif", gif).expect("save gif");
        assert!(!is_static_image_filename(&gif_name));
        assert!(find_blurred_wallpaper(dir.path(), 6).is_none());

        let apng = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 1];
        let apng_name = save_wallpaper_bytes(dir.path(), "image/apng", &apng).expect("save apng");
        assert_eq!(apng_name, "wallpaper.apng");
        assert_eq!(mime_for_filename(&apng_name), "image/apng");
        assert!(!is_static_image_filename(&apng_name));

        let mp4 = b"\x00\x00\x00\x18ftypmp42\x00\x00\x00\x00";
        let video_name = save_wallpaper_bytes(dir.path(), "video/mp4", mp4).expect("save mp4");
        let video_cfg = WallpaperConfig {
            enabled: true,
            filename: Some(video_name),
            opacity: 30,
            blur_px: 0,
        };
        let media_url = "http://127.0.0.1:24190/wallpaper-media?k=abc&v=2";
        let video_js = build_injection_js(&video_cfg, &chat_default, dir.path(), Some(media_url), None);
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
        let blurred_video_js =
            build_injection_js(&blurred_video_cfg, &chat_default, dir.path(), Some(media_url), None);
        assert!(blurred_video_js.contains("inset: -8px !important;"));
        assert!(blurred_video_js.contains("width: calc(100vw + 16px) !important;"));
        assert!(blurred_video_js.contains("height: calc(100vh + 16px) !important;"));
        assert!(blurred_video_js.contains("max-width: none !important;"));
        assert!(blurred_video_js.contains("max-height: none !important;"));

        // Mascot + custom particles (Teto APNG + Sakura)
        let mascot_name = save_mascot_bytes(dir.path(), "image/apng", &apng).expect("save mascot apng");
        assert_eq!(mascot_name, "mascot.apng");
        let mascot_url = "http://127.0.0.1:24190/wallpaper-media?k=abc&kind=mascot&v=1";
        let chat_custom = ChatEffectsConfig {
            particle_preset: ChatParticlePreset::Sakura,
            particle_density: 70,
            particle_speed: 120,
            particle_color: "#FF9EB5".to_owned(),
            mascot_enabled: true,
            mascot_filename: Some(mascot_name.clone()),
            mascot_size_px: 110,
            mascot_pos_x: 85,
            mascot_offset_y: -8,
            mascot_flip_x: true,
            mascot_react_typing: true,
        };
        let chat_js = build_injection_js(
            &disabled_wallpaper_cfg(&video_cfg),
            &chat_custom,
            dir.path(),
            Some(media_url),
            Some(mascot_url),
        );
        assert!(chat_js.contains(CHAT_FX_STYLE_ID));
        assert!(chat_js.contains("holiday-snow-overlay"));
        assert!(chat_js.contains("display: none !important;"));
        assert!(chat_js.contains(mascot_url));
        assert!(chat_js.contains("height: 110px !important;"));
        assert!(chat_js.contains("left: 85% !important;"));
        assert!(chat_js.contains("scaleX(-1)"));
        assert!(chat_js.contains("sakura"));

        delete_mascot_file(dir.path(), Some(&mascot_name));
        assert!(!dir.path().join("mascot.apng").exists());

        let disabled_cfg = disabled_wallpaper_cfg(&video_cfg);
        let remove_js = build_injection_js(&disabled_cfg, &chat_default, dir.path(), Some(media_url), None);
        assert!(remove_js.contains("el.remove()"));
        assert!(remove_js.contains("v.remove()"));
        assert!(remove_js.contains("removeEventListener('visibilitychange'"));
        assert!(remove_js.contains("__agyBridgeChatCleanup"));
        assert!(!remove_js.contains("data:image/png;base64,"));
    }

    fn disabled_wallpaper_cfg(base: &WallpaperConfig) -> WallpaperConfig {
        WallpaperConfig {
            enabled: false,
            ..base.clone()
        }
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

    fn test_ws_accept_header(req: &str) -> String {
        let key = req
            .lines()
            .find_map(|line| {
                let (name, val) = line.split_once(':')?;
                name.trim()
                    .eq_ignore_ascii_case("sec-websocket-key")
                    .then(|| val.trim())
            })
            .expect("Sec-WebSocket-Key header");
        ws_accept_key(key)
    }

    #[test]
    fn validates_ws_accept_and_ipv6_loopback_urls() {
        assert_eq!(
            ws_accept_key("dGhlIHNhbXBsZSBub25jZQ=="),
            "s3pPLMBiTxaQ9kYGzzhZRbK+xOo="
        );
        let (addr, host, path) =
            validate_loopback_ws_url("ws://[::1]:9222/devtools/page/V6?foo=1").expect("v6 loopback");
        assert_eq!(addr, "[::1]:9222");
        assert_eq!(host, "[::1]:9222");
        assert_eq!(path, "/devtools/page/V6?foo=1");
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
            let accept = test_ws_accept_header(&String::from_utf8_lossy(&req_buf));
            let handshake_resp = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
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

        // Server returning an invalid Sec-WebSocket-Accept must be rejected.
        let bad_listener = TcpListener::bind("127.0.0.1:0").await.expect("bind bad");
        let bad_port = bad_listener.local_addr().expect("bad addr").port();
        let bad_server = tokio::spawn(async move {
            let (mut sock, _) = bad_listener.accept().await.expect("accept bad");
            let mut req_buf = Vec::new();
            let mut tmp = [0_u8; 512];
            loop {
                let n = sock.read(&mut tmp).await.expect("read bad");
                if n == 0 {
                    break;
                }
                req_buf.extend_from_slice(&tmp[..n]);
                if req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            let bad_resp = "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: dummy\r\n\r\n";
            let _ = sock.write_all(bad_resp.as_bytes()).await;
        });
        assert!(
            send_cdp_evaluate(&format!("ws://127.0.0.1:{bad_port}/devtools/page/BAD"), "1")
                .await
                .is_err()
        );
        bad_server.await.expect("bad server join");
    }

    fn make_target(id: &str, kind: &str, title: &str, url: &str) -> CdpTarget {
        CdpTarget {
            id: id.to_owned(),
            kind: kind.to_owned(),
            title: title.to_owned(),
            url: url.to_owned(),
            web_socket_debugger_url: Some(format!("ws://127.0.0.1:9222/devtools/page/{id}")),
        }
    }

    #[test]
    fn cdp_target_filter_excludes_builtin_browser_and_allows_antigravity_ui() {
        // Legitimate Antigravity Desktop & IDE targets.
        let agy_main = make_target(
            "AGY1",
            "page",
            "Fix Background Image Inject Antigravity - agy-bridge - Antigravity",
            "http://127.0.0.1:57686/c/71700bd5-d59f-4a99-a531-3d90c5c33350?project=d0ef435d",
        );
        assert!(is_injectable_target(&agy_main, None));

        for (title, url) in [
            ("Antigravity", "http://127.0.0.1:57686/"),
            ("Google Antigravity", "http://127.0.0.1:57686/"),
            ("Settings — Antigravity", "http://localhost:57686/settings"),
            ("Chat - Google Antigravity", "http://[::1]:57686/c/abc"),
            ("Antigravity [Administrator]", "http://127.0.0.1:57686/"),
            ("Workspace - Antigravity (WSL)", "http://127.0.0.1:57686/"),
            (
                "main.rs - agy-bridge - Antigravity",
                "vscode-file://vscode-app/c:/Program%20Files/Antigravity/resources/app/out/vs/code/electron-sandbox/workbench/workbench.html",
            ),
            (
                "Antigravity",
                "file:///C:/Users/Huy/AppData/Local/Programs/Antigravity/resources/app/workbench.html",
            ),
            ("Antigravity", "app://antigravity/index.html"),
        ] {
            let t = make_target("OK", "page", title, url);
            assert!(
                is_injectable_target(&t, None),
                "expected injectable target for title={title:?}, url={url:?}"
            );
        }

        // Continuity for an already-verified Antigravity window when SPA route temporarily changes title.
        let agy_settings_tmp_title =
            make_target("AGY1", "page", "Settings", "http://127.0.0.1:57686/settings");
        assert!(is_injectable_target(
            &agy_settings_tmp_title,
            Some("http://127.0.0.1:57686/c/71700bd5")
        ));
        // Must NOT carry over continuity to a different port or external origin.
        let different_port = make_target("AGY1", "page", "Vite App", "http://127.0.0.1:5173/");
        assert!(!is_injectable_target(
            &different_port,
            Some("http://127.0.0.1:57686/c/71700bd5")
        ));
        let navigated_external = make_target(
            "AGY1",
            "page",
            "GitHub",
            "https://github.com/p1ndotdev/CamouManager/actions/runs/50026605183",
        );
        assert!(!is_injectable_target(
            &navigated_external,
            Some("http://127.0.0.1:57686/c/71700bd5")
        ));

        // Built-in browser tabs, external sites, local dev servers, and internal views must be rejected.
        for (kind, title, url) in [
            (
                "page",
                "Release v2.0.2: shared extensions · p1ndotdev/CamouManager · GitHub",
                "https://github.com/p1ndotdev/CamouManager/actions/runs/50026605183",
            ),
            ("page", "Antigravity", "https://antigravity.google/"),
            ("page", "Google Antigravity", "https://antigravity.google/docs"),
            ("page", "Antigravity", "http://example.com/"),
            ("page", "Antigravity", "http://192.168.1.10:8080/"),
            ("page", "Vite + React", "http://localhost:5173/"),
            ("page", "Next.js App", "http://127.0.0.1:3000/"),
            (
                "page",
                "agy-bridge — Antigravity Control Panel",
                "http://127.0.0.1:24190/",
            ),
            ("page", "Antigravity Docs", "http://127.0.0.1:4000/"),
            ("page", "Antigravity", "http://localhost/"),
            ("page", "Antigravity", "http://127.0.0.1:80/"),
            ("page", "Antigravity", "file:///C:/Users/Huy/Downloads/test.html"),
            ("page", "New Tab", "chrome://newtab/"),
            ("page", "Error", "chrome-error://chromewebdata/"),
            ("page", "DevTools", "devtools://devtools/bundled/inspector.html"),
            ("page", "Ext", "chrome-extension://abcdef/popup.html"),
            ("page", "Webview", "vscode-webview://1234/index.html"),
            ("page", "Blank", "about:blank"),
            ("page", "Loading", "data:text/html,<html></html>"),
            ("page", "Blob", "blob:https://github.com/1234"),
            ("page", "Tiếng Việt có dấu rất dài", "http://127.0.0.1:3000/"),
            ("webview", "Antigravity", "http://127.0.0.1:57686/"),
            ("iframe", "Antigravity", "http://127.0.0.1:57686/"),
        ] {
            let t = make_target("BROWSER", kind, title, url);
            assert!(
                !is_injectable_target(&t, None),
                "expected built-in browser / non-UI target to be skipped: kind={kind:?}, title={title:?}, url={url:?}"
            );
        }
    }

    #[tokio::test]
    async fn sync_cdp_targets_skips_builtin_browser_tabs_and_injects_antigravity_only() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let port = listener.local_addr().expect("addr").port();

        let server = tokio::spawn(async move {
            let mut ws_paths = Vec::new();
            // Connection 1: HTTP GET /json/list
            {
                let (mut sock, _) = listener.accept().await.expect("accept json/list");
                let mut req_buf = Vec::new();
                let mut tmp = [0_u8; 512];
                loop {
                    let n = sock.read(&mut tmp).await.expect("read http");
                    if n == 0 {
                        break;
                    }
                    req_buf.extend_from_slice(&tmp[..n]);
                    if req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let body = json!([
                    {
                        "id": "BROWSER_GH",
                        "type": "page",
                        "title": "Release v2.0.2 · GitHub",
                        "url": "https://github.com/p1ndotdev/CamouManager/actions/runs/50026605183",
                        "webSocketDebuggerUrl": format!("ws://127.0.0.1:{port}/devtools/page/BROWSER_GH")
                    },
                    {
                        "id": "BROWSER_DEV",
                        "type": "page",
                        "title": "Vite + React",
                        "url": "http://127.0.0.1:5173/",
                        "webSocketDebuggerUrl": format!("ws://127.0.0.1:{port}/devtools/page/BROWSER_DEV")
                    },
                    {
                        "id": "LOADING",
                        "type": "page",
                        "title": "data:text/html,...",
                        "url": "data:text/html,<html></html>",
                        "webSocketDebuggerUrl": format!("ws://127.0.0.1:{port}/devtools/page/LOADING")
                    },
                    {
                        "id": "AGY_MAIN",
                        "type": "page",
                        "title": "Fix Background - agy-bridge - Antigravity",
                        "url": "http://127.0.0.1:57686/c/71700bd5",
                        "webSocketDebuggerUrl": format!("ws://127.0.0.1:{port}/devtools/page/AGY_MAIN")
                    }
                ])
                .to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                sock.write_all(resp.as_bytes()).await.expect("write list");
            }

            // Connection 2: WebSocket upgrade should ONLY happen for AGY_MAIN.
            {
                let (mut sock, _) = listener.accept().await.expect("accept ws");
                let mut req_buf = Vec::new();
                let mut tmp = [0_u8; 512];
                loop {
                    let n = sock.read(&mut tmp).await.expect("read ws");
                    if n == 0 {
                        break;
                    }
                    req_buf.extend_from_slice(&tmp[..n]);
                    if req_buf.windows(4).any(|w| w == b"\r\n\r\n") {
                        break;
                    }
                }
                let req_str = String::from_utf8_lossy(&req_buf);
                let first_line = req_str.lines().next().unwrap_or("").to_owned();
                ws_paths.push(first_line);

                let accept = test_ws_accept_header(&req_str);
                let handshake_resp = format!(
                    "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
                );
                sock.write_all(handshake_resp.as_bytes())
                    .await
                    .expect("write 101");

                let mut hdr = [0_u8; 2];
                sock.read_exact(&mut hdr).await.expect("hdr");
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

                let ack_payload = br#"{"id":1,"result":{}}"#;
                #[allow(clippy::cast_possible_truncation)]
                let mut ack_frame = vec![0x81, ack_payload.len() as u8];
                ack_frame.extend_from_slice(ack_payload);
                let _ = sock.write_all(&ack_frame).await;
            }

            ws_paths
        });

        let http = reqwest::Client::new();
        let mut applied = HashMap::new();
        let (live, injected) = sync_cdp_targets(&http, port, "window.__wp = 1", 1, &mut applied)
            .await
            .expect("sync ok");
        assert_eq!(live, 1);
        assert_eq!(injected, 1);
        assert!(applied.contains_key("AGY_MAIN"));
        assert!(!applied.contains_key("BROWSER_GH"));
        assert!(!applied.contains_key("BROWSER_DEV"));

        let ws_paths = server.await.expect("server join");
        assert_eq!(ws_paths.len(), 1);
        assert!(ws_paths[0].starts_with("GET /devtools/page/AGY_MAIN "));
    }
}
