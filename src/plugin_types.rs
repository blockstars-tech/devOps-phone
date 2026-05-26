use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A single point-in-time result produced by a check plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Observation {
    pub check_id: String,
    pub observer_id: String,
    pub ok: bool,
    #[serde(default)]
    pub severity: Option<String>, // "info" | "warning" | "critical" (plugin hint; core decides)
    pub summary: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    pub ts_unix_ms: u64,
}

/// A normalized incident produced by the core incident engine.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Incident {
    pub incident_id: String,
    pub check_id: String,
    pub kind: String,     // "service_degraded" | "service_down" | "observer_offline" | ...
    pub severity: String, // "warning" | "critical" | "info"
    pub summary: String,
    #[serde(default)]
    pub details: BTreeMap<String, String>,
    pub ts_unix_ms: u64,
}

/// Check plugin manifest placed under `plugins/checks/*.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct CheckPluginManifest {
    pub id: String,
    pub enabled: bool,
    pub interval_seconds: u64,
    pub timeout_seconds: Option<u64>,

    /// Executable script/binary path (relative to repo root or absolute).
    pub command: String,
    /// Extra args passed to the command.
    #[serde(default)]
    pub args: Vec<String>,
    /// Arbitrary config passed to plugin via stdin as JSON.
    #[serde(default)]
    pub config: serde_json::Value,
}

/// Notifier plugin manifest placed under `plugins/notifiers/*.toml`.
#[derive(Debug, Clone, Deserialize)]
pub struct NotifierPluginManifest {
    pub id: String,
    pub enabled: bool,

    /// Executable script/binary path (relative to repo root or absolute).
    pub command: String,
    #[serde(default)]
    pub args: Vec<String>,
    /// Arbitrary config passed to plugin via stdin as JSON.
    #[serde(default)]
    pub config: serde_json::Value,
}

