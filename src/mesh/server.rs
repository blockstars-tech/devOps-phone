use super::auth::verify_header;
use super::store::{Heartbeat, MeshStore};
use crate::plugin_types::Observation;
use axum::{
    body::Bytes,
    extract::{Query, State},
    http::{HeaderMap, StatusCode},
    response::IntoResponse,
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use std::sync::Arc;

#[derive(Clone)]
pub struct MeshServerState {
    pub store: Arc<MeshStore>,
    pub secret: String,
}

#[derive(Debug, Deserialize)]
pub struct ObservationsQuery {
    pub check_id: Option<String>,
}

pub fn mesh_router(state: MeshServerState) -> Router {
    Router::new()
        .route(
            "/v1/observations",
            post(post_observation).get(get_observations),
        )
        .route("/v1/heartbeat", post(post_heartbeat))
        .with_state(state)
}

async fn post_observation(
    State(state): State<MeshServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    verify_header(
        &state.secret,
        &body,
        headers
            .get("X-Devopsphone-Signature")
            .and_then(|v| v.to_str().ok()),
    )
    .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let obs: Observation = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    state.store.upsert_observation(obs);
    Ok(StatusCode::NO_CONTENT)
}

async fn post_heartbeat(
    State(state): State<MeshServerState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, StatusCode> {
    verify_header(
        &state.secret,
        &body,
        headers
            .get("X-Devopsphone-Signature")
            .and_then(|v| v.to_str().ok()),
    )
    .map_err(|_| StatusCode::UNAUTHORIZED)?;

    let hb: Heartbeat = serde_json::from_slice(&body).map_err(|_| StatusCode::BAD_REQUEST)?;
    state.store.upsert_heartbeat(hb);
    Ok(StatusCode::NO_CONTENT)
}

async fn get_observations(
    State(state): State<MeshServerState>,
    Query(query): Query<ObservationsQuery>,
) -> impl IntoResponse {
    let obs = match &query.check_id {
        Some(id) => state.store.all_observations_for_check(id),
        None => state.store.all_observations(),
    };
    Json(obs)
}

pub async fn serve(listen_addr: &str, state: MeshServerState) -> anyhow::Result<()> {
    let app = mesh_router(state);
    let listener = tokio::net::TcpListener::bind(listen_addr).await?;
    tracing::info!(%listen_addr, "mesh server listening");
    axum::serve(listener, app).await?;
    Ok(())
}
