//! Persisted on/off flag for semantic search.

use std::path::{Path, PathBuf};

const SETTINGS_FILE: &str = "settings.json";

fn memory_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("memory")
}

fn settings_path(data_dir: &Path) -> PathBuf {
    memory_dir(data_dir).join(SETTINGS_FILE)
}

/// Local model cache and default model for this data directory.
///
/// `threads` is 0 so [`kas_embed::LocalEmbedder`] starts with its default until the embed job
/// applies the governor budget.
#[must_use]
pub(crate) fn local_embedder_config(data_dir: &Path) -> kas_embed::LocalEmbedderConfig {
    kas_embed::LocalEmbedderConfig {
        cache_dir: data_dir.join("models"),
        model: kas_embed::LocalModel::default(),
        threads: 0,
    }
}

/// Loads `{ "semantic_search": bool }`. Missing or corrupt files mean off.
#[must_use]
pub(crate) fn load_semantic_search(data_dir: &Path) -> bool {
    let path = settings_path(data_dir);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return false,
        Err(err) => {
            tracing::warn!(error = %err, "memory settings could not be read; semantic search stays off");
            return false;
        }
    };
    parse_flag(&bytes).unwrap_or_else(|| {
        tracing::warn!("memory settings are corrupt; semantic search stays off");
        false
    })
}

fn parse_flag(bytes: &[u8]) -> Option<bool> {
    let value: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    value.get("semantic_search")?.as_bool()
}

/// Writes the flag atomically (temp file + rename).
///
/// # Errors
/// Returns an error when the directory or file cannot be written.
pub(crate) fn save_semantic_search(data_dir: &Path, enabled: bool) -> anyhow::Result<()> {
    let dir = memory_dir(data_dir);
    std::fs::create_dir_all(&dir)
        .map_err(|err| anyhow::anyhow!("create memory settings dir: {err}"))?;
    let path = settings_path(data_dir);
    let temp = dir.join(format!(".{SETTINGS_FILE}.tmp"));
    let body = serde_json::json!({ "semantic_search": enabled }).to_string();
    std::fs::write(&temp, body.as_bytes())
        .map_err(|err| anyhow::anyhow!("write memory settings temp: {err}"))?;
    if let Err(err) = std::fs::rename(&temp, &path) {
        let _ = std::fs::remove_file(&temp);
        return Err(anyhow::anyhow!("replace memory settings: {err}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
