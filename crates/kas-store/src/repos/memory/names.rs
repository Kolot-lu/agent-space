//! Enum ↔ SQL text helpers shared by memory repositories.

use crate::codec::parse_id;
use kas_app::{AppError, AppResult};
use kas_domain::{ChunkSource, MemoryRecordId, PhaseId, PlanNodeId, PlanRef, RecordLink, TaskId};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};

pub(crate) use crate::codec::{enum_text, parse_enum};

/// JSON-encodes `value` for a TEXT column.
pub(crate) fn json_text<T: Serialize>(value: &T) -> AppResult<String> {
    serde_json::to_string(value).map_err(|err| AppError::Storage(err.to_string()))
}

/// JSON-decodes a TEXT column.
pub(crate) fn parse_json<T: DeserializeOwned>(raw: &str, field: &str) -> AppResult<T> {
    serde_json::from_str(raw)
        .map_err(|err| AppError::Storage(format!("invalid {field} JSON: {err}")))
}

/// Builds `?,?,?` placeholders for an `IN` clause.
pub(crate) fn placeholders(count: usize) -> String {
    std::iter::repeat_n("?", count)
        .collect::<Vec<_>>()
        .join(", ")
}

/// Encodes record links. Domain serde cannot emit internally tagged newtype variants.
pub(crate) fn encode_links(links: &[RecordLink]) -> AppResult<String> {
    let values: Vec<Value> = links.iter().map(link_value).collect();
    json_text(&values)
}

/// Decodes record links written by [`encode_links`].
pub(crate) fn decode_links(raw: &str) -> AppResult<Vec<RecordLink>> {
    let values: Vec<Value> = parse_json(raw, "links")?;
    values.iter().map(parse_link).collect()
}

/// Encodes a chunk source. Domain serde cannot emit internally tagged newtype variants.
pub(crate) fn encode_source(source: &ChunkSource) -> AppResult<String> {
    json_text(&source_value(source))
}

/// Decodes a chunk source written by [`encode_source`].
pub(crate) fn decode_source(raw: &str) -> AppResult<ChunkSource> {
    parse_source(&parse_json(raw, "chunk source")?)
}

fn link_value(link: &RecordLink) -> Value {
    match link {
        RecordLink::Path(path) => json!({"type": "path", "path": path}),
        RecordLink::Task(id) => json!({"type": "task", "id": id.to_string()}),
        RecordLink::Record(id) => json!({"type": "record", "id": id.to_string()}),
    }
}

fn parse_link(value: &Value) -> AppResult<RecordLink> {
    let kind = required_str(value, "type", "link")?;
    match kind {
        "path" => Ok(RecordLink::Path(
            required_str(value, "path", "link")?.to_owned(),
        )),
        "task" => Ok(RecordLink::Task(parse_id::<TaskId>(
            required_str(value, "id", "link")?,
            "task",
        )?)),
        "record" => Ok(RecordLink::Record(parse_id::<MemoryRecordId>(
            required_str(value, "id", "link")?,
            "record",
        )?)),
        other => Err(AppError::Storage(format!(
            "unknown record link type `{other}`"
        ))),
    }
}

fn source_value(source: &ChunkSource) -> Value {
    match source {
        ChunkSource::Record(id) => json!({"type": "record", "id": id.to_string()}),
        ChunkSource::Symbol { path, qualified } => {
            json!({"type": "symbol", "path": path, "qualified": qualified})
        }
        ChunkSource::Summary { path } => json!({"type": "summary", "path": path}),
        ChunkSource::Plan(plan) => plan_source_value(*plan),
    }
}

fn plan_source_value(plan: PlanRef) -> Value {
    match plan {
        PlanRef::Node(id) => json!({"type": "plan", "plan": "node", "id": id.to_string()}),
        PlanRef::Phase(id) => json!({"type": "plan", "plan": "phase", "id": id.to_string()}),
        PlanRef::Task(id) => json!({"type": "plan", "plan": "task", "id": id.to_string()}),
    }
}

fn parse_source(value: &Value) -> AppResult<ChunkSource> {
    let kind = required_str(value, "type", "chunk source")?;
    match kind {
        "record" => Ok(ChunkSource::Record(parse_id::<MemoryRecordId>(
            required_str(value, "id", "chunk source")?,
            "record",
        )?)),
        "symbol" => Ok(ChunkSource::Symbol {
            path: required_str(value, "path", "chunk source")?.to_owned(),
            qualified: required_str(value, "qualified", "chunk source")?.to_owned(),
        }),
        "summary" => Ok(ChunkSource::Summary {
            path: required_str(value, "path", "chunk source")?.to_owned(),
        }),
        "plan" => Ok(ChunkSource::Plan(parse_plan_ref(value)?)),
        other => Err(AppError::Storage(format!(
            "unknown chunk source type `{other}`"
        ))),
    }
}

fn parse_plan_ref(value: &Value) -> AppResult<PlanRef> {
    let kind = required_str(value, "plan", "chunk source")?;
    let id = required_str(value, "id", "chunk source")?;
    match kind {
        "node" => Ok(PlanRef::Node(parse_id::<PlanNodeId>(id, "plan node")?)),
        "phase" => Ok(PlanRef::Phase(parse_id::<PhaseId>(id, "plan phase")?)),
        "task" => Ok(PlanRef::Task(parse_id::<TaskId>(id, "plan task")?)),
        other => Err(AppError::Storage(format!(
            "unknown plan source kind `{other}`"
        ))),
    }
}

fn required_str<'a>(value: &'a Value, field: &str, ctx: &str) -> AppResult<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Storage(format!("{ctx} missing `{field}`")))
}
