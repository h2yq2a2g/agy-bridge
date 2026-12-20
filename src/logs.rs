//! Bounded in-memory runtime log buffer capturing both `agy-bridge` tracing events
//! and child `Antigravity` stdout/stderr lines for the Web UI log viewer.

use std::collections::VecDeque;
use std::fmt::Write as _;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

const MAX_LOG_LINES: usize = 1000;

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

/// Thread-safe bounded ring buffer of live runtime logs.
#[derive(Default)]
pub struct RuntimeLog {
    next_id: AtomicU64,
    entries: Mutex<VecDeque<LogEntry>>,
}

impl RuntimeLog {
    /// Create a new empty runtime log buffer.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Append a line (stripping ANSI escape codes and skipping empty lines).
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
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);

        let Ok(mut guard) = self.entries.lock() else {
            return;
        };
        if guard.len() >= MAX_LOG_LINES {
            guard.pop_front();
        }
        guard.push_back(LogEntry {
            id,
            timestamp_ms,
            source: source.to_owned(),
            level: level.to_owned(),
            message: trimmed.to_owned(),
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
        let Ok(guard) = self.entries.lock() else {
            return Vec::new();
        };
        let src = source_filter
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "all");
        let after = since_id.unwrap_or(0);
        guard
            .iter()
            .filter(|e| e.id > after && src.is_none_or(|f| e.source == f))
            .cloned()
            .collect()
    }

    /// Clear all stored runtime log lines.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.entries.lock() {
            guard.clear();
        }
    }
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

/// Strip ANSI CSI / OSC escape sequences so captured terminal logs render cleanly in HTML.
#[must_use]
pub fn strip_ansi(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' {
            if matches!(chars.peek(), Some('[')) {
                chars.next();
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            } else if matches!(chars.peek(), Some(']')) {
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
    fn strip_ansi_removes_color_codes() {
        let raw = "\x1b[36m16:00:51.376\x1b[0m > Starting app (v2.37.0)";
        assert_eq!(strip_ansi(raw), "16:00:51.376 > Starting app (v2.37.0)");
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
}
