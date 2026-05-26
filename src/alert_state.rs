use crate::plugin_types::{Incident, Observation};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Ok,
    Failing,
}

#[derive(Debug)]
struct CheckAlertState {
    phase: Phase,
    /// Unix ms when we entered failing phase.
    failing_since_ms: Option<u64>,
    /// Unix ms of last notification sent for this check.
    last_notified_ms: Option<u64>,
}

impl Default for CheckAlertState {
    fn default() -> Self {
        Self {
            phase: Phase::Ok,
            failing_since_ms: None,
            last_notified_ms: None,
        }
    }
}

/// Tracks per-check health and decides when to emit incidents (with cooldown).
#[derive(Debug, Default)]
pub struct AlertManager {
    checks: HashMap<String, CheckAlertState>,
    cooldown_ms: u64,
    notify_on_recovery: bool,
}

impl AlertManager {
    pub fn new(cooldown_seconds: u64, notify_on_recovery: bool) -> Self {
        Self {
            checks: HashMap::new(),
            cooldown_ms: cooldown_seconds.saturating_mul(1000),
            notify_on_recovery,
        }
    }

    /// Returns incidents that should be delivered to notifiers (0, 1, or 2 rare).
    pub fn on_observation(&mut self, obs: &Observation) -> Vec<Incident> {
        let state = self.checks.entry(obs.check_id.clone()).or_default();
        let mut out = Vec::new();

        if obs.ok {
            if state.phase == Phase::Failing {
                if self.notify_on_recovery {
                    out.push(Incident {
                        incident_id: format!("local:{}:recovered", obs.check_id),
                        check_id: obs.check_id.clone(),
                        kind: "service_recovered".to_string(),
                        severity: "info".to_string(),
                        summary: format!("{} recovered: {}", obs.check_id, obs.summary),
                        details: observation_details(obs),
                        ts_unix_ms: obs.ts_unix_ms,
                    });
                }
                state.phase = Phase::Ok;
                state.failing_since_ms = None;
                state.last_notified_ms = None;
            }
            return out;
        }

        // failing observation
        let should_notify = match state.phase {
            Phase::Ok => true,
            Phase::Failing => state
                .last_notified_ms
                .map(|last| obs.ts_unix_ms.saturating_sub(last) >= self.cooldown_ms)
                .unwrap_or(true),
        };

        if state.phase == Phase::Ok {
            state.phase = Phase::Failing;
            state.failing_since_ms = Some(obs.ts_unix_ms);
        }

        if should_notify {
            let severity = obs
                .severity
                .clone()
                .unwrap_or_else(|| "warning".to_string());

            out.push(Incident {
                incident_id: format!("local:{}:failing", obs.check_id),
                check_id: obs.check_id.clone(),
                kind: "service_degraded".to_string(),
                severity,
                summary: obs.summary.clone(),
                details: observation_details(obs),
                ts_unix_ms: obs.ts_unix_ms,
            });
            state.last_notified_ms = Some(obs.ts_unix_ms);
        }

        out
    }

    pub fn was_failing(&self, check_id: &str) -> bool {
        self.checks
            .get(check_id)
            .map(|s| s.phase == Phase::Failing)
            .unwrap_or(false)
    }

    /// Apply cooldown/dedup to incidents produced by the mesh quorum engine.
    pub fn on_incident(&mut self, incident: &Incident) -> Vec<Incident> {
        if incident.kind == "service_recovered" {
            let state = self.checks.entry(incident.check_id.clone()).or_default();
            let mut out = Vec::new();
            if state.phase == Phase::Failing {
                if self.notify_on_recovery {
                    out.push(incident.clone());
                }
                state.phase = Phase::Ok;
                state.failing_since_ms = None;
                state.last_notified_ms = None;
            }
            return out;
        }

        let state = self.checks.entry(incident.check_id.clone()).or_default();
        let mut out = Vec::new();

        let should_notify = match state.phase {
            Phase::Ok => true,
            Phase::Failing => state
                .last_notified_ms
                .map(|last| {
                    incident
                        .ts_unix_ms
                        .saturating_sub(last)
                        >= self.cooldown_ms
                })
                .unwrap_or(true),
        };

        if state.phase == Phase::Ok {
            state.phase = Phase::Failing;
            state.failing_since_ms = Some(incident.ts_unix_ms);
        }

        if should_notify {
            out.push(incident.clone());
            state.last_notified_ms = Some(incident.ts_unix_ms);
        }

        out
    }
}

fn observation_details(obs: &Observation) -> std::collections::BTreeMap<String, String> {
    let mut details = obs.labels.clone();
    details.insert("observer_id".to_string(), obs.observer_id.clone());
    details
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn obs(check_id: &str, ok: bool, ts: u64) -> Observation {
        Observation {
            check_id: check_id.to_string(),
            observer_id: "test-node".to_string(),
            ok,
            severity: None,
            summary: if ok { "OK".into() } else { "FAIL".into() },
            labels: BTreeMap::new(),
            ts_unix_ms: ts,
        }
    }

    #[test]
    fn notifies_once_on_transition_to_failing() {
        let mut mgr = AlertManager::new(300, true);
        let incidents = mgr.on_observation(&obs("api", false, 1_000));
        assert_eq!(incidents.len(), 1);
        assert_eq!(incidents[0].kind, "service_degraded");

        let incidents = mgr.on_observation(&obs("api", false, 2_000));
        assert!(incidents.is_empty());
    }

    #[test]
    fn renotifies_after_cooldown_while_still_failing() {
        let mut mgr = AlertManager::new(300, true);
        mgr.on_observation(&obs("api", false, 0));

        let incidents = mgr.on_observation(&obs("api", false, 300_001));
        assert_eq!(incidents.len(), 1);
    }

    #[test]
    fn recovery_notification_when_enabled() {
        let mut mgr = AlertManager::new(300, true);
        mgr.on_observation(&obs("api", false, 1_000));
        let incidents = mgr.on_observation(&obs("api", true, 2_000));
        assert_eq!(incidents.len(), 1);
        assert_eq!(incidents[0].kind, "service_recovered");
    }
}
