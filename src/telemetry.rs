//! Prompt-free bounded ring buffer of live proxy traffic events.

use std::collections::{BTreeMap, HashSet, VecDeque};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::catalog::is_disabled_model_id;

const MAX_EVENTS: usize = 200;
const MAX_NATIVE_MODELS: usize = 512;

/// Observed native Antigravity model discovered from catalog responses or live generation traffic.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObservedNativeModel {
    pub id: String,
    pub display_name: String,
    /// `"picker"` for user-facing chat models, `"background"` for internal/hidden models.
    pub category: String,
    pub hits: u64,
    pub last_seen_ms: u64,
}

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
    pub is_web_search: bool,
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
    last_request_ms: Option<u64>,
    events: VecDeque<TrafficEvent>,
    stats: TrafficStats,
    native_models: BTreeMap<String, ObservedNativeModel>,
}

/// Thread-safe bounded telemetry store with optional persistence for observed native models.
#[derive(Default)]
pub struct TrafficLog {
    inner: Mutex<Inner>,
    native_cache_path: Option<PathBuf>,
}

static NATIVE_CACHE_WRITE_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn write_native_cache_sync(path: &Path, list: &[ObservedNativeModel]) {
    let _write_guard = NATIVE_CACHE_WRITE_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let json = match serde_json::to_string_pretty(list) {
        Ok(j) => j,
        Err(err) => {
            tracing::warn!(path = %path.display(), error = %err, "failed to serialize native model cache");
            return;
        }
    };
    let nonce: u32 = rand::random();
    let tmp = path.with_extension(format!("json.{}.{nonce:08x}.tmp", std::process::id()));
    let write_res = (|| -> std::io::Result<()> {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(json.as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        Ok(())
    })();
    if let Err(err) = write_res {
        let _ = fs::remove_file(&tmp);
        tracing::warn!(path = %tmp.display(), error = %err, "failed to write native model cache temp file");
        return;
    }
    if let Err(first_err) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(path);
        if let Err(err) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            tracing::warn!(
                path = %path.display(),
                first_error = %first_err,
                error = %err,
                "failed to replace native model cache file"
            );
        }
    }
}

fn evict_one_native_model(map: &mut BTreeMap<String, ObservedNativeModel>) {
    if let Some(evict_key) = map
        .iter()
        .min_by_key(|(_, m)| (m.hits, m.last_seen_ms))
        .map(|(k, _)| k.clone())
    {
        map.remove(&evict_key);
    }
}

impl TrafficLog {
    /// Create a telemetry store backed by a JSON cache file for observed native models.
    #[must_use]
    pub fn with_native_cache(path: PathBuf) -> Self {
        let mut inner = Inner::default();
        if let Ok(raw) = fs::read_to_string(&path)
            && let Ok(saved) = serde_json::from_str::<Vec<ObservedNativeModel>>(&raw)
        {
            for item in saved {
                if !is_disabled_model_id(&item.id) {
                    inner.native_models.insert(item.id.clone(), item);
                }
            }
        }
        Self {
            inner: Mutex::new(inner),
            native_cache_path: Some(path),
        }
    }

