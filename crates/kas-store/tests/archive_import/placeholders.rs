//! `{"$secret": NAME}` placeholders map to the target project's secrets by name.

use crate::harness::*;
use crate::support::{PROJECT, seed};
use kas_app::ArchiveOptions;
use kas_app::ports::WriteMode;
use kas_app::ports::{SecretStore, ToolingRepo};
use kas_domain::{
    EnvBinding, EnvValue, McpServerConfig, McpServerId, McpServerInput, McpServerName,
    McpTransport, RoleFilter, ToolSource,
};
use time::OffsetDateTime;
use uuid::Uuid;

const PLAIN_SECRET: &str = "plain-secret-value-1234";

async fn seed_plain_token_server(seeded: &crate::support::Seeded) {
    let env = vec![
        EnvBinding::env(
            "SERVICE_TOKEN",
            EnvValue::Plain {
                value: PLAIN_SECRET.into(),
            },
        )
        .expect("env"),
    ];
    let transport = McpTransport::Stdio {
        command: "npx".into(),
        args: vec![],
        env,
    };
    let input = McpServerInput::new(
        McpServerName::new("extra").expect("name"),
        transport,
        RoleFilter::All,
    )
    .expect("input");
    let server = McpServerConfig::new(
        McpServerId::from_uuid(Uuid::from_u128(751)),
        project(),
        input,
        true,
        ToolSource::User,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("server");
    seeded
        .store
        .tooling()
        .save_server(&server)
        .await
        .expect("save");
}

fn binding(payload: &str, name: &str) -> serde_json::Value {
    let value: serde_json::Value = serde_json::from_str(payload).expect("json");
    value["transport"]["env"]
        .as_array()
        .and_then(|list| list.iter().find(|b| b["name"] == name))
        .map(|b| b["value"].clone())
        .expect("binding")
}

#[tokio::test(flavor = "multi_thread")]
async fn placeholders_resolve_by_name_and_missing_ones_are_reported() {
    let seeded = seed().await;
    seed_plain_token_server(&seeded).await;
    let (manifest, out) = export_unpacked(&seeded, None, ArchiveOptions::default()).await;
    let bytes = std::fs::read(seeded.dir.path().join("out.agentspace")).expect("archive");
    assert!(
        !bytes
            .windows(PLAIN_SECRET.len())
            .any(|w| w == PLAIN_SECRET.as_bytes())
    );
    wipe(&seeded).await;
    let done = import(&seeded, out.path(), &manifest, WriteMode::Replace).await;
    let github = scalar(
        &seeded,
        "SELECT payload FROM mcp_servers WHERE name = 'github'",
        &[],
    );
    assert_eq!(
        binding(&github, "API_TOKEN"),
        serde_json::json!({ "type": "secret", "id": uid(730) })
    );
    let extra = scalar(
        &seeded,
        "SELECT payload FROM mcp_servers WHERE name = 'extra'",
        &[],
    );
    assert_eq!(
        binding(&extra, "SERVICE_TOKEN"),
        serde_json::json!({ "type": "plain", "value": "" }),
        "an unresolved placeholder is never given an invented value"
    );
    assert!(
        done.secrets_missing.contains("SERVICE_TOKEN"),
        "{:?}",
        done.secrets_missing
    );
    assert!(
        done.secrets_missing.contains("API_TOKEN"),
        "the imported secret has no value on this device yet"
    );
    assert_eq!(
        scalar(
            &seeded,
            "SELECT COUNT(*) FROM secrets WHERE project_id = ?1",
            &[&uid(PROJECT)]
        ),
        "1"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_copy_binds_to_its_own_secret() {
    let seeded = seed().await;
    let (manifest, out) = export_unpacked(&seeded, None, ArchiveOptions::default()).await;
    let done = import(&seeded, out.path(), &manifest, WriteMode::Copy).await;
    let project = done.project.to_string();
    let secret = scalar(
        &seeded,
        "SELECT id FROM secrets WHERE project_id = ?1",
        &[&project],
    );
    let github = scalar(
        &seeded,
        "SELECT payload FROM mcp_servers WHERE project_id = ?1 AND name = 'github'",
        &[&project],
    );
    assert_eq!(
        binding(&github, "API_TOKEN"),
        serde_json::json!({ "type": "secret", "id": secret })
    );
    assert_ne!(secret, uid(730));
    let _ = std::marker::PhantomData::<dyn SecretStore>;
}
