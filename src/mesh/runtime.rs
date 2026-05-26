use super::client::MeshClient;
use super::config::{effective_notify_nodes, ClusterFile};
use super::election::NotifyElection;
use super::quorum::QuorumEvaluator;
use super::store::MeshStore;
use crate::alert_state::AlertManager;
use crate::plugin_types::Incident;
use std::collections::HashSet;
use std::sync::Arc;

pub struct MeshRuntime {
    pub store: Arc<MeshStore>,
    pub client: MeshClient,
    pub policies: Vec<super::config::QuorumPolicy>,
    pub policy_check_ids: HashSet<String>,
    pub evaluator: QuorumEvaluator,
    pub election: NotifyElection,
    pub observation_ttl_ms: u64,
    pub observer_id: String,
}

impl MeshRuntime {
    pub fn from_cluster(
        cluster: &ClusterFile,
        self_node_id: &str,
        secret: String,
        store: Arc<MeshStore>,
    ) -> Self {
        let observation_ttl_ms = cluster.cluster.observation_ttl_seconds.saturating_mul(1000);
        let heartbeat_stale_ms = cluster.cluster.heartbeat_stale_seconds.saturating_mul(1000);
        let policy_check_ids = cluster
            .policies
            .iter()
            .map(|p| p.check_id.clone())
            .collect();

        Self {
            store,
            client: MeshClient::new(secret, cluster.neighbors.clone()),
            policies: cluster.policies.clone(),
            policy_check_ids,
            evaluator: QuorumEvaluator {
                heartbeat_stale_ms,
                observation_stale_ms: observation_ttl_ms,
            },
            election: NotifyElection {
                notify_nodes: effective_notify_nodes(cluster, self_node_id),
                heartbeat_stale_ms,
            },
            observation_ttl_ms,
            observer_id: self_node_id.to_string(),
        }
    }
}

pub async fn evaluate_quorum(
    mesh: &MeshRuntime,
    alert_manager: &mut AlertManager,
    now_ms: u64,
) -> Vec<Incident> {
    let mut out = Vec::new();

    for policy in &mesh.policies {
        if let Ok(remote) = mesh.client.sync_check(&policy.check_id).await {
            for obs in remote {
                mesh.store.upsert_observation(obs);
            }
        }

        if let Some(incident) = mesh.evaluator.evaluate(policy, &mesh.store, now_ms) {
            out.extend(alert_manager.on_incident(&incident));
        } else if alert_manager.was_failing(&policy.check_id) {
            let recovery = Incident {
                incident_id: format!("quorum:{}:recovered", policy.check_id),
                check_id: policy.check_id.clone(),
                kind: "service_recovered".to_string(),
                severity: "info".to_string(),
                summary: format!("{} recovered (quorum OK)", policy.check_id),
                details: Default::default(),
                ts_unix_ms: now_ms,
            };
            out.extend(alert_manager.on_incident(&recovery));
        }
    }

    out
}
