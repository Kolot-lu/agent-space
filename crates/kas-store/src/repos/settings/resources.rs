//! Persisted device profile and limits mode.

use crate::db::Db;
use crate::error::StoreError;
use crate::repos::{blocking, execute_unit};
use kas_app::{AppResult, DeviceProfile, LimitsMode, StoredResources};
use rusqlite::{OptionalExtension, params};
use serde_json::{Value, json};

/// Loads stored resources, applying the legacy command-limits rule.
pub(super) async fn load(db: &Db) -> AppResult<StoredResources> {
    blocking(db, move |conn| {
        let payload = conn
            .query_row(
                "SELECT payload FROM settings_resources WHERE id = 1",
                [],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(StoreError::from)?;
        if let Some(payload) = payload {
            return parse_payload(&payload).map_err(Into::into);
        }
        let limits_row: Option<i64> = conn
            .query_row(
                "SELECT id FROM settings_command_limits WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(StoreError::from)?;
        Ok(StoredResources {
            profile: None,
            limits_mode: if limits_row.is_some() {
                LimitsMode::Manual
            } else {
                LimitsMode::Auto
            },
            fast_indexing: true,
            light_lane: true,
        })
    })
    .await
}

/// Upserts the single-row resources JSON payload.
pub(super) async fn save(db: &Db, resources: StoredResources) -> AppResult<()> {
    let payload = encode_payload(resources)?;
    blocking(db, move |conn| {
        execute_unit(
            conn,
            "INSERT INTO settings_resources (id, payload) VALUES (1, ?1)
             ON CONFLICT(id) DO UPDATE SET payload = excluded.payload",
            params![payload],
        )
    })
    .await
}

fn encode_payload(resources: StoredResources) -> Result<String, StoreError> {
    let profile = resources.profile.map(DeviceProfile::as_str);
    serde_json::to_string(&json!({
        "profile": profile,
        "limits_mode": resources.limits_mode.as_str(),
        "fast_indexing": resources.fast_indexing,
        "light_lane": resources.light_lane,
    }))
    .map_err(StoreError::from)
}

fn parse_payload(payload: &str) -> Result<StoredResources, StoreError> {
    let value: Value = serde_json::from_str(payload).map_err(StoreError::from)?;
    let limits_mode = value
        .get("limits_mode")
        .and_then(Value::as_str)
        .and_then(LimitsMode::parse)
        .ok_or_else(|| StoreError::Internal("unknown limits_mode".to_owned()))?;
    let profile = match value.get("profile") {
        None | Some(Value::Null) => None,
        Some(Value::String(label)) => Some(
            DeviceProfile::parse(label)
                .ok_or_else(|| StoreError::Internal(format!("unknown profile `{label}`")))?,
        ),
        Some(_) => {
            return Err(StoreError::Internal(
                "profile must be a string or null".to_owned(),
            ));
        }
    };
    let fast_indexing = value
        .get("fast_indexing")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let light_lane = value
        .get("light_lane")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    Ok(StoredResources {
        profile,
        limits_mode,
        fast_indexing,
        light_lane,
    })
}
