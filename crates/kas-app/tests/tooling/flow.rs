//! Agent changeset apply, undo and role classification for MCP servers.

use super::support::{
    add_github, agent_author, fixture, name, owner, plain, role, stdio_input, tooling_events,
};
use kas_app::ports::ToolingRepo;
use kas_domain::{ChangeKind, EnvBinding, EnvValue, ItemStatus, RoleFilter};

#[tokio::test]
async fn agent_add_stays_pending_remove_undo_and_stale_roles() {
    let fx = fixture().await;
    add_github(&fx).await;
    let pending = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "add".into(),
            vec![ChangeKind::AddMcpServer {
                input: stdio_input("playwright", Vec::new()),
            }],
        )
        .await
        .expect("propose");
    assert!(matches!(pending.items()[0].status(), ItemStatus::Pending));
    assert_eq!(
        fx.tooling
            .list_servers(owner(), fx.project)
            .await
            .expect("list")
            .len(),
        1
    );
    let removed = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "remove".into(),
            vec![ChangeKind::RemoveMcpServer {
                name: name("github"),
            }],
        )
        .await
        .expect("remove");
    assert!(matches!(removed.items()[0].status(), ItemStatus::Applied));
    fx.changesets
        .undo(fx.project, removed.id(), None)
        .await
        .expect("undo");
    assert_eq!(
        fx.tooling
            .list_servers(owner(), fx.project)
            .await
            .expect("list")
            .iter()
            .filter(|item| item.name.as_str() == "github")
            .count(),
        1
    );
    let narrow = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "narrow".into(),
            vec![ChangeKind::SetMcpServerRoles {
                name: name("github"),
                from: RoleFilter::All,
                roles: RoleFilter::Roles(vec![role("ui")]),
            }],
        )
        .await
        .expect("narrow");
    assert!(matches!(narrow.items()[0].status(), ItemStatus::Applied));
    let wide = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "wide".into(),
            vec![ChangeKind::SetMcpServerRoles {
                name: name("github"),
                from: RoleFilter::All,
                roles: RoleFilter::All,
            }],
        )
        .await
        .expect("wide");
    assert!(matches!(wide.items()[0].status(), ItemStatus::Pending));
    fx.tooling
        .set_server_roles(
            owner(),
            fx.project,
            &name("github"),
            &RoleFilter::Roles(vec![role("ui")]),
            RoleFilter::All,
        )
        .await
        .expect("user widen");
    let stale = fx
        .changesets
        .approve(fx.project, wide.id(), None)
        .await
        .expect("approve");
    assert!(matches!(
        stale.items()[0].status(),
        ItemStatus::Failed { .. }
    ));
}

#[tokio::test]
async fn user_mutations_publish_tooling_changed() {
    let fx = fixture().await;
    let before = tooling_events(&fx);
    add_github(&fx).await;
    fx.tooling
        .update_server(
            owner(),
            fx.project,
            stdio_input("github", vec![plain("DEBUG", "0")]),
        )
        .await
        .expect("update");
    fx.tooling
        .set_server_enabled(owner(), fx.project, &name("github"), false)
        .await
        .expect("disable");
    fx.tooling
        .remove_server(owner(), fx.project, &name("github"))
        .await
        .expect("remove");
    assert_eq!(tooling_events(&fx), before + 4);
}

#[tokio::test]
async fn agent_add_with_secret_id_stays_pending() {
    let fx = fixture().await;
    fx.tooling
        .add_from_json(
            owner(),
            fx.project,
            &format!(
                r#"{{"mcpServers":{{"github":{{"command":"npx","env":{{"TOKEN":"{}"}}}}}}}}"#,
                super::support::LEAK
            ),
        )
        .await
        .expect("seed");
    let stored = fx.repo.list_servers(fx.project).await.expect("stored");
    let github = stored
        .iter()
        .find(|item| item.name().as_str() == "github")
        .expect("github");
    let id = match github.transport() {
        kas_domain::McpTransport::Stdio { env, .. } => {
            env.iter().find_map(|item| match item.value() {
                EnvValue::Secret { id } => Some(*id),
                EnvValue::Plain { .. } => None,
            })
        }
        kas_domain::McpTransport::Http { .. } => None,
    }
    .expect("id");
    let pending = fx
        .changesets
        .propose(
            fx.project,
            agent_author(&fx),
            "add".into(),
            vec![ChangeKind::AddMcpServer {
                input: stdio_input(
                    "playwright",
                    vec![EnvBinding::env("TOKEN", EnvValue::Secret { id }).expect("env")],
                ),
            }],
        )
        .await
        .expect("propose");
    assert!(matches!(pending.items()[0].status(), ItemStatus::Pending));
}
