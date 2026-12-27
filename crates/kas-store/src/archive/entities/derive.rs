//! Index columns of payload tables, computed from the typed row exactly as each
//! repository stores it. Used when a row of an archive is written back.

use crate::codec::{time_to_nanos, to_json};
use crate::error::StoreError;
use crate::repos::asks_json;
use kas_domain::{
    FeedEntry, PermissionRequest, PermissionStatus, Question, Report, Secret, SecretScope,
    TaskReviewRecord,
};
use rusqlite::types::Value as Sql;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Turns the `data` of a row into the parameters of its insert.
pub(in crate::archive) type Derive = fn(&Value) -> Result<Vec<Sql>, StoreError>;

fn typed<T: DeserializeOwned>(data: &Value) -> Result<T, StoreError> {
    Ok(serde_json::from_value(data.clone())?)
}

fn text<T: ToString + ?Sized>(value: &T) -> Sql {
    Sql::Text(value.to_string())
}

fn opt_text(value: Option<impl ToString>) -> Sql {
    value.map_or(Sql::Null, |item| text(&item))
}

fn nanos(at: time::OffsetDateTime) -> Result<Sql, StoreError> {
    Ok(Sql::Integer(time_to_nanos(at)?))
}

pub(in crate::archive) fn report(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: Report = typed(data)?;
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        opt_text(row.task()),
        nanos(row.created_at())?,
        Sql::Text(to_json(&row)?),
    ])
}

pub(in crate::archive) fn review(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: TaskReviewRecord = typed(data)?;
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        text(&row.task()),
        text(&row.author()),
        text(&row.state().name()),
        Sql::Text(to_json(&row)?),
        nanos(row.requested_at())?,
        row.finished_at().map_or(Ok(Sql::Null), nanos)?,
    ])
}

pub(in crate::archive) fn feed_entry(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: FeedEntry = typed(data)?;
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        nanos(row.at())?,
        Sql::Text(to_json(&row)?),
    ])
}

pub(in crate::archive) fn question(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: Question = typed(data)?;
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        text(&row.asker()),
        opt_text(row.task()),
        text(&row.status().name()),
        text(&row.fingerprint()),
        nanos(row.created_at())?,
        row.answered_at().map_or(Ok(Sql::Null), nanos)?,
        Sql::Text(to_json(&row)?),
    ])
}

pub(in crate::archive) fn question_asks(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: Question = typed(data)?;
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        Sql::Text(asks_json(&row).map_err(|err| StoreError::Internal(err.to_string()))?),
    ])
}

pub(in crate::archive) fn permission_request(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: PermissionRequest = typed(data)?;
    let pending = matches!(row.status(), PermissionStatus::Pending);
    Ok(vec![
        text(&row.id()),
        text(&row.agent_id()),
        nanos(row.created_at())?,
        Sql::Integer(i64::from(pending)),
        Sql::Text(to_json(&row)?),
    ])
}

pub(in crate::archive) fn secret(data: &Value) -> Result<Vec<Sql>, StoreError> {
    let row: Secret = typed(data)?;
    let (kind, repo) = match row.scope() {
        SecretScope::Project => ("project", String::new()),
        SecretScope::Repo { repo } => ("repo", repo.to_string()),
    };
    Ok(vec![
        text(&row.id()),
        text(&row.project()),
        text(&kind),
        text(&repo),
        text(&row.env().as_str()),
        text(&row.name().as_str()),
        Sql::Text(to_json(&row)?),
    ])
}

/// Imported agents are history: stopped, with no workspace and no provider session.
pub(in crate::archive) fn fresh_agent(data: &mut Value) {
    if let Value::Object(object) = data {
        object.insert("status".to_owned(), json!({ "type": "stopped" }));
        object.insert("workspace".to_owned(), Value::Null);
        object.remove("worktree_path");
        object.remove("session_id");
    }
}
