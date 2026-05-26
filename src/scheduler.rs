use crate::alert_state::AlertManager;
use crate::config::AppConfig;
use crate::mesh::{evaluate_quorum, Heartbeat, MeshRuntime};
use crate::plugin_types::{CheckPluginManifest, Incident, NotifierPluginManifest};
use crate::script_runner::{now_unix_ms, run_check_plugin, run_notifier_plugin};
use anyhow::Context;
use std::path::PathBuf;
use std::time::Instant;
use tokio::time::{sleep, Duration};
use tracing::{error, info, warn};

struct ScheduledCheck {
    plugin: CheckPluginManifest,
    last_run: Option<Instant>,
}

pub struct Scheduler {
    workspace_root: PathBuf,
    observer_id: String,
    tick: Duration,
    checks: Vec<ScheduledCheck>,
    notifiers: Vec<NotifierPluginManifest>,
    alert_manager: AlertManager,
    mesh: Option<MeshRuntime>,
}

impl Scheduler {
    pub fn new(
        config: &AppConfig,
        check_plugins: Vec<CheckPluginManifest>,
        notifier_plugins: Vec<NotifierPluginManifest>,
        mesh: Option<MeshRuntime>,
    ) -> Self {
        let checks = check_plugins
            .into_iter()
            .filter(|p| p.enabled)
            .map(|plugin| ScheduledCheck {
                plugin,
                last_run: None,
            })
            .collect();

        let notifiers = notifier_plugins.into_iter().filter(|n| n.enabled).collect();

        Self {
            workspace_root: PathBuf::from(&config.paths.workspace_root),
            observer_id: config.node_name.clone(),
            tick: Duration::from_secs(config.tick_seconds),
            checks,
            notifiers,
            alert_manager: AlertManager::new(
                config.notify_cooldown_seconds,
                config.notify_on_recovery,
            ),
            mesh,
        }
    }

    pub async fn run_forever(self) -> anyhow::Result<()> {
        let mut scheduler = self;
        info!(
            observer = %scheduler.observer_id,
            checks = scheduler.checks.len(),
            notifiers = scheduler.notifiers.len(),
            mesh = scheduler.mesh.is_some(),
            tick_secs = scheduler.tick.as_secs(),
            "scheduler started"
        );

        loop {
            if let Err(err) = scheduler.tick_once().await {
                error!(?err, "scheduler tick failed");
            }
            sleep(scheduler.tick).await;
        }
    }

    async fn tick_once(&mut self) -> anyhow::Result<()> {
        let now = Instant::now();
        let now_ms = now_unix_ms();
        let mut pending_incidents = Vec::new();

        if let Some(mesh) = &self.mesh {
            mesh.store.prune_old(now_ms, mesh.observation_ttl_ms);
            let hb = Heartbeat {
                observer_id: mesh.observer_id.clone(),
                ts_unix_ms: now_ms,
            };
            mesh.store.upsert_heartbeat(hb.clone());
            mesh.client.fanout_heartbeat(&hb).await;
        }

        for scheduled in &mut self.checks {
            let interval = Duration::from_secs(scheduled.plugin.interval_seconds);
            let due = scheduled
                .last_run
                .map(|last| now.duration_since(last) >= interval)
                .unwrap_or(true);

            if !due {
                continue;
            }

            scheduled.last_run = Some(now);
            let plugin = &scheduled.plugin;

            match run_check_plugin(&self.workspace_root, &self.observer_id, plugin).await {
                Ok(obs) => {
                    if obs.ok {
                        info!(check_id = %obs.check_id, summary = %obs.summary, "check ok");
                    } else {
                        warn!(check_id = %obs.check_id, summary = %obs.summary, "check failed");
                    }

                    let uses_quorum = self
                        .mesh
                        .as_ref()
                        .map(|m| m.policy_check_ids.contains(&obs.check_id))
                        .unwrap_or(false);

                    if let Some(mesh) = &self.mesh {
                        mesh.store.upsert_observation(obs.clone());
                        mesh.client.fanout_observation(&obs).await;
                    }

                    if !uses_quorum {
                        pending_incidents.extend(self.alert_manager.on_observation(&obs));
                    }
                }
                Err(err) => {
                    error!(check_id = %plugin.id, ?err, "check plugin error");
                }
            }
        }

        if let Some(mesh) = self.mesh.as_ref() {
            pending_incidents.extend(evaluate_quorum(mesh, &mut self.alert_manager, now_ms).await);
        }

        for incident in pending_incidents {
            self.dispatch_incident(&incident, now_ms).await?;
        }

        Ok(())
    }

    async fn dispatch_incident(&self, incident: &Incident, now_ms: u64) -> anyhow::Result<()> {
        if self.notifiers.is_empty() {
            info!(
                incident_id = %incident.incident_id,
                summary = %incident.summary,
                "incident (no notifiers enabled)"
            );
            return Ok(());
        }

        if let Some(mesh) = &self.mesh {
            if !mesh
                .election
                .is_leader(&self.observer_id, incident, &mesh.store, now_ms)
            {
                let leader = mesh.election.leader_for_incident(
                    incident,
                    &mesh.store,
                    &self.observer_id,
                    now_ms,
                );
                info!(
                    incident_id = %incident.incident_id,
                    leader = %leader,
                    self_node = %self.observer_id,
                    "skipping notify (not elected leader)"
                );
                return Ok(());
            }
        }

        for notifier in &self.notifiers {
            run_notifier_plugin(&self.workspace_root, notifier, incident)
                .await
                .with_context(|| format!("notifier {}", notifier.id))?;
        }

        info!(
            incident_id = %incident.incident_id,
            severity = %incident.severity,
            summary = %incident.summary,
            notifiers = self.notifiers.len(),
            "incident dispatched (elected leader)"
        );
        Ok(())
    }
}