    fn persist_native_models(&self, list: Vec<ObservedNativeModel>) {
        let Some(path) = self.native_cache_path.clone() else {
            return;
        };
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            handle.spawn_blocking(move || write_native_cache_sync(&path, &list));
        } else {
            write_native_cache_sync(&path, &list);
        }
    }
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
        is_web_search: bool,
        error: Option<String>,
    ) {
        let now_ms = current_time_ms();

        let Ok(mut guard) = self.inner.lock() else {
            return;
        };
        guard.next_id += 1;
        let id = guard.next_id;
        guard.last_request_ms = Some(now_ms);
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
            path: crate::proxy::redact_path_query(path),
            requested_model: requested_model.to_owned(),
            target_kind: target_kind.to_owned(),
            routed_to: routed_to.to_owned(),
            matched_rule,
            status,
            latency_ms,
            stream,
            is_web_search,
            error: error.map(|e| crate::logs::redact_secrets(&e)),
        });
    }

    /// Record whether Antigravity is hitting AICode or Cloud Code for experiment flags.
    pub fn set_detected_route(&self, route: &str) {
        if let Ok(mut guard) = self.inner.lock()
            && guard.stats.detected_route != route
        {
            guard.stats.detected_route = route.to_owned();
        }
    }

    /// Snapshot current stats and recent events.
    #[must_use]
    pub fn snapshot(&self) -> (TrafficStats, Vec<TrafficEvent>) {
        let Ok(guard) = self.inner.lock() else {
            return (TrafficStats::default(), Vec::new());
        };
        (guard.stats.clone(), guard.events.iter().cloned().collect())
    }

    /// Record native models advertised by Antigravity's upstream `/v1internal:fetchAvailableModels`.
    pub fn record_native_catalog(&self, models: &[(String, String, bool)]) {
        let now_ms = current_time_ms();
        let active_ids: HashSet<&str> = models
            .iter()
            .map(|(id, _, _)| id.as_str())
            .filter(|id| !is_disabled_model_id(id))
            .collect();
        let snapshot = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if active_ids.is_empty() {
                guard.native_models.retain(|id, _| !is_disabled_model_id(id));
            } else {
                guard
                    .native_models
                    .retain(|id, _| active_ids.contains(id.as_str()));
            }
            while guard.native_models.len() > MAX_NATIVE_MODELS {
                evict_one_native_model(&mut guard.native_models);
            }
            // Pass 1: refresh existing entries so active hit counts are preserved at the cap.
            for (id, display, in_picker) in models {
                if is_disabled_model_id(id) {
                    continue;
                }
                if let Some(existing) = guard.native_models.get_mut(id) {
                    let category = if *in_picker { "picker" } else { "background" };
                    existing.display_name.clone_from(display);
                    if existing.category != category {
                        existing.category = category.to_owned();
                    }
                    existing.last_seen_ms = now_ms;
                }
            }
            // Pass 2: insert newly discovered models up to MAX_NATIVE_MODELS.
            for (id, display, in_picker) in models {
                if is_disabled_model_id(id) || guard.native_models.contains_key(id) {
                    continue;
                }
                if guard.native_models.len() >= MAX_NATIVE_MODELS {
                    break;
                }
                let category = if *in_picker { "picker" } else { "background" };
                guard.native_models.insert(
                    id.clone(),
                    ObservedNativeModel {
                        id: id.clone(),
                        display_name: display.clone(),
                        category: category.to_owned(),
                        hits: 0,
                        last_seen_ms: now_ms,
                    },
                );
            }
            guard.native_models.values().cloned().collect::<Vec<_>>()
        };
        self.persist_native_models(snapshot);
    }

    /// Record a live generation request for a native model (captures hidden background models too).
    pub fn record_native_hit(&self, model_id: &str, is_background: bool) {
        let clean = model_id.trim().trim_start_matches("models/");
        if clean.is_empty()
            || clean.starts_with("custom-")
            || clean
                .get(..18)
                .is_some_and(|p| p.eq_ignore_ascii_case("model_placeholder_"))
            || clean == "unknown"
            || is_disabled_model_id(clean)
        {
            return;
        }
        let now_ms = current_time_ms();
        let inserted_new = {
            let Ok(mut guard) = self.inner.lock() else {
                return;
            };
            if let Some(existing) = guard.native_models.get_mut(clean) {
                existing.hits += 1;
                existing.last_seen_ms = now_ms;
                None
            } else {
                if guard.native_models.len() >= MAX_NATIVE_MODELS {
                    evict_one_native_model(&mut guard.native_models);
                }
                guard.native_models.insert(
                    clean.to_owned(),
                    ObservedNativeModel {
                        id: clean.to_owned(),
                        display_name: clean.to_owned(),
                        category: if is_background { "background" } else { "picker" }.to_owned(),
                        hits: 1,
                        last_seen_ms: now_ms,
                    },
                );
                Some(guard.native_models.values().cloned().collect::<Vec<_>>())
            }
        };
        if let Some(snapshot) = inserted_new {
            self.persist_native_models(snapshot);
        }
    }

    /// Return all observed native models sorted with active/background models first.
    #[must_use]
    pub fn native_models_snapshot(&self) -> Vec<ObservedNativeModel> {
        let Ok(guard) = self.inner.lock() else {
            return Vec::new();
        };
        let mut list: Vec<ObservedNativeModel> = guard.native_models.values().cloned().collect();
        list.sort_by(|a, b| b.hits.cmp(&a.hits).then_with(|| a.id.cmp(&b.id)));
        list
    }

    /// Clear recorded events while preserving cumulative route detection.
    pub fn clear(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.events.clear();
        }
    }

    /// Timestamp (`ms` since UNIX epoch) of the most recently recorded proxy request, if any.
    /// Preserved across [`Self::clear`] so clearing Activity never disrupts live hook detection.
    #[must_use]
    pub fn last_request_ms(&self) -> Option<u64> {
        self.inner.lock().ok()?.last_request_ms
    }
}

