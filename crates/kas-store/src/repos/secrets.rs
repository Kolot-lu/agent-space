//! SQLite [`SecretRepo`](kas_app::ports::SecretRepo). Values never enter this table.

use crate::codec::to_json;
use crate::db::Db;
use crate::error::StoreError;
use kas_app::ports::SecretRepo;
use kas_app::{AppError, AppResult};
use kas_domain::{ProjectId, Secret, SecretId, SecretScope, SecretUse};
use rusqlite::{Connection, OptionalExtension, params};

/// SQLite-backed secret metadata.
#[derive(Clone)]
pub struct SqliteSecretRepo {
    db: Db,
}

impl SqliteSecretRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[async_trait::async_trait]
impl SecretRepo for SqliteSecretRepo {
    async fn save(&self, secret: &Secret) -> AppResult<()> {
        let row = SecretRow::from_secret(secret).map_err(AppError::from)?;
        crate::repos::blocking(&self.db, move |conn| persist(conn, &row)).await
    }

    async fn get(&self, id: SecretId) -> AppResult<Option<Secret>> {
        let key = id.to_string();
        crate::repos::blocking(&self.db, move |conn| {
            crate::repos::decode_optional_payload(crate::repos::get_payload_by_id(
                conn, "secrets", &key,
            )?)
        })
        .await
    }

    async fn list_by_project(&self, project: ProjectId) -> AppResult<Vec<Secret>> {
        let project = project.to_string();
        crate::repos::blocking(&self.db, move |conn| {
            crate::repos::query_payloads(
                conn,
                "SELECT payload FROM secrets
                 WHERE project_id = ?1
                 ORDER BY name ASC, env ASC",
                params![project],
            )
        })
        .await
    }

    async fn delete(&self, id: SecretId) -> AppResult<()> {
        let key = id.to_string();
        crate::repos::blocking(&self.db, move |conn| {
            crate::repos::execute_unit(conn, "DELETE FROM secrets WHERE id = ?1", params![key])
        })
        .await
    }

    async fn record_use(&self, used: &SecretUse) -> AppResult<()> {
        let id = used.id().to_string();
        let secret_id = used.secret().to_string();
        let project_id = used.project().to_string();
        let payload = to_json(used).map_err(AppError::from)?;
        crate::repos::blocking(&self.db, move |conn| {
            crate::repos::execute_unit(
                conn,
                "INSERT INTO secret_uses (id, secret_id, project_id, payload)
                 VALUES (?1, ?2, ?3, ?4)",
                params![id, secret_id, project_id, payload],
            )
        })
        .await
    }

    async fn list_uses(&self, project: ProjectId, limit: usize) -> AppResult<Vec<SecretUse>> {
        let project = project.to_string();
        crate::repos::blocking(&self.db, move |conn| {
            let mut items: Vec<SecretUse> = crate::repos::query_payloads(
                conn,
                "SELECT payload FROM secret_uses WHERE project_id = ?1",
                params![project],
            )?;
            items.sort_by_key(|used| std::cmp::Reverse(used.at()));
            items.truncate(limit);
            Ok(items)
        })
        .await
    }
}

struct SecretRow {
    id: String,
    project_id: String,
    scope_kind: &'static str,
    scope_repo: String,
    env: String,
    name: String,
    payload: String,
}

impl SecretRow {
    fn from_secret(secret: &Secret) -> Result<Self, StoreError> {
        let (scope_kind, scope_repo) = scope_columns(secret.scope());
        Ok(Self {
            id: secret.id().to_string(),
            project_id: secret.project().to_string(),
            scope_kind,
            scope_repo,
            env: secret.env().as_str().to_owned(),
            name: secret.name().as_str().to_owned(),
            payload: to_json(secret)?,
        })
    }
}

fn persist(conn: &Connection, row: &SecretRow) -> AppResult<()> {
    if let Some(existing) = unique_owner(conn, row)?
        && existing != row.id
    {
        return Err(AppError::AlreadyExists {
            entity: "secret",
            id: row.name.clone(),
        });
    }
    crate::repos::execute_unit(
        conn,
        "INSERT INTO secrets (id, project_id, scope_kind, scope_repo, env, name, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
         ON CONFLICT(id) DO UPDATE SET
            project_id = excluded.project_id,
            scope_kind = excluded.scope_kind,
            scope_repo = excluded.scope_repo,
            env = excluded.env,
            name = excluded.name,
            payload = excluded.payload",
        params![
            row.id,
            row.project_id,
            row.scope_kind,
            row.scope_repo,
            row.env,
            row.name,
            row.payload
        ],
    )
}

fn unique_owner(conn: &Connection, row: &SecretRow) -> AppResult<Option<String>> {
    conn.query_row(
        "SELECT id FROM secrets
         WHERE project_id = ?1 AND scope_kind = ?2 AND scope_repo = ?3
           AND env = ?4 AND name = ?5",
        params![
            row.project_id,
            row.scope_kind,
            row.scope_repo,
            row.env,
            row.name
        ],
        |found| found.get(0),
    )
    .optional()
    .map_err(StoreError::from)
    .map_err(AppError::from)
}

fn scope_columns(scope: SecretScope) -> (&'static str, String) {
    match scope {
        SecretScope::Project => ("project", String::new()),
        SecretScope::Repo { repo } => ("repo", repo.to_string()),
    }
}
