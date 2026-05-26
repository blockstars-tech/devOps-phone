use serde::Deserialize;
use std::fs;

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub node_name: String,

    /// How often the scheduler wakes to see which checks are due.
    #[serde(default = "default_tick_seconds")]
    pub tick_seconds: u64,

    /// Minimum time between repeat notifications for the same failing check.
    #[serde(default = "default_notify_cooldown_seconds")]
    pub notify_cooldown_seconds: u64,

    /// Send an info notification when a previously failing check recovers.
    #[serde(default = "default_notify_on_recovery")]
    pub notify_on_recovery: bool,

    #[serde(default)]
    pub paths: PathsConfig,

    #[serde(default)]
    pub cluster: ClusterRuntimeConfig,

    /// Legacy built-in checks (optional). Prefer plugin manifests in `plugins/checks/`.
    #[serde(default)]
    pub legacy_http_checks: bool,

    #[serde(default)]
    pub http_checks: Vec<HttpCheckConfig>,

    #[serde(default)]
    pub vm_checks: Vec<VmCheckConfig>,
}

fn default_tick_seconds() -> u64 {
    5
}

fn default_notify_cooldown_seconds() -> u64 {
    300
}

fn default_notify_on_recovery() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct ClusterRuntimeConfig {
    #[serde(default)]
    pub enabled: bool,

    #[serde(default = "default_cluster_config_path")]
    pub config_path: String,
}

impl Default for ClusterRuntimeConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            config_path: default_cluster_config_path(),
        }
    }
}

fn default_cluster_config_path() -> String {
    "config/cluster.toml".to_string()
}

#[derive(Debug, Deserialize)]
pub struct PathsConfig {
    #[serde(default = "default_workspace_root")]
    pub workspace_root: String,

    #[serde(default = "default_checks_dir")]
    pub checks_dir: String,

    #[serde(default = "default_notifiers_dir")]
    pub notifiers_dir: String,
}

impl Default for PathsConfig {
    fn default() -> Self {
        Self {
            workspace_root: default_workspace_root(),
            checks_dir: default_checks_dir(),
            notifiers_dir: default_notifiers_dir(),
        }
    }
}

fn default_workspace_root() -> String {
    ".".to_string()
}

fn default_checks_dir() -> String {
    "plugins/checks".to_string()
}

fn default_notifiers_dir() -> String {
    "plugins/notifiers".to_string()
}

#[derive(Debug, Deserialize)]
pub struct HttpCheckConfig {
    pub name: String,
    pub url: String,
    pub expected_status: u16,
    pub expected_body_contains: Option<String>,
    pub down_message: String,
}

#[derive(Debug, Deserialize)]
pub struct VmCheckConfig {
    pub name: String,
    pub host: String,
    pub user: String,
    pub ssh_key_path: String,
    pub checks: Vec<String>,
    pub down_message: String,
}

pub fn load_config(path: &str) -> anyhow::Result<AppConfig> {
    let raw = fs::read_to_string(path)?;
    let config: AppConfig = toml::from_str(&raw)?;
    Ok(config)
}
