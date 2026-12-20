//! Settings-file helpers for the UI test harness.

use kas_app::{AppError, AppResult};
use std::path::Path;

pub(super) fn read_flag(path: &Path) -> bool {
    std::fs::read_to_string(path)
        .ok()
        .and_then(|body| serde_json::from_str::<serde_json::Value>(&body).ok())
        .and_then(|value| value.get("semantic_search")?.as_bool())
        .unwrap_or(false)
}

pub(super) fn persist_flag(path: &Path, enabled: bool) -> AppResult<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|err| AppError::Provider(format!("create memory settings: {err}")))?;
    }
    let temp = path.with_extension("json.tmp");
    let body = serde_json::json!({ "semantic_search": enabled }).to_string();
    std::fs::write(&temp, body.as_bytes())
        .map_err(|err| AppError::Provider(format!("write memory settings: {err}")))?;
    std::fs::rename(&temp, path)
        .map_err(|err| AppError::Provider(format!("replace memory settings: {err}")))?;
    Ok(())
}
