//! Streams the rows of one spec as JSON values, one at a time.

use super::{Shape, Spec};
use crate::error::StoreError;
use rusqlite::Connection;
use rusqlite::types::{FromSql, ValueRef};
use serde_json::{Map, Number, Value};

/// Calls `emit` with the `data` value of every row of `spec` for `project`.
/// Returns the number of rows.
pub(in crate::archive) fn stream_rows(
    conn: &Connection,
    spec: &Spec,
    project: &str,
    emit: &mut dyn FnMut(Value) -> Result<(), StoreError>,
) -> Result<u64, StoreError> {
    let mut stmt = conn.prepare(spec.sql)?;
    let names: Vec<String> = stmt.column_names().map(str::to_owned).collect();
    let mut rows = stmt.query([project])?;
    let mut count = 0;
    while let Some(row) = rows.next()? {
        let mut value = match spec.shape {
            Shape::Payload => json_column(row.get_ref(0)?, true)?,
            Shape::Columns => columns_object(row, &names, spec)?,
        };
        strip_keys(&mut value, spec.strip);
        emit(value)?;
        count += 1;
    }
    Ok(count)
}

fn columns_object(
    row: &rusqlite::Row<'_>,
    names: &[String],
    spec: &Spec,
) -> Result<Value, StoreError> {
    let mut object = Map::new();
    for (index, name) in names.iter().enumerate() {
        let as_json = spec.json_cols.contains(&name.as_str());
        object.insert(name.clone(), json_column(row.get_ref(index)?, as_json)?);
    }
    Ok(Value::Object(object))
}

/// Plain (non-JSON) conversion of one SQL value.
pub(super) fn row_json(value: ValueRef<'_>) -> Result<Value, StoreError> {
    json_column(value, false)
}

fn json_column(value: ValueRef<'_>, as_json: bool) -> Result<Value, StoreError> {
    Ok(match value {
        ValueRef::Null => Value::Null,
        ValueRef::Integer(number) => Value::Number(number.into()),
        ValueRef::Real(number) => Number::from_f64(number).map_or(Value::Null, Value::Number),
        ValueRef::Text(bytes) => {
            let text = std::str::from_utf8(bytes)
                .map_err(|err| StoreError::Internal(format!("invalid utf-8 in column: {err}")))?;
            if as_json {
                serde_json::from_str(text)?
            } else {
                Value::String(text.to_owned())
            }
        }
        ValueRef::Blob(bytes) => Value::String(hex::encode(bytes)),
    })
}

fn strip_keys(value: &mut Value, keys: &[&str]) {
    if let Value::Object(object) = value {
        for key in keys {
            object.remove(*key);
        }
    }
}

/// Two-column rows of a query bound to one project id.
pub(in crate::archive) fn pairs<A: FromSql, B: FromSql>(
    conn: &Connection,
    sql: &str,
    project: &str,
) -> Result<Vec<(A, B)>, StoreError> {
    let mut stmt = conn.prepare(sql)?;
    let rows = stmt.query_map([project], |row| Ok((row.get(0)?, row.get(1)?)))?;
    Ok(rows.collect::<Result<_, _>>()?)
}
