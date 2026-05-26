//! Multi-observer mesh: config, sync, quorum evaluation, and elected notifier leadership.

mod auth;
mod client;
mod config;
mod election;
mod quorum;
mod runtime;
mod server;
mod store;

pub use auth::{sign_body, sign_header_value, verify_header};
pub use client::MeshClient;
pub use config::{
    load_cluster_config, mesh_secret, ClusterFile, ClusterSettings, NeighborConfig,
    QuorumPolicy,
};
pub use election::NotifyElection;
pub use quorum::QuorumEvaluator;
pub use runtime::{evaluate_quorum, MeshRuntime};
pub use server::{serve, MeshServerState};
pub use store::{Heartbeat, MeshStore};
