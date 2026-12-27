//! Wire-format tests: semantic search and resource auto limits.

#![allow(clippy::unwrap_used)]

use super::helpers::*;
use kas_protocol::*;
use serde_json::json;

fn sample_model() -> SemanticModelInfo {
    SemanticModelInfo {
        name: "EmbeddingGemma 300M".into(),
        download_bytes: 1_256_483_589,
        location: sample_cwd(),
        disk_free_bytes: 9,
    }
}

fn sample_status() -> SemanticSearchStatus {
    SemanticSearchStatus {
        enabled: true,
        embedder: EmbedderState::Downloading {
            done: 10,
            total: Some(20),
        },
        model: sample_model(),
    }
}

#[test]
fn get_semantic_search_and_status_shapes() {
    let request = ClientMessage::Request {
        id: RequestId(8),
        command: Command::GetSemanticSearch,
    };
    assert_wire(
        &request,
        json!({
            "type": "request",
            "id": 8,
            "command": { "type": "get_semantic_search" }
        }),
    );
    let response = ServerMessage::Response {
        id: RequestId(8),
        outcome: Outcome::Success {
            output: CommandOutput::SemanticSearch {
                status: sample_status(),
            },
        },
    };
    assert_wire(
        &response,
        json!({
            "type": "response",
            "id": 8,
            "outcome": {
                "status": "success",
                "output": {
                    "type": "semantic_search",
                    "status": sample_status_json()
                }
            }
        }),
    );
    let event = ServerMessage::Event {
        event: Event::SemanticSearchChanged {
            status: sample_status(),
        },
    };
    assert_wire(
        &event,
        json!({
            "type": "event",
            "event": {
                "type": "semantic_search_changed",
                "status": sample_status_json()
            }
        }),
    );
}

fn sample_status_json() -> serde_json::Value {
    json!({
        "enabled": true,
        "embedder": { "state": "downloading", "done": 10, "total": 20 },
        "model": {
            "name": "EmbeddingGemma 300M",
            "download_bytes": 1_256_483_589,
            "location": sample_cwd(),
            "disk_free_bytes": 9
        }
    })
}

#[test]
fn resource_view_includes_auto_limits() {
    let view = ResourceView {
        facts: HostFacts {
            logical_cpus: 8,
            ram_total_bytes: 16,
            on_battery: None,
            has_battery: true,
            desktop_session: true,
        },
        detected: DeviceProfile::Personal,
        budget: ResourceBudget {
            profile: DeviceProfile::Personal,
            source: ProfileSource::Detected,
            heavy_cap: 1,
            background_threads: 2,
            reserve_cpu_percent: 25,
            reserve_ram_percent: 20,
        },
        limits_mode: LimitsMode::Manual,
        limits: CommandLimits {
            heavy_cap: 3,
            min_ram_available_percent: 15,
            max_cpu_percent: 90,
            act_ram_percent: 95,
            memory_policy: MemoryPolicy::Ask,
        },
        auto_limits: CommandLimits {
            heavy_cap: 1,
            min_ram_available_percent: 20,
            max_cpu_percent: 75,
            act_ram_percent: 92,
            memory_policy: MemoryPolicy::Ask,
        },
        background: BackgroundGate::Run { threads: 2 },
        fast_indexing: true,
        light_lane: None,
        index_pace: IndexPace::Fast,
    };
    let value = serde_json::to_value(&view).unwrap();
    assert_eq!(value["auto_limits"]["heavy_cap"], 1);
    assert_eq!(value["limits"]["heavy_cap"], 3);
    let back: ResourceView = serde_json::from_value(value).unwrap();
    assert_eq!(back, view);
}
