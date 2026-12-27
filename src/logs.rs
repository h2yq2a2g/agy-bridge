//! Bounded in-memory runtime log buffer capturing both `agy-bridge` tracing events
//! and child `Antigravity` stdout/stderr lines for the Web UI log viewer.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

const MAX_LOG_LINES: usize = 1000;
const MAX_LOG_LINE_BYTES: usize = 16 * 1024;
const MAX_REDACT_SCAN_BYTES: usize = MAX_LOG_LINE_BYTES + 4096;
const TRUNCATED_MARKER: &str = " ... [truncated]";
const REDACTED: &str = "[redacted]";

/// One captured runtime log line shown in the Web UI detailed log panel.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntry {
    pub id: u64,
    pub timestamp_ms: u64,
    /// `"bridge"` or `"antigravity"`.
    pub source: String,
    /// `"INFO"`, `"WARN"`, `"ERROR"`, `"DEBUG"`, or `"OUT"`.
    pub level: String,
    pub message: String,
}

#[derive(Default)]
struct LogBuffer {
    next_id: u64,
    entries: VecDeque<LogEntry>,
}

/// Thread-safe bounded ring buffer of live runtime logs.
#[derive(Default)]
pub struct RuntimeLog {
    buffer: Mutex<LogBuffer>,
}

impl RuntimeLog {
    /// Create a new empty runtime log buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a line (stripping ANSI escape codes, redacting secrets, capping line length,
    /// and skipping empty lines).
    pub fn push(&self, source: &str, level: &str, raw_message: &str) {
        let cleaned = if raw_message.as_bytes().contains(&0x1b) {
            std::borrow::Cow::Owned(strip_ansi(raw_message))
        } else {
            std::borrow::Cow::Borrowed(raw_message)
        };
        let trimmed = cleaned.trim_end_matches(['\r', '\n']);
        if trimmed.trim().is_empty() {
            return;
        }
        let scan_end = floor_char_boundary(trimmed, MAX_REDACT_SCAN_BYTES);
        let was_presliced = scan_end < trimmed.len();
        let redacted = redact_secrets(&trimmed[..scan_end]);
        let message = truncate_log_line(&redacted, was_presliced);
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);

        let Ok(mut guard) = self.buffer.lock() else {
            return;
        };
        guard.next_id += 1;
        let id = guard.next_id;
        if guard.entries.len() >= MAX_LOG_LINES {
            guard.entries.pop_front();
        }
        guard.entries.push_back(LogEntry {
            id,
            timestamp_ms,
            source: source.to_owned(),
            level: level.to_owned(),
            message,
        });
    }

    /// Return captured log lines in chronological order, optionally filtered by source and `since_id`.
    #[must_use]
    pub fn snapshot(&self, source_filter: Option<&str>) -> Vec<LogEntry> {
        self.snapshot_since(source_filter, None)
    }

    /// Return captured log lines strictly newer than `since_id` (if provided).
    #[must_use]
    pub fn snapshot_since(&self, source_filter: Option<&str>, since_id: Option<u64>) -> Vec<LogEntry> {
        let Ok(guard) = self.buffer.lock() else {
            return Vec::new();
        };
        let src = source_filter
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all");
        let after = since_id.unwrap_or(0);
        guard
            .entries
            .iter()
            .filter(|e| e.id > after && src.is_none_or(|f| e.source == f))
            .cloned()
            .collect()
    }

    /// Clear all stored runtime log lines.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.buffer.lock() {
            guard.entries.clear();
        }
    }
}

fn floor_char_boundary(s: &str, max_bytes: usize) -> usize {
    if max_bytes >= s.len() {
        return s.len();
    }
    let mut idx = max_bytes;
    while idx > 0 && !s.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn truncate_log_line(s: &str, was_presliced: bool) -> String {
    if !was_presliced && s.len() <= MAX_LOG_LINE_BYTES {
        return s.to_owned();
    }
    let cap = MAX_LOG_LINE_BYTES.saturating_sub(TRUNCATED_MARKER.len());
    let end = floor_char_boundary(s, cap);
    format!("{}{TRUNCATED_MARKER}", &s[..end])
}

fn is_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_api_key_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-')
}

fn is_param_value_end(b: u8) -> bool {
    b.is_ascii_whitespace()
        || matches!(
            b,
            b'&' | b';' | b',' | b'"' | b'\'' | b'}' | b']' | b')' | b'>' | b'#'
        )
}

