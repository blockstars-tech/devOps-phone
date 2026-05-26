use super::store::MeshStore;
use crate::plugin_types::Incident;
use sha2::{Digest, Sha256};

/// Deterministic notifier leader election across mesh nodes.
#[derive(Debug, Clone)]
pub struct NotifyElection {
    pub notify_nodes: Vec<String>,
    pub heartbeat_stale_ms: u64,
}

impl NotifyElection {
    pub fn is_leader(
        &self,
        self_node_id: &str,
        incident: &Incident,
        store: &MeshStore,
        now_ms: u64,
    ) -> bool {
        let leader = self.leader_for_incident(incident, store, self_node_id, now_ms);
        leader.as_str() == self_node_id
    }

    pub fn leader_for_incident(
        &self,
        incident: &Incident,
        store: &MeshStore,
        self_node_id: &str,
        now_ms: u64,
    ) -> String {
        let candidates = self.alive_candidates(store, self_node_id, now_ms);
        elect_leader(&incident.incident_id, &candidates)
            .unwrap_or_else(|| self_node_id.to_string())
    }

    /// Candidates for leader election. Uses the full `notify_nodes` list so every
    /// node computes the same leader. Nodes with a **stale** heartbeat are excluded;
    /// missing heartbeat is treated as alive (not yet synced).
    fn alive_candidates(&self, store: &MeshStore, self_node_id: &str, now_ms: u64) -> Vec<String> {
        let mut candidates: Vec<String> = self
            .notify_nodes
            .iter()
            .filter(|id| {
                if **id == self_node_id {
                    return true;
                }
                match store.latest_heartbeat(id) {
                    Some(hb) => {
                        now_ms.saturating_sub(hb.ts_unix_ms) <= self.heartbeat_stale_ms
                    }
                    None => true,
                }
            })
            .cloned()
            .collect();

        if !candidates.iter().any(|id| id == self_node_id) {
            candidates.push(self_node_id.to_string());
        }

        candidates.sort();
        candidates.dedup();
        candidates
    }
}

fn elect_leader(incident_key: &str, candidates: &[String]) -> Option<String> {
    candidates
        .iter()
        .min_by_key(|node_id| election_score(incident_key, node_id))
        .cloned()
}

fn election_score(incident_key: &str, node_id: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"devopsphone-notify-v1");
    hasher.update(incident_key.as_bytes());
    hasher.update(node_id.as_bytes());
    hasher.finalize().into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin_types::Incident;
    use std::collections::BTreeMap;

    fn incident(id: &str) -> Incident {
        Incident {
            incident_id: id.into(),
            check_id: "api".into(),
            kind: "service_degraded".into(),
            severity: "warning".into(),
            summary: "fail".into(),
            details: BTreeMap::new(),
            ts_unix_ms: 1,
        }
    }

    #[test]
    fn same_incident_same_leader() {
        let e = NotifyElection {
            notify_nodes: vec!["a".into(), "b".into(), "c".into()],
            heartbeat_stale_ms: 60_000,
        };
        let store = MeshStore::new();
        let inc = incident("quorum:api:warning");
        let l1 = e.leader_for_incident(&inc, &store, "a", 0);
        let l2 = e.leader_for_incident(&inc, &store, "b", 0);
        assert_eq!(l1, l2);
    }

    #[test]
    fn only_one_leader_among_candidates() {
        let e = NotifyElection {
            notify_nodes: vec!["node-1".into(), "node-2".into(), "node-3".into()],
            heartbeat_stale_ms: 60_000,
        };
        let store = MeshStore::new();
        let inc = incident("quorum:api:critical");
        let leader = e.leader_for_incident(&inc, &store, "node-1", 0);
        let leaders: Vec<bool> = ["node-1", "node-2", "node-3"]
            .iter()
            .map(|id| e.is_leader(id, &inc, &store, 0))
            .collect();
        assert_eq!(leaders.iter().filter(|&&x| x).count(), 1);
        assert!(e.is_leader(&leader, &inc, &store, 0));
    }
}