fn current_time_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prunes_stale_native_models_when_catalog_shrinks_without_wiping_on_empty() {
        let dir = tempfile::tempdir().expect("tempdir");
        let cache_path = dir.path().join("native_models.json");
        let log = TrafficLog::with_native_cache(cache_path.clone());

        log.record_native_catalog(&[
            (
                "claude-opus-5-5-high".to_owned(),
                "Claude Opus 5.5 (High)".to_owned(),
                true,
            ),
            (
                "gemini-4-hydrogen-high".to_owned(),
                "Gemini 4 Hydrogen (High)".to_owned(),
                true,
            ),
        ]);
        log.record_native_hit("gemini-4-hydrogen-high", false);

        // Switching to a Free-like catalog drops claude-opus-5-5-high while keeping active models + hits.
        log.record_native_catalog(&[(
            "gemini-4-hydrogen-high".to_owned(),
            "Gemini 4 Hydrogen (High)".to_owned(),
            true,
        )]);

        let snap = log.native_models_snapshot();
        assert_eq!(snap.len(), 1);
        assert_eq!(snap[0].id, "gemini-4-hydrogen-high");
        assert_eq!(snap[0].hits, 1);

        let disk: Vec<ObservedNativeModel> =
            serde_json::from_str(&fs::read_to_string(&cache_path).expect("read cache")).expect("json");
        assert_eq!(disk.len(), 1);
        assert_eq!(disk[0].id, "gemini-4-hydrogen-high");
        assert_eq!(disk[0].hits, 1);

        // Empty/malformed catalog refresh must not wipe the cache.
        log.record_native_catalog(&[]);
        assert_eq!(log.native_models_snapshot().len(), 1);
    }

    #[test]
    fn redacts_secrets_in_recorded_traffic_errors() {
        let log = TrafficLog::default();
        log.record(
            "POST",
            "/v1beta/models/gemini:generateContent?key=AIzaShouldRedact",
            "gemini-4",
            "remote",
            "https://example.com",
            None,
            401,
            12,
            false,
            false,
            Some("upstream failed: Authorization: Bearer eyJsecret.tok key=AIzaEcho12345 sk-proj-999999".to_owned()),
        );
        let (_, events) = log.snapshot();
        assert_eq!(events.len(), 1);
        assert_eq!(
            events[0].path,
            "/v1beta/models/gemini:generateContent?key=[redacted]"
        );
        let err = events[0].error.as_deref().expect("error");
        assert!(!err.contains("eyJsecret.tok"));
        assert!(!err.contains("AIzaEcho12345"));
        assert!(!err.contains("sk-proj-999999"));
        assert!(err.contains("[redacted]"));
    }

    #[test]
    fn record_native_catalog_enforces_max_native_models_cap() {
        let log = TrafficLog::default();
        let catalog: Vec<(String, String, bool)> = (0..MAX_NATIVE_MODELS + 50)
            .map(|i| (format!("gemini-test-{i}"), format!("Test {i}"), true))
            .collect();
        log.record_native_catalog(&catalog);
        assert_eq!(log.native_models_snapshot().len(), MAX_NATIVE_MODELS);

        // Existing entries with hits remain intact when a large refresh arrives.
        log.record_native_hit("gemini-test-5", false);
        let mut expanded = catalog;
        expanded.insert(0, ("gemini-extra-new".to_owned(), "Extra".to_owned(), true));
        log.record_native_catalog(&expanded);
        let snap = log.native_models_snapshot();
        assert_eq!(snap.len(), MAX_NATIVE_MODELS);
        assert!(snap.iter().any(|m| m.id == "gemini-test-5" && m.hits == 1));
    }
}