fn is_header_value_end(b: u8) -> bool {
    matches!(
        b,
        b'\r' | b'\n' | b',' | b';' | b'"' | b'\'' | b'}' | b']' | b')'
    )
}

fn starts_with_ascii_ci(bytes: &[u8], pos: usize, needle: &[u8]) -> bool {
    bytes
        .get(pos..pos + needle.len())
        .is_some_and(|slice| slice.eq_ignore_ascii_case(needle))
}

fn is_already_redacted(bytes: &[u8], pos: usize) -> bool {
    bytes
        .get(pos..)
        .is_some_and(|slice| slice.starts_with(REDACTED.as_bytes()))
}

fn match_authorization_value(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    const KEY: &[u8] = b"authorization";
    if !starts_with_ascii_ci(bytes, pos, KEY) {
        return None;
    }
    let mut p = pos + KEY.len();
    if matches!(bytes.get(p), Some(b'"' | b'\'')) {
        p += 1;
    }
    while matches!(bytes.get(p), Some(b' ' | b'\t')) {
        p += 1;
    }
    if bytes.get(p) != Some(&b':') {
        return None;
    }
    p += 1;
    while matches!(bytes.get(p), Some(b' ' | b'\t')) {
        p += 1;
    }
    if matches!(bytes.get(p), Some(b'"' | b'\'')) {
        p += 1;
    }
    if p >= bytes.len() || is_header_value_end(bytes[p]) {
        return None;
    }
    // Preserve recognized auth scheme prefix (e.g. `Bearer`, `Basic`) and stop at whitespace.
    for scheme in [b"bearer".as_slice(), b"basic", b"token", b"digest"] {
        if starts_with_ascii_ci(bytes, p, scheme) {
            let mut tok = p + scheme.len();
            let ws_start = tok;
            while matches!(bytes.get(tok), Some(b' ' | b'\t')) {
                tok += 1;
            }
            if tok > ws_start && tok < bytes.len() && !is_header_value_end(bytes[tok]) {
                let mut end = tok;
                while end < bytes.len()
                    && !is_header_value_end(bytes[end])
                    && !bytes[end].is_ascii_whitespace()
                {
                    end += 1;
                }
                return Some((tok, end));
            }
        }
    }
    let mut end = p;
    while end < bytes.len() && !is_header_value_end(bytes[end]) {
        end += 1;
    }
    Some((p, end))
}

fn match_bearer_value(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    const KEY: &[u8] = b"bearer";
    if !starts_with_ascii_ci(bytes, pos, KEY) {
        return None;
    }
    let mut tok = pos + KEY.len();
    let ws_start = tok;
    while matches!(bytes.get(tok), Some(b' ' | b'\t')) {
        tok += 1;
    }
    if tok == ws_start || tok >= bytes.len() || is_param_value_end(bytes[tok]) {
        return None;
    }
    let mut end = tok;
    while end < bytes.len() && !is_param_value_end(bytes[end]) {
        end += 1;
    }
    Some((tok, end))
}

fn match_kv_secret(bytes: &[u8], pos: usize) -> Option<(usize, usize)> {
    const PARAMS: &[&[u8]] = &[b"access_token=", b"api_key=", b"apikey=", b"key=", b"code="];
    let matched_len = if pos > 0
        && matches!(bytes[pos - 1], b'?' | b'&')
        && starts_with_ascii_ci(bytes, pos, b"k=")
    {
        2
    } else {
        PARAMS
            .iter()
            .find(|p| starts_with_ascii_ci(bytes, pos, p))
            .map(|p| p.len())?
    };
    let val_start = pos + matched_len;
    if val_start >= bytes.len() || is_param_value_end(bytes[val_start]) {
        return None;
    }
    let mut end = val_start;
    while end < bytes.len() && !is_param_value_end(bytes[end]) {
        end += 1;
    }
    Some((val_start, end))
}

