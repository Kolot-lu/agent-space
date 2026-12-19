//! Wire-format tests: limits.

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

#[test]
fn list_limits_and_resume_agent_now_shapes() {
    let list = ClientMessage::Request {
        id: RequestId(7),
        command: Command::ListLimits,
    };
    assert_wire(
        &list,
        json!({
            "type": "request",
            "id": 7,
            "command": { "type": "list_limits" }
        }),
    );
    let resume = ClientMessage::Request {
        id: RequestId(8),
        command: Command::ResumeAgentNow {
            agent: AgentId::new("a1"),
        },
    };
    assert_wire(
        &resume,
        json!({
            "type": "request",
            "id": 8,
            "command": { "type": "resume_agent_now", "agent": "a1" }
        }),
    );
}

#[test]
fn limit_state_and_limits_output_shapes() {
    let state = sample_limit_state(
        "weekly",
        Some(UnixMillis(1_700_000_000_000)),
        UnixMillis(1_700_000_030_000),
        &["a1"],
    );
    assert_wire(
        &state,
        json!({
            "provider": "claude",
            "provider_name": "Claude",
            "kind": "weekly",
            "resets_at": 1_700_000_000_000_i64,
            "next_check_at": 1_700_000_030_000_i64,
            "agents": ["a1"]
        }),
    );
    let listed = sample_limit_state(
        "unknown",
        None,
        UnixMillis(1_700_000_300_000),
        &["a1", "a2"],
    );
    let msg = ServerMessage::Response {
        id: RequestId(9),
        outcome: Outcome::Success {
            output: CommandOutput::Limits {
                limits: vec![listed],
            },
        },
    };
    assert_wire(
        &msg,
        json!({
            "type": "response",
            "id": 9,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "limits",
                    "limits": [{
                        "provider": "claude",
                        "provider_name": "Claude",
                        "kind": "unknown",
                        "next_check_at": 1_700_000_300_000_i64,
                        "agents": ["a1", "a2"]
                    }]
                }
            }
        }),
    );
}
