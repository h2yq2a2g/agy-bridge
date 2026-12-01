//! Prompt-free bounded ring buffer of live proxy traffic events.

use std::collections::VecDeque;
use std::sync::RwLock;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const MAX_EVENTS: usize = 200;

/// One observed request passing through `agy-bridge` (never stores prompt or response text).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficEvent {
    pub id: u64,
    pub timestamp_ms: u64,
    pub method: String,
    pub path: String,
    pub requested_model: String,
    pub target_kind: String,
    pub routed_to: String,
    pub matched_rule: Option<String>,
    pub status: u16,
    pub latency_ms: u64,
    pub stream: bool,
    pub error: Option<String>,
}

/// Aggregate counters for the dashboard KPI strip.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficStats {
    pub total_requests: u64,
    pub remote_requests: u64,
    pub account_requests: u64,
    pub failed_requests: u64,
    pub detected_route: String,
}

#[derive(Default)]
struct Inner {
    next_id: u64,
    events: VecDeque<TrafficEvent>,
    stats: TrafficStats,
}

/// Thread-safe bounded telemetry store.
#[derive(Default)]
pub struct TrafficLog {
    inner: RwLock<Inner>,
}

impl TrafficLog {
    /// Record a completed request without retaining any sensitive payload.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &self,
        method: &str,
        path: &str,
        requested_model: &str,
        target_kind: &str,
        routed_to: &str,
        matched_rule: Option<String>,
        status: u16,
        latency_ms: u64,
        stream: bool,
        error: Option<String>,
    ) {
        let now_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
            .unwrap_or(0);

        let Ok(mut guard) = self.inner.write() else {
            return;
        };
        guard.next_id += 1;
        let id = guard.next_id;
        guard.stats.total_requests += 1;
        if target_kind == "remote" {
            guard.stats.remote_requests += 1;
        } else if target_kind == "account" {
            guard.stats.account_requests += 1;
        }
        if status >= 400 || error.is_some() {
            guard.stats.failed_requests += 1;
        }
        if guard.events.len() >= MAX_EVENTS {
            guard.events.pop_back();
        }
        guard.events.push_front(TrafficEvent {
            id,
            timestamp_ms: now_ms,
            method: method.to_owned(),
            path: path.to_owned(),
            requested_model: requested_model.to_owned(),
            target_kind: target_kind.to_owned(),
            routed_to: routed_to.to_owned(),
            matched_rule,
            status,
            latency_ms,
            stream,
            error,
        });
    }

    /// Record whether Antigravity is hitting AICode or Cloud Code for experiment flags.
    pub fn set_detected_route(&self, route: &str) {
        if let Ok(mut guard) = self.inner.write() {
            guard.stats.detected_route = route.to_owned();
        }
    }

    /// Snapshot current stats and recent events.
    #[must_use]
    pub fn snapshot(&self) -> (TrafficStats, Vec<TrafficEvent>) {
        let Ok(guard) = self.inner.read() else {
            return (TrafficStats::default(), Vec::new());
        };
        (guard.stats.clone(), guard.events.iter().cloned().collect())
    }

    /// Clear recorded events while preserving cumulative route detection.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.events.clear();
        }
    }
}