/// Mask credential-bearing tokens and parameters (`Authorization:`, `Bearer`, `sk-`, `AIza`,
/// `key=`, `api_key=`, `?k=`, `code=`) before storing logs or traffic error strings.
#[must_use]
pub fn redact_secrets(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = String::with_capacity(input.len());
    let mut copy_start = 0;
    let mut i = 0;

    while i < bytes.len() {
        let boundary_before = i == 0 || !is_ident_char(bytes[i - 1]);
        if boundary_before {
            if let Some((start, end)) = match_authorization_value(bytes, i)
                .or_else(|| match_bearer_value(bytes, i))
                .or_else(|| match_kv_secret(bytes, i))
            {
                if is_already_redacted(bytes, start) {
                    i = end;
                    continue;
                }
                out.push_str(&input[copy_start..start]);
                out.push_str(REDACTED);
                copy_start = end;
                i = end;
                continue;
            }
            if bytes.get(i..i + 3) == Some(b"sk-") {
                let tok_start = i + 3;
                let mut end = tok_start;
                while end < bytes.len() && is_api_key_char(bytes[end]) {
                    end += 1;
                }
                if end - tok_start >= 4 {
                    out.push_str(&input[copy_start..tok_start]);
                    out.push_str(REDACTED);
                    copy_start = end;
                    i = end;
                    continue;
                }
            }
            if bytes.get(i..i + 4) == Some(b"AIza") {
                let tok_start = i + 4;
                let mut end = tok_start;
                while end < bytes.len() && is_api_key_char(bytes[end]) {
                    end += 1;
                }
                if end - tok_start >= 4 {
                    out.push_str(&input[copy_start..tok_start]);
                    out.push_str(REDACTED);
                    copy_start = end;
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }

    if copy_start == 0 {
        return input.to_owned();
    }
    out.push_str(&input[copy_start..]);
    out
}

/// `tracing_subscriber` layer that forwards formatted `agy-bridge` events into [`RuntimeLog`].
pub struct RuntimeLogLayer {
    log: Arc<RuntimeLog>,
}

impl RuntimeLogLayer {
    /// Wrap a shared [`RuntimeLog`] as a tracing subscriber layer.
    #[must_use]
    pub fn new(log: Arc<RuntimeLog>) -> Self {
        Self { log }
    }
}

struct MessageVisitor {
    message: String,
    fields: String,
}

impl Visit for MessageVisitor {
    fn record_debug(&mut self, field: &Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            let _ = write!(self.message, "{value:?}");
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            let _ = write!(self.fields, "{}={value:?}", field.name());
        }
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        if field.name() == "message" {
            self.message.push_str(value);
        } else {
            if !self.fields.is_empty() {
                self.fields.push(' ');
            }
            let _ = write!(self.fields, "{}={value}", field.name());
        }
    }
}

impl<S: Subscriber> Layer<S> for RuntimeLogLayer {
    fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
        let mut visitor = MessageVisitor {
            message: String::new(),
            fields: String::new(),
        };
        event.record(&mut visitor);

        let full = match (visitor.message.is_empty(), visitor.fields.is_empty()) {
            (false, false) => format!("{} {}", visitor.message, visitor.fields),
            (false, true) => visitor.message,
            (true, false) => visitor.fields,
            (true, true) => return,
        };
        let level = event.metadata().level().as_str();
        self.log.push("bridge", level, &full);
    }
}

/// Strip ANSI CSI / OSC / DCS / APC / PM / SOS, charset, and 2-byte ESC sequences
/// so captured terminal logs render cleanly in HTML.
#[must_use]
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            match chars.peek().copied() {
                Some('[') => {
                    // CSI sequence: terminated by final byte in '@'..'~'.
                    chars.next();
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    // OSC / DCS / APC / PM / SOS string sequence: terminated by BEL or ST (ESC \).
                    chars.next();
                    while let Some(c) = chars.next() {
                        if c == '\x07' {
                            break;
                        }
                        if c == '\x1b' && matches!(chars.peek(), Some('\\')) {
                            chars.next();
                            break;
                        }
                    }
                }
                Some(' '..='/') => {
                    // Intermediate bytes (e.g. charset `ESC ( B`, `ESC ) 0`, `ESC # 8`) + final byte.
                    chars.next();
                    for c in chars.by_ref() {
                        if !(' '..='/').contains(&c) {
                            break;
                        }
                    }
                }
                Some(_) => {
                    // 2-byte ESC sequence (e.g. `ESC M`, `ESC 7`, `ESC 8`, `ESC c`).
                    chars.next();
                }
                None => {}
            }
            continue;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strip_ansi_removes_color_charset_and_two_byte_sequences() {
        let raw = "\x1b[36m16:00:51.376\x1b[0m\x1b(B > \x1bMStarting \x1b]0;Win\x07app \x1b]0;Win2\x1b\\(v2.37.0)\x1b7\x1b8\x1bP1$r0m\x1b\\";
        assert_eq!(strip_ansi(raw), "16:00:51.376 > Starting app (v2.37.0)");
        assert_eq!(strip_ansi("tail\x1b"), "tail");
    }

    #[test]
    fn runtime_log_filters_and_caps_ring_buffer() {
        let log = RuntimeLog::new();
        log.push("bridge", "INFO", "hello bridge");
        log.push("antigravity", "OUT", "hello agy");
        assert_eq!(log.snapshot(None).len(), 2);
        assert_eq!(log.snapshot(Some("antigravity")).len(), 1);
        log.clear();
        assert!(log.snapshot(None).is_empty());
    }

    #[test]
    fn runtime_log_ids_are_strictly_monotonic_across_threads() {
        let log = Arc::new(RuntimeLog::new());
        let mut handles = Vec::new();
        for t in 0..8 {
            let log_ref = Arc::clone(&log);
            handles.push(std::thread::spawn(move || {
                for i in 0..100 {
                    log_ref.push("bridge", "INFO", &format!("t{t}-m{i}"));
                }
            }));
        }
        for h in handles {
            h.join().expect("thread join");
        }
        let snap = log.snapshot(None);
        assert_eq!(snap.len(), 800);
        for pair in snap.windows(2) {
            assert!(
                pair[0].id < pair[1].id,
                "expected strictly increasing IDs, got {} then {}",
                pair[0].id,
                pair[1].id
            );
        }
        let tail = log.snapshot_since(None, Some(795));
        assert_eq!(tail.len(), 5);
        assert_eq!(tail[0].id, 796);
    }

    #[test]
    fn runtime_log_caps_line_length_on_char_boundary() {
        let log = RuntimeLog::new();
        let long_ascii = "a".repeat(MAX_LOG_LINE_BYTES + 8192);
        log.push("antigravity", "OUT", &long_ascii);
        let long_utf8 = "é".repeat(MAX_LOG_LINE_BYTES);
        log.push("antigravity", "OUT", &long_utf8);
        let snap = log.snapshot(None);
        assert_eq!(snap.len(), 2);
        for entry in snap {
            assert!(entry.message.len() <= MAX_LOG_LINE_BYTES);
            assert!(entry.message.ends_with(TRUNCATED_MARKER));
        }
    }

    #[test]
    fn redact_secrets_masks_tokens_and_preserves_non_secrets() {
        assert_eq!(
            redact_secrets("Authorization: Bearer eyJabc.def.ghi, Host: localhost"),
            "Authorization: Bearer [redacted], Host: localhost"
        );
        assert_eq!(
            redact_secrets("Authorization: raw-secret-token\nnext"),
            "Authorization: [redacted]\nnext"
        );
        assert_eq!(
            redact_secrets("Bearer tok12345 sk-proj-abcdef123 AIzaSySecretKey99"),
            "Bearer [redacted] sk-[redacted] AIza[redacted]"
        );
        assert_eq!(
            redact_secrets("/v1beta?key=secret1&k=secret2&code=logincode&alt=sse"),
            "/v1beta?key=[redacted]&k=[redacted]&code=[redacted]&alt=sse"
        );
        assert_eq!(
            redact_secrets("{\"Authorization\":\"Bearer jsonsecret\"}"),
            "{\"Authorization\":\"Bearer [redacted]\"}"
        );
        assert_eq!(
            redact_secrets("disk-12345 task-99999 ok=true sk-SK http_code=500"),
            "disk-12345 task-99999 ok=true sk-SK http_code=500"
        );
        // Idempotent when already redacted.
        let once = redact_secrets("Authorization: Bearer abc sk-123456 ?k=xyz key=abc code=123");
        assert_eq!(redact_secrets(&once), once);

        let log = RuntimeLog::new();
        log.push("bridge", "WARN", "GET /auth?code=oneTimeCode123 Authorization: Bearer secretTok");
        let msg = &log.snapshot(None)[0].message;
        assert!(!msg.contains("oneTimeCode123"));
        assert!(!msg.contains("secretTok"));
    }
}
