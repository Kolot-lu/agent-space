//! SQLite [`ModelCatalogRepo`](kas_app::ModelCatalogRepo).

use crate::codec::{from_json, to_json};
use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppError, AppResult, ModelCatalogRepo, ModelOption, StoredModelCatalog};
use kas_domain::{ModelId, ProviderId, ReasoningEffort};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

/// SQLite-backed model catalog repository.
#[derive(Clone)]
pub struct SqliteModelCatalogRepo {
    db: Db,
}

impl SqliteModelCatalogRepo {
    pub(crate) fn new(db: Db) -> Self {
        Self { db }
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct StoredModelOptionRow {
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    reasoning_efforts: Vec<String>,
}

#[async_trait::async_trait]
impl ModelCatalogRepo for SqliteModelCatalogRepo {
    async fn load(&self, provider: &ProviderId) -> AppResult<Option<StoredModelCatalog>> {
        let provider_key = provider.as_str().to_owned();
        blocking(&self.db, move |conn| {
            let row = conn
                .query_row(
                    "SELECT provider, provider_version, discovered_at, models
                     FROM provider_model_catalog WHERE provider = ?1",
                    params![provider_key],
                    |row| {
                        Ok((
                            row.get::<_, String>(0)?,
                            row.get::<_, Option<String>>(1)?,
                            row.get::<_, String>(2)?,
                            row.get::<_, String>(3)?,
                        ))
                    },
                )
                .optional()
                .map_err(StoreError::from)?;
            let Some((provider_str, provider_version, discovered_at, models_json)) = row else {
                return Ok(None);
            };
            let provider = ProviderId::new(provider_str).map_err(AppError::from)?;
            let rows: Vec<StoredModelOptionRow> = from_json(&models_json)?;
            let models = rows
                .into_iter()
                .map(row_to_option)
                .collect::<AppResult<Vec<_>>>()?;
            if models.is_empty() {
                return Err(AppError::Storage(
                    "stored model catalog must not be empty".to_owned(),
                ));
            }
            let discovered_at = parse_discovered_at(&discovered_at)?;
            Ok(Some(StoredModelCatalog {
                provider,
                models,
                provider_version,
                discovered_at,
            }))
        })
        .await
    }

    async fn save(&self, catalog: &StoredModelCatalog) -> AppResult<()> {
        catalog.ensure_non_empty()?;
        let provider = catalog.provider.as_str().to_owned();
        let provider_version = catalog.provider_version.clone();
        let discovered_at = format_discovered_at(catalog.discovered_at);
        let rows = catalog
            .models
            .iter()
            .map(|option| StoredModelOptionRow {
                id: option.id.as_str().to_owned(),
                display_name: option.display_name.clone(),
                reasoning_efforts: option
                    .reasoning_efforts
                    .iter()
                    .map(ReasoningEffort::as_str)
                    .map(str::to_owned)
                    .collect(),
            })
            .collect::<Vec<_>>();
        let models = to_json(&rows)?;
        blocking(&self.db, move |conn| {
            execute_unit(
                conn,
                "INSERT INTO provider_model_catalog (provider, provider_version, discovered_at, models)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(provider) DO UPDATE SET
                    provider_version = excluded.provider_version,
                    discovered_at = excluded.discovered_at,
                    models = excluded.models",
                params![provider, provider_version, discovered_at, models],
            )
        })
        .await
    }
}

fn row_to_option(row: StoredModelOptionRow) -> AppResult<ModelOption> {
    let id = ModelId::new(row.id).map_err(AppError::from)?;
    let mut reasoning_efforts = Vec::with_capacity(row.reasoning_efforts.len());
    for effort in row.reasoning_efforts {
        reasoning_efforts.push(ReasoningEffort::new(effort).map_err(AppError::from)?);
    }
    Ok(ModelOption {
        id,
        display_name: row.display_name,
        reasoning_efforts,
    })
}

fn format_discovered_at(at: OffsetDateTime) -> String {
    at.unix_timestamp_nanos().to_string()
}

fn parse_discovered_at(raw: &str) -> AppResult<OffsetDateTime> {
    let nanos: i128 = raw
        .parse()
        .map_err(|err| AppError::Storage(format!("invalid discovered_at `{raw}`: {err}")))?;
    OffsetDateTime::from_unix_timestamp_nanos(nanos)
        .map_err(|err| AppError::Storage(format!("invalid discovered_at nanos: {err}")))
}
