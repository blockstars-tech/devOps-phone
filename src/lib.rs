pub mod alert_state;
pub mod config;
pub mod legacy;
pub mod mesh;
pub mod plugin_loader;
pub mod plugin_types;
pub mod scheduler;
pub mod script_runner;

use config::load_config;
use mesh::{
    load_cluster_config, mesh_secret, serve, MeshRuntime, MeshServerState, MeshStore,
};
use plugin_loader::{load_check_plugins, load_notifier_plugins};
use reqwest::Client;
use scheduler::Scheduler;
use std::sync::Arc;
use tracing_subscriber::EnvFilter;

pub async fn run() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("devopsphone=info".parse()?))
        .init();

    let config_path = std::env::var("DEVOPSPHONE_CONFIG")
        .unwrap_or_else(|_| "config/devopsphone.toml".to_string());
    let config = load_config(&config_path)?;

    tracing::info!(node = %config.node_name, "starting devopsphone");

    if config.legacy_http_checks {
        run_legacy_checks(&config).await?;
    }

    let cluster = if config.cluster.enabled {
        Some(load_cluster_config(&config.cluster.config_path)?)
    } else {
        None
    };

    let secret = cluster
        .as_ref()
        .map(|c| mesh_secret(&c.cluster))
        .transpose()?;

    let mesh_runtime = if let (Some(cluster_file), Some(secret)) = (&cluster, &secret) {
        let store = Arc::new(MeshStore::new());
        let server_state = MeshServerState {
            store: store.clone(),
            secret: secret.clone(),
        };
        let listen = cluster_file.cluster.listen_addr.clone();
        tracing::info!(%listen, "mesh server spawning");
        tokio::spawn(async move {
            if let Err(err) = serve(&listen, server_state).await {
                tracing::error!(?err, "mesh server stopped");
            }
        });
        Some(MeshRuntime::from_cluster(
            cluster_file,
            &config.node_name,
            secret.clone(),
            store,
        ))
    } else {
        None
    };

    let check_plugins = load_check_plugins(&config.paths.checks_dir)?;
    let notifier_plugins = load_notifier_plugins(&config.paths.notifiers_dir)?;

    tracing::info!(
        checks = check_plugins.len(),
        notifiers = notifier_plugins.len(),
        enabled_checks = check_plugins.iter().filter(|p| p.enabled).count(),
        enabled_notifiers = notifier_plugins.iter().filter(|n| n.enabled).count(),
        mesh = mesh_runtime.is_some(),
        "discovered plugins"
    );

    let scheduler = Scheduler::new(&config, check_plugins, notifier_plugins, mesh_runtime);
    scheduler.run_forever().await
}

async fn run_legacy_checks(config: &config::AppConfig) -> anyhow::Result<()> {
    let client = Client::new();

    for http_check in &config.http_checks {
        let result = legacy::run_http_check(&client, http_check).await;
        tracing::info!(check = %result.name, ok = result.ok, msg = %result.message, "legacy http check");
    }

    for vm_check in &config.vm_checks {
        let result = legacy::run_vm_check(vm_check).await;
        tracing::info!(check = %result.name, ok = result.ok, msg = %result.message, "legacy vm check");
    }

    Ok(())
}
