//! ACP error message formatting for limit classification.

/// Combines JSON-RPC message and optional data text for limit classification.
pub(crate) fn acp_error_message(err: &agent_client_protocol::Error) -> String {
    match &err.data {
        Some(serde_json::Value::String(data)) if !data.is_empty() => {
            format!("{} {data}", err.message)
        }
        Some(data) => format!("{} {data}", err.message),
        None => err.message.clone(),
    }
}
