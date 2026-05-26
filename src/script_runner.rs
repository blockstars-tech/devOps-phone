use crate::plugin_types::{CheckPluginManifest, Incident, NotifierPluginManifest, Observation};
use crate::plugin_loader::resolve_command_path;
use anyhow::Context;
use std::path::Path;
use tokio::io::AsyncWriteExt;
use tokio::process::Command;
use tokio::time::{timeout, Duration};

pub fn now_unix_ms() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

pub async fn run_check_plugin(
    workspace_root: impl AsRef<Path>,
    observer_id: &str,
    plugin: &CheckPluginManifest,
) -> anyhow::Result<Observation> {
    let workspace_root = workspace_root.as_ref();
    let cmd_path = resolve_command_path(workspace_root, &plugin.command);
    let timeout_s = plugin.timeout_seconds.unwrap_or(15);

    let input = serde_json::json!({
        "check_id": plugin.id,
        "observer_id": observer_id,
        "ts_unix_ms": crate::script_runner::now_unix_ms(),
        "config": plugin.config,
    });

    let mut cmd = Command::new(&cmd_path);
    cmd.args(&plugin.args);
    cmd.env("DEVOPSPHONE_MODE", "check");
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().with_context(|| format!("spawn {}", cmd_path.display()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(&input)?;
        stdin.write_all(&bytes).await?;
    }

    let output = timeout(Duration::from_secs(timeout_s), child.wait_with_output())
        .await
        .with_context(|| format!("timeout after {}s running {}", timeout_s, cmd_path.display()))??;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("check plugin {} failed: {}", plugin.id, stderr.trim());
    }

    let obs: Observation = serde_json::from_slice(&output.stdout)
        .with_context(|| format!("parse observation JSON from plugin {}", plugin.id))?;
    Ok(obs)
}

pub async fn run_notifier_plugin(
    workspace_root: impl AsRef<Path>,
    plugin: &NotifierPluginManifest,
    incident: &Incident,
) -> anyhow::Result<()> {
    let workspace_root = workspace_root.as_ref();
    let cmd_path = resolve_command_path(workspace_root, &plugin.command);

    let input = serde_json::json!({
        "incident": incident,
        "config": plugin.config,
    });

    let mut cmd = Command::new(&cmd_path);
    cmd.args(&plugin.args);
    cmd.env("DEVOPSPHONE_MODE", "notify");
    cmd.stdin(std::process::Stdio::piped());
    cmd.stdout(std::process::Stdio::piped());
    cmd.stderr(std::process::Stdio::piped());

    let mut child = cmd.spawn().with_context(|| format!("spawn {}", cmd_path.display()))?;
    if let Some(mut stdin) = child.stdin.take() {
        let bytes = serde_json::to_vec(&input)?;
        stdin.write_all(&bytes).await?;
    }

    let output = child.wait_with_output().await?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("notifier plugin {} failed: {}", plugin.id, stderr.trim());
    }
    Ok(())
}

