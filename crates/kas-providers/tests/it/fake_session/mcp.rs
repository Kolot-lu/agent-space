use super::*;
use kas_app::{LaunchMcpServer, LaunchTransport, McpEndpoint};
use kas_domain::McpServerName;
use std::collections::BTreeMap;

#[tokio::test]
async fn session_new_lists_kas_then_extra_stdio_and_http() {
    let log = tempfile::NamedTempFile::new().expect("mcp log");
    let connector = AcpConnector::fake(fake_bin())
        .expect("fake connector")
        .with_fake_script(script_path("basic.json"))
        .expect("script");
    let sink = RecordingSink::new();
    let mut spec = launch_spec();
    spec.mcp = Some(McpEndpoint {
        url: "http://127.0.0.1:9/mcp".into(),
        bearer_token: "session-bearer".into(),
    });
    spec.extra_mcp = vec![stdio_extra(), http_extra(), kas_named()];
    spec.extra_env
        .insert("FAKE_ACP_MCP_LOG", log.path().display().to_string());
    let session = connector
        .start(spec, Arc::clone(&sink) as Arc<dyn EventSink>)
        .await
        .expect("start");
    tokio::time::sleep(Duration::from_millis(200)).await;
    let recorded = std::fs::read_to_string(log.path()).expect("read mcp log");
    assert!(recorded.contains("\"name\":\"kas\""), "{recorded}");
    let kas_at = recorded.find("\"name\":\"kas\"").expect("kas");
    let gh_at = recorded.find("\"name\":\"github\"").expect("github");
    let fig_at = recorded.find("\"name\":\"figma\"").expect("figma");
    assert!(kas_at < gh_at && gh_at < fig_at, "{recorded}");
    assert!(
        recorded.contains("GITHUB_PERSONAL_ACCESS_TOKEN"),
        "{recorded}"
    );
    assert!(recorded.contains("gh-launch-token"), "{recorded}");
    assert!(recorded.contains("Authorization"), "{recorded}");
    assert!(recorded.contains("figma-launch-key"), "{recorded}");
    assert_eq!(
        recorded.matches("\"name\":\"kas\"").count(),
        1,
        "{recorded}"
    );
    session.close().await.expect("close");
}

fn stdio_extra() -> LaunchMcpServer {
    let mut env = BTreeMap::new();
    env.insert(
        "GITHUB_PERSONAL_ACCESS_TOKEN".into(),
        "gh-launch-token".into(),
    );
    LaunchMcpServer {
        name: McpServerName::new("github").expect("name"),
        transport: LaunchTransport::Stdio {
            command: "npx".into(),
            args: vec!["-y".into(), "@modelcontextprotocol/server-github".into()],
            env,
        },
    }
}

fn http_extra() -> LaunchMcpServer {
    let mut headers = BTreeMap::new();
    headers.insert("Authorization".into(), "figma-launch-key".into());
    LaunchMcpServer {
        name: McpServerName::new("figma").expect("name"),
        transport: LaunchTransport::Http {
            url: "https://mcp.figma.com/mcp".into(),
            headers,
        },
    }
}

fn kas_named() -> LaunchMcpServer {
    LaunchMcpServer {
        name: McpServerName::new("kas").expect("name"),
        transport: LaunchTransport::Stdio {
            command: "true".into(),
            args: Vec::new(),
            env: BTreeMap::new(),
        },
    }
}
