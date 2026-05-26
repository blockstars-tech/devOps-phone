use super::auth::sign_header_value;
use super::config::NeighborConfig;
use super::store::Heartbeat;
use crate::plugin_types::Observation;
use reqwest::Client;
use tracing::{debug, warn};

pub struct MeshClient {
    http: Client,
    secret: String,
    neighbors: Vec<NeighborConfig>,
}

impl MeshClient {
    pub fn new(secret: String, neighbors: Vec<NeighborConfig>) -> Self {
        Self {
            http: Client::new(),
            secret,
            neighbors,
        }
    }

    pub async fn push_observation(
        &self,
        neighbor: &NeighborConfig,
        obs: &Observation,
    ) -> anyhow::Result<()> {
        let url = format!("{}/v1/observations", neighbor.url.trim_end_matches('/'));
        let body = serde_json::to_vec(obs)?;
        let sig = sign_header_value(&self.secret, &body)?;
        self.http
            .post(url)
            .header("X-Devopsphone-Signature", sig)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn push_heartbeat(
        &self,
        neighbor: &NeighborConfig,
        hb: &Heartbeat,
    ) -> anyhow::Result<()> {
        let url = format!("{}/v1/heartbeat", neighbor.url.trim_end_matches('/'));
        let body = serde_json::to_vec(hb)?;
        let sig = sign_header_value(&self.secret, &body)?;
        self.http
            .post(url)
            .header("X-Devopsphone-Signature", sig)
            .header("Content-Type", "application/json")
            .body(body)
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }

    pub async fn pull_observations(
        &self,
        neighbor: &NeighborConfig,
        check_id: Option<&str>,
    ) -> anyhow::Result<Vec<Observation>> {
        let mut url = format!("{}/v1/observations", neighbor.url.trim_end_matches('/'));
        if let Some(id) = check_id {
            url = format!("{url}?check_id={id}");
        }
        let resp = self.http.get(url).send().await?.error_for_status()?;
        Ok(resp.json().await?)
    }

    pub async fn fanout_observation(&self, obs: &Observation) {
        for neighbor in &self.neighbors {
            if let Err(err) = self.push_observation(neighbor, obs).await {
                warn!(neighbor = %neighbor.id, ?err, "mesh push observation failed");
            } else {
                debug!(neighbor = %neighbor.id, "mesh push observation ok");
            }
        }
    }

    pub async fn fanout_heartbeat(&self, hb: &Heartbeat) {
        for neighbor in &self.neighbors {
            if let Err(err) = self.push_heartbeat(neighbor, hb).await {
                warn!(neighbor = %neighbor.id, ?err, "mesh push heartbeat failed");
            }
        }
    }

    pub async fn sync_check(&self, check_id: &str) -> anyhow::Result<Vec<Observation>> {
        let mut merged = Vec::new();
        for neighbor in &self.neighbors {
            match self.pull_observations(neighbor, Some(check_id)).await {
                Ok(mut obs) => merged.append(&mut obs),
                Err(err) => warn!(neighbor = %neighbor.id, check_id, ?err, "mesh pull failed"),
            }
        }
        Ok(merged)
    }
}
