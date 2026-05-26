use super::config::QuorumPolicy;
use super::store::MeshStore;
use crate::plugin_types::Incident;
use std::collections::BTreeMap;

pub struct QuorumEvaluator {
    pub heartbeat_stale_ms: u64,
    pub observation_stale_ms: u64,
}

impl QuorumEvaluator {
    pub fn evaluate(
        &self,
        policy: &QuorumPolicy,
        store: &MeshStore,
        now_ms: u64,
    ) -> Option<Incident> {
        let mut failing = Vec::new();
        let mut ok_observers = Vec::new();
        let mut silent = Vec::new();

        for observer_id in &policy.observers {
            let hb = store.latest_heartbeat(observer_id);
            let hb_stale = hb
                .as_ref()
                .map(|h| now_ms.saturating_sub(h.ts_unix_ms) > self.heartbeat_stale_ms)
                .unwrap_or(true);

            let obs = store.latest_observation(&policy.check_id, observer_id);
            let obs_stale = obs
                .as_ref()
                .map(|o| now_ms.saturating_sub(o.ts_unix_ms) > self.observation_stale_ms)
                .unwrap_or(true);

            if hb_stale && obs_stale {
                silent.push(observer_id.clone());
                continue;
            }

            let Some(obs) = obs else {
                silent.push(observer_id.clone());
                continue;
            };

            if obs.ok {
                ok_observers.push(observer_id.clone());
            } else {
                failing.push(observer_id.clone());
            }
        }

        if !silent.is_empty() && failing.is_empty() && !ok_observers.is_empty() {
            let silent_list = silent.join(", ");
            let ok_list = ok_observers.join(", ");
            return Some(Incident {
                incident_id: format!("quorum:{}:observer_offline", policy.check_id),
                check_id: policy.check_id.clone(),
                kind: "observer_offline".to_string(),
                severity: "warning".to_string(),
                summary: format!(
                    "Observer(s) offline or stale: {silent_list}. Check still OK via: {ok_list}"
                ),
                details: incident_details(&failing, &ok_observers, &silent),
                ts_unix_ms: now_ms,
            });
        }

        let fail_count = failing.len();

        if fail_count >= policy.critical.min_failing_observers {
            let max = policy.critical.max_failing_observers;
            if max.is_none() || fail_count <= max.unwrap() {
                return Some(Incident {
                    incident_id: format!("quorum:{}:critical", policy.check_id),
                    check_id: policy.check_id.clone(),
                    kind: "service_down".to_string(),
                    severity: policy.critical.severity.clone(),
                    summary: format!(
                        "CRITICAL: {} down from observers: {}",
                        policy.check_id,
                        failing.join(", ")
                    ),
                    details: incident_details(&failing, &ok_observers, &silent),
                    ts_unix_ms: now_ms,
                });
            }
        }

        if fail_count >= policy.warning.min_failing_observers {
            let max = policy.warning.max_failing_observers;
            if max.is_none() || fail_count <= max.unwrap() {
                let ok_list = if ok_observers.is_empty() {
                    "none".to_string()
                } else {
                    ok_observers.join(", ")
                };
                return Some(Incident {
                    incident_id: format!("quorum:{}:warning", policy.check_id),
                    check_id: policy.check_id.clone(),
                    kind: "service_degraded".to_string(),
                    severity: policy.warning.severity.clone(),
                    summary: format!(
                        "WARNING: {} cannot see {} (OK: {})",
                        failing.join(", "),
                        policy.check_id,
                        ok_list
                    ),
                    details: incident_details(&failing, &ok_observers, &silent),
                    ts_unix_ms: now_ms,
                });
            }
        }

        None
    }
}

fn incident_details(
    failing: &[String],
    ok: &[String],
    silent: &[String],
) -> BTreeMap<String, String> {
    let mut d = BTreeMap::new();
    d.insert("failing_observers".into(), failing.join(","));
    d.insert("ok_observers".into(), ok.join(","));
    d.insert("silent_observers".into(), silent.join(","));
    d
}
