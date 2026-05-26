use anyhow::Context;
use serde::Deserialize;
use std::fs;

#[derive(Debug, Clone, Deserialize)]
pub struct ClusterFile {
    pub cluster: ClusterSettings,
    #[serde(default)]
    pub neighbors: Vec<NeighborConfig>,
    #[serde(default)]
    pub policies: Vec<QuorumPolicy>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ClusterSettings {
    pub listen_addr: String,
    #[serde(default = "default_shared_secret_env")]
    pub shared_secret_env: String,
    #[serde(default = "default_observation_ttl")]
    pub observation_ttl_seconds: u64,
    #[serde(default = "default_heartbeat_stale")]
    pub heartbeat_stale_seconds: u64,
    /// Node IDs allowed to send external notifications. Elect one leader per incident.
    #[serde(default)]
    pub notify_nodes: Vec<String>,
}

fn default_shared_secret_env() -> String {
    "DEVOPSPHONE_MESH_SECRET".to_string()
}

fn default_observation_ttl() -> u64 {
    180
}

fn default_heartbeat_stale() -> u64 {
    120
}

#[derive(Debug, Clone, Deserialize)]
pub struct NeighborConfig {
    pub id: String,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct QuorumPolicy {
    pub check_id: String,
    pub observers: Vec<String>,
    pub warning: PolicyThreshold,
    pub critical: PolicyThreshold,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PolicyThreshold {
    pub min_failing_observers: usize,
    #[serde(default)]
    pub max_failing_observers: Option<usize>,
    pub severity: String,
}

pub fn load_cluster_config(path: &str) -> anyhow::Result<ClusterFile> {
    let raw = fs::read_to_string(path)?;
    Ok(toml::from_str(&raw)?)
}

pub fn mesh_secret(cluster: &ClusterSettings) -> anyhow::Result<String> {
    let key = &cluster.shared_secret_env;
    std::env::var(key).with_context(|| format!("mesh secret env var {key} not set"))
}

/// Effective notifier candidates: configured list, or self + neighbors if unset.
pub fn effective_notify_nodes(cluster: &ClusterFile, self_node_id: &str) -> Vec<String> {
    if !cluster.cluster.notify_nodes.is_empty() {
        return cluster.cluster.notify_nodes.clone();
    }

    let mut nodes = vec![self_node_id.to_string()];
    for n in &cluster.neighbors {
        nodes.push(n.id.clone());
    }
    nodes.sort();
    nodes.dedup();
    nodes
}
