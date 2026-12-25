//! Wire types of the ACP steering extension (`_session/steering`).
//!
//! An agent advertises it in `InitializeResponse._meta.steering.supported`. The request injects
//! a follow-up into the turn that is running; with `idleBehavior: "promptRequired"` an idle
//! session answers `promptRequired` and starts nothing, so the client keeps the content.

use agent_client_protocol::v1::schema::{ContentBlock, Meta, SessionId};
use agent_client_protocol::{JsonRpcRequest, JsonRpcResponse};
use serde::{Deserialize, Serialize};
use serde_json::json;

/// `_session/steering` params.
#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcRequest)]
#[request(method = "_session/steering", response = SteeringResponse)]
#[serde(rename_all = "camelCase")]
pub struct SteeringRequest {
    /// Session whose running turn receives the input.
    pub session_id: SessionId,
    /// Content to inject.
    pub prompt: Vec<ContentBlock>,
    /// Extension metadata (`steering.idleBehavior`).
    #[serde(rename = "_meta", default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<Meta>,
}

impl SteeringRequest {
    /// Request that never starts a turn: an idle session answers `promptRequired`.
    #[must_use]
    pub fn prompt_required(session_id: SessionId, prompt: Vec<ContentBlock>) -> Self {
        let mut meta = Meta::new();
        meta.insert(
            "steering".to_owned(),
            json!({ "idleBehavior": "promptRequired" }),
        );
        Self {
            session_id,
            prompt,
            meta: Some(meta),
        }
    }
}

/// `_session/steering` result.
#[derive(Debug, Clone, Serialize, Deserialize, JsonRpcResponse)]
pub struct SteeringResponse {
    /// `injected`, `promptRequired` or `startedNewTurn`.
    pub outcome: String,
    /// Why the input was not injected, when it was not.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// Outcome string for input the running turn received.
pub const STEERING_INJECTED: &str = "injected";
/// Outcome string for an idle session that left the input to the client.
pub const STEERING_PROMPT_REQUIRED: &str = "promptRequired";

/// Whether `initialize` metadata advertises `_session/steering`.
#[must_use]
pub fn steering_advertised(meta: Option<&Meta>) -> bool {
    meta.and_then(|meta| meta.get("steering"))
        .and_then(|steering| steering.get("supported"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_wire_shape_matches_the_extension() {
        let request = SteeringRequest::prompt_required(
            SessionId::new("s1"),
            vec![ContentBlock::from("hi".to_owned())],
        );
        let value = serde_json::to_value(&request).expect("serialize");
        assert_eq!(value["sessionId"], "s1");
        assert_eq!(value["prompt"][0]["text"], "hi");
        assert_eq!(value["_meta"]["steering"]["idleBehavior"], "promptRequired");
    }

    #[test]
    fn advertised_only_when_supported_is_true() {
        let meta = |supported: bool| {
            let mut meta = Meta::new();
            meta.insert("steering".to_owned(), json!({ "supported": supported }));
            meta
        };
        assert!(steering_advertised(Some(&meta(true))));
        assert!(!steering_advertised(Some(&meta(false))));
        assert!(!steering_advertised(None));
    }
}
