//! Forge settings of `project.json`: restored once the secrets and repos of the target exist.

use super::{Job, st};
use kas_app::AppResult;
use rusqlite::{OptionalExtension, Transaction, params};
use serde_json::Value;

impl Job<'_> {
    /// Stores the archived forge settings on a project that has none yet.
    ///
    /// The connection is dropped (with a warning) when its token secret is not in the target, and
    /// repo mappings are kept only for repos the target has.
    pub(super) fn write_forge(&mut self, tx: &Transaction<'_>, head: &Value) -> AppResult<()> {
        let Some(mut forge) = head.get("forge").cloned().filter(Value::is_object) else {
            return Ok(());
        };
        if let Some(token) = forge.pointer("/connection/token").and_then(Value::as_str) {
            let known: Option<i64> = tx
                .query_row(
                    "SELECT 1 FROM secrets WHERE id = ?1 AND project_id = ?2",
                    params![token, self.target],
                    |row| row.get(0),
                )
                .optional()
                .map_err(st)?;
            if known.is_none() {
                forge["connection"] = Value::Null;
                self.warnings.push(
                    "the forge connection is dropped: its token secret is missing".to_owned(),
                );
            }
        }
        let repos = target_repo_ids(tx, &self.target)?;
        if let Some(Value::Array(maps)) = forge.get_mut("repos") {
            maps.retain(|map| {
                map.get("repo")
                    .and_then(Value::as_str)
                    .is_some_and(|id| repos.iter().any(|known| known == id))
            });
        }
        let text = serde_json::to_string(&forge).map_err(st)?;
        tx.execute(
            "UPDATE projects SET forge_json = ?2 WHERE id = ?1 AND forge_json IS NULL",
            params![self.target, text],
        )
        .map_err(st)?;
        Ok(())
    }
}

fn target_repo_ids(tx: &Transaction<'_>, project: &str) -> AppResult<Vec<String>> {
    let text: String = tx
        .query_row(
            "SELECT repos_json FROM projects WHERE id = ?1",
            [project],
            |row| row.get(0),
        )
        .map_err(st)?;
    let repos: Vec<Value> = serde_json::from_str(&text).map_err(st)?;
    Ok(repos
        .iter()
        .filter_map(|repo| repo.get("id").and_then(Value::as_str).map(str::to_owned))
        .collect())
}
