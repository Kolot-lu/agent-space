//! JSON values as SQL parameters.

use crate::error::StoreError;
use rusqlite::types::Value as Sql;
use serde_json::Value;

/// SQL parameter for one JSON value: objects and arrays become JSON text.
pub(super) fn sql_value(value: &Value) -> Result<Sql, StoreError> {
    Ok(match value {
        Value::Null => Sql::Null,
        Value::Bool(flag) => Sql::Integer(i64::from(*flag)),
        Value::Number(number) => number.as_i64().map_or_else(
            || Sql::Real(number.as_f64().unwrap_or_default()),
            Sql::Integer,
        ),
        Value::String(text) => Sql::Text(text.clone()),
        Value::Array(_) | Value::Object(_) => Sql::Text(serde_json::to_string(value)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn scalars_and_json_become_sql() {
        assert_eq!(sql_value(&json!(null)).ok(), Some(Sql::Null));
        assert_eq!(sql_value(&json!(true)).ok(), Some(Sql::Integer(1)));
        assert_eq!(sql_value(&json!(7)).ok(), Some(Sql::Integer(7)));
        assert_eq!(sql_value(&json!(0.5)).ok(), Some(Sql::Real(0.5)));
        assert_eq!(
            sql_value(&json!({"a": 1})).ok(),
            Some(Sql::Text(r#"{"a":1}"#.to_owned()))
        );
    }
}
