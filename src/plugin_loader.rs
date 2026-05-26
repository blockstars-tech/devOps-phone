use crate::plugin_types::{CheckPluginManifest, NotifierPluginManifest};
use anyhow::Context;
use std::path::{Path, PathBuf};

fn is_toml(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()) == Some("toml")
}

pub fn load_check_plugins(dir: impl AsRef<Path>) -> anyhow::Result<Vec<CheckPluginManifest>> {
    let dir = dir.as_ref();
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }

    for entry in std::fs::read_dir(dir).with_context(|| format!("read_dir {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() || !is_toml(&path) {
            continue;
        }
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("read {}", path.display()))?;
        let manifest: CheckPluginManifest = toml::from_str(&raw)
            .with_context(|| format!("parse TOML {}", path.display()))?;
        out.push(manifest);
    }

    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

pub fn load_notifier_plugins(
    dir: impl AsRef<Path>,
) -> anyhow::Result<Vec<NotifierPluginManifest>> {
    let dir = dir.as_ref();
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }

    for entry in std::fs::read_dir(dir).with_context(|| format!("read_dir {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() || !is_toml(&path) {
            continue;
        }
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("read {}", path.display()))?;
        let manifest: NotifierPluginManifest = toml::from_str(&raw)
            .with_context(|| format!("parse TOML {}", path.display()))?;
        out.push(manifest);
    }

    out.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(out)
}

pub fn resolve_command_path(workspace_root: impl AsRef<Path>, command: &str) -> PathBuf {
    let command_path = PathBuf::from(command);
    if command_path.is_absolute() {
        command_path
    } else {
        workspace_root.as_ref().join(command_path)
    }
}
