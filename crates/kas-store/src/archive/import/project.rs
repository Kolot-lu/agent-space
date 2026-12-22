//! `project.json` back into the project row, repos, settings and autonomy policy.

use super::values::sql_value;
use super::{Job, st};
use kas_app::AppResult;
use kas_app::ports::{ImportedRepo, RepoPlacement};
use kas_domain::Repo;
use rusqlite::{Transaction, params, params_from_iter, types::Value as Sql};
use serde_json::{Value, json};
use std::path::PathBuf;

const SETTINGS_PROJECT: &str = "INSERT INTO settings_project (project_id, coordinator_provider,
    coordinator_model, coordinator_reasoning_effort, worker_provider, worker_model,
    worker_reasoning_effort) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const SETTINGS_ROLE: &str = "INSERT INTO settings_role (project_id, role, provider, model,
    reasoning_effort) VALUES (?1, ?2, ?3, ?4, ?5)";
const AUTONOMY: &str = "INSERT INTO project_autonomy (project_id, payload) VALUES (?1, ?2)";
const PROJECT: &str = "INSERT INTO projects (id, name, created_at_nanos, repos_json, root,
    description, icon_kind, icon_value, icon_color, isolation, coordinator_can_edit_identity,
    storage_path) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL)";
const SETTINGS_PROJECT_KEYS: [&str; 6] = [
    "coordinator_provider",
    "coordinator_model",
    "coordinator_reasoning_effort",
    "worker_provider",
    "worker_model",
    "worker_reasoning_effort",
];

impl Job<'_> {
    /// Writes the project row and its settings; returns the repos of the target project.
    pub(super) fn write_head(
        &mut self,
        tx: &Transaction<'_>,
        head: &Value,
    ) -> AppResult<Vec<ImportedRepo>> {
        let target = self.target.clone();
        let skip = if self.merging() {
            " ON CONFLICT DO NOTHING"
        } else {
            ""
        };
        let repos = self.repos_json(head, &target)?;
        let root = root_of(&repos, &self.plan.repos);
        let icon = |key: &str| {
            head.pointer(&format!("/icon/{key}"))
                .unwrap_or(&Value::Null)
        };
        let field = |key: &str| head.get(key).unwrap_or(&Value::Null);
        let params: Vec<Sql> = vec![
            Sql::Text(target.clone()),
            sql_value(field("name")).map_err(st)?,
            sql_value(field("created_at_nanos")).map_err(st)?,
            Sql::Text(serde_json::to_string(&repos).map_err(st)?),
            Sql::Text(root),
            sql_value(field("description")).map_err(st)?,
            sql_value(icon("kind")).map_err(st)?,
            sql_value(icon("value")).map_err(st)?,
            sql_value(icon("color")).map_err(st)?,
            sql_value(field("isolation")).map_err(st)?,
            sql_value(field("coordinator_can_edit_identity")).map_err(st)?,
        ];
        tx.execute(&format!("{PROJECT}{skip}"), params_from_iter(params))
            .map_err(st)?;
        self.write_settings(tx, head, skip)?;
        self.read_repos(tx)
    }

    fn write_settings(&self, tx: &Transaction<'_>, head: &Value, skip: &str) -> AppResult<()> {
        let target = &self.target;
        if let Some(row) = head.get("settings_project").filter(|row| row.is_object()) {
            let mut params = vec![Sql::Text(target.clone())];
            for key in SETTINGS_PROJECT_KEYS {
                params.push(sql_value(row.get(key).unwrap_or(&Value::Null)).map_err(st)?);
            }
            tx.execute(
                &format!("{SETTINGS_PROJECT}{skip}"),
                params_from_iter(params),
            )
            .map_err(st)?;
        }
        let roles = head.get("settings_role").and_then(Value::as_array);
        for row in roles.into_iter().flatten() {
            let get = |key: &str| row.get(key).unwrap_or(&Value::Null);
            tx.execute(
                &format!("{SETTINGS_ROLE}{skip}"),
                params![
                    target,
                    sql_value(get("role")).map_err(st)?,
                    sql_value(get("provider")).map_err(st)?,
                    sql_value(get("model")).map_err(st)?,
                    sql_value(get("reasoning_effort")).map_err(st)?,
                ],
            )
            .map_err(st)?;
        }
        if let Some(policy) = head.get("autonomy").filter(|policy| !policy.is_null()) {
            let text = serde_json::to_string(policy).map_err(st)?;
            tx.execute(&format!("{AUTONOMY}{skip}"), params![target, text])
                .map_err(st)?;
        }
        Ok(())
    }

    /// Repos of `project.json` as `Repo` JSON rows with the chosen folders.
    fn repos_json(&self, head: &Value, target: &str) -> AppResult<Vec<Value>> {
        let list = head.get("repos").and_then(Value::as_array);
        let mut out = Vec::new();
        for repo in list.into_iter().flatten() {
            let name = repo.get("name").and_then(Value::as_str).unwrap_or_default();
            let placed = self
                .plan
                .repos
                .iter()
                .find(|item| item.name == name)
                .and_then(|item| item.path.clone());
            let original = repo
                .get("original_path")
                .and_then(Value::as_str)
                .unwrap_or("");
            let path = placed.unwrap_or_else(|| PathBuf::from(original));
            let id = repo
                .get("id")
                .and_then(Value::as_str)
                .map_or_else(|| self.ids.next_uuid().to_string(), str::to_owned);
            let row = json!({
                "id": id,
                "project_id": target,
                "name": repo.get("name"),
                "path": path,
                "default_branch": repo.get("default_branch"),
                "remote": repo.get("remote"),
                "roles": repo.get("roles").cloned().unwrap_or_else(|| json!([])),
                "primary": repo.get("primary").cloned().unwrap_or(Value::Bool(false)),
                "merge_checks": repo.get("merge_checks").cloned().unwrap_or_else(|| json!([])),
            });
            serde_json::from_value::<Repo>(row.clone()).map_err(st)?;
            out.push(row);
        }
        Ok(out)
    }

    /// Repos as stored for the target project (existing ones when merging).
    fn read_repos(&self, tx: &Transaction<'_>) -> AppResult<Vec<ImportedRepo>> {
        let text: String = tx
            .query_row(
                "SELECT repos_json FROM projects WHERE id = ?1",
                [&self.target],
                |row| row.get(0),
            )
            .map_err(st)?;
        let repos: Vec<Repo> = serde_json::from_str(&text).map_err(st)?;
        Ok(repos
            .into_iter()
            .map(|repo| ImportedRepo {
                id: repo.id(),
                name: repo.name().as_str().to_owned(),
                placed: self.is_placed(repo.name().as_str(), repo.path()),
                path: repo.path().to_path_buf(),
            })
            .collect())
    }

    fn is_placed(&self, name: &str, path: &std::path::Path) -> bool {
        match self.plan.repos.iter().find(|item| item.name == name) {
            Some(item) => item.path.is_some(),
            None => path.exists(),
        }
    }
}

/// Folder of the primary repo, else the first placed one; empty when none is placed.
fn root_of(repos: &[Value], placements: &[RepoPlacement]) -> String {
    let placed = |repo: &&Value| {
        let name = repo.get("name").and_then(Value::as_str).unwrap_or_default();
        placements
            .iter()
            .any(|item| item.name == name && item.path.is_some())
    };
    let pick = repos
        .iter()
        .filter(placed)
        .find(|repo| repo.get("primary").and_then(Value::as_bool) == Some(true))
        .or_else(|| repos.iter().find(placed));
    pick.and_then(|repo| repo.get("path").and_then(Value::as_str))
        .unwrap_or_default()
        .to_owned()
}
