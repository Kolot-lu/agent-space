//! Shared wire-format assertions and sample builders.

#![allow(clippy::unwrap_used)]

use kas_protocol::*;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;

pub(crate) fn assert_wire<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(
    value: &T,
    expected: serde_json::Value,
) {
    assert_eq!(serde_json::to_value(value).unwrap(), expected);
    let back: T = serde_json::from_value(expected).unwrap();
    assert_eq!(&back, value);
}

pub(crate) fn sample_limit_state(
    kind: &str,
    resets_at: Option<UnixMillis>,
    next_check_at: UnixMillis,
    agents: &[&str],
) -> LimitState {
    LimitState {
        provider: "claude".into(),
        provider_name: "Claude".into(),
        kind: kind.into(),
        resets_at,
        next_check_at,
        agents: agents.iter().map(|id| AgentId::new(*id)).collect(),
    }
}

pub(crate) fn sample_cwd() -> String {
    std::env::temp_dir()
        .join("kas-wire-demo")
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn sample_command_run() -> CommandRun {
    CommandRun {
        id: CommandId::new("c1"),
        project: ProjectId::new("p1"),
        agent: Some(AgentId::new("a1")),
        origin: CommandOrigin::RunCommand,
        argv: vec!["cargo".into(), "test".into()],
        cwd: sample_cwd(),
        class: CommandClass::Test,
        wait: WaitMode::Notify,
        status: CommandStatus::Queued {
            position: 1,
            reason: QueueReason::HeavyCap { running: 2, cap: 2 },
        },
        progress: None,
        queued_at: UnixMillis(1_700_000_000_000),
        started_at: None,
        finished_at: None,
        peak_rss_bytes: None,
        light_lane: None,
        task: None,
        agent_name: None,
        description: None,
    }
}

pub(crate) fn sample_command_run_json() -> serde_json::Value {
    json!({
        "id": "c1",
        "project": "p1",
        "agent": "a1",
        "origin": "run_command",
        "argv": ["cargo", "test"],
        "cwd": sample_cwd(),
        "class": "test",
        "wait": "notify",
        "status": {
            "type": "queued",
            "position": 1,
            "reason": { "type": "heavy_cap", "running": 2, "cap": 2 }
        },
        "queued_at": 1_700_000_000_000_i64
    })
}
