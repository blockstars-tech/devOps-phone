use crate::plugin_types::Observation;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Heartbeat {
    pub observer_id: String,
    pub ts_unix_ms: u64,
}

#[derive(Debug, Default)]
pub struct MeshStore {
    observations: RwLock<HashMap<String, Observation>>,
    heartbeats: RwLock<HashMap<String, Heartbeat>>,
}

impl MeshStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn obs_key(check_id: &str, observer_id: &str) -> String {
        format!("{check_id}|{observer_id}")
    }

    pub fn upsert_observation(&self, obs: Observation) {
        let key = Self::obs_key(&obs.check_id, &obs.observer_id);
        if let Ok(mut map) = self.observations.write() {
            map.insert(key, obs);
        }
    }

    pub fn upsert_heartbeat(&self, hb: Heartbeat) {
        if let Ok(mut map) = self.heartbeats.write() {
            map.insert(hb.observer_id.clone(), hb);
        }
    }

    pub fn latest_observation(&self, check_id: &str, observer_id: &str) -> Option<Observation> {
        let key = Self::obs_key(check_id, observer_id);
        self.observations.read().ok()?.get(&key).cloned()
    }

    pub fn latest_heartbeat(&self, observer_id: &str) -> Option<Heartbeat> {
        self.heartbeats
            .read()
            .ok()?
            .get(observer_id)
            .cloned()
    }

    pub fn prune_old(&self, now_ms: u64, observation_ttl_ms: u64) {
        if let Ok(mut map) = self.observations.write() {
            map.retain(|_, obs| now_ms.saturating_sub(obs.ts_unix_ms) <= observation_ttl_ms);
        }
    }

    pub fn all_observations_for_check(&self, check_id: &str) -> Vec<Observation> {
        let Ok(map) = self.observations.read() else {
            return vec![];
        };
        map.values()
            .filter(|o| o.check_id == check_id)
            .cloned()
            .collect()
    }

    pub fn all_observations(&self) -> Vec<Observation> {
        let Ok(map) = self.observations.read() else {
            return vec![];
        };
        map.values().cloned().collect()
    }
}
