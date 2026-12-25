use super::*;
use agent_client_protocol::v1::schema::{
    PermissionOption, ToolCallLocation, ToolCallUpdate, ToolCallUpdateFields,
};
use kas_domain::{AgentId, ModelChoice, ModelId, PermissionMode, ProviderId};

fn spec(cwd: &str, user_roots: &[&str]) -> LaunchSpec {
    let model = ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("sample-model").expect("model"),
        reasoning_effort: None,
    };
    let mut spec = LaunchSpec::new(
        AgentId::from_uuid(uuid::Uuid::from_u128(1)),
        model,
        PermissionMode::Manual,
        PathBuf::from(cwd),
    );
    spec.protected_env_roots = user_roots.iter().map(PathBuf::from).collect();
    spec
}

fn permission(fields: ToolCallUpdateFields) -> RequestPermissionRequest {
    RequestPermissionRequest::new(
        "s1",
        ToolCallUpdate::new("t1", fields),
        vec![
            PermissionOption::new("allow", "Allow", PermissionOptionKind::AllowOnce),
            PermissionOption::new("no", "Reject", PermissionOptionKind::RejectOnce),
        ],
    )
}

#[test]
fn claude_rules_use_double_slash_and_windows_drive_form() {
    let rules = claude_rules(&[
        PathBuf::from("/home/dev/shop/"),
        PathBuf::from(r"C:\Users\dev\shop"),
    ]);
    assert_eq!(
        rules,
        vec![
            "Read(//home/dev/shop/**/.env)",
            "Read(//home/dev/shop/**/.env.*)",
            "Read(//c/Users/dev/shop/**/.env)",
            "Read(//c/Users/dev/shop/**/.env.*)",
        ]
    );
    assert_eq!(claude_rules(&[PathBuf::from("relative/dir")]).len(), 0);
}

#[test]
fn session_meta_only_for_claude_style_with_roots() {
    let in_place = spec("/home/dev/shop", &["/home/dev/shop"]);
    let meta = session_meta(Some(EnvDenyStyle::ClaudeSessionSettings), &in_place).expect("meta");
    let deny = &meta["claudeCode"]["options"]["settings"]["permissions"]["deny"];
    assert_eq!(deny[0], "Read(//home/dev/shop/**/.env)");
    assert!(session_meta(Some(EnvDenyStyle::CursorCliConfig), &in_place).is_none());
    assert!(session_meta(None, &in_place).is_none());
    let no_roots = spec("/data/worktrees/a1", &[]);
    assert!(session_meta(Some(EnvDenyStyle::ClaudeSessionSettings), &no_roots).is_none());
}

#[test]
fn permission_touching_user_env_is_refused_but_worktree_env_is_not() {
    let policy = read_policy(&spec("/data/worktrees/a1", &["/home/dev/shop"]));
    let by_location = permission(
        ToolCallUpdateFields::new()
            .locations(vec![ToolCallLocation::new("/home/dev/shop/api/.env.local")]),
    );
    assert!(touches_protected(&by_location, &policy));
    let by_input = permission(
        ToolCallUpdateFields::new().raw_input(json!({ "file_path": "/HOME/dev/shop/.ENV" })),
    );
    assert!(touches_protected(&by_input, &policy));
    let own = permission(
        ToolCallUpdateFields::new().raw_input(json!({ "file_path": "/data/worktrees/a1/.env" })),
    );
    assert!(!touches_protected(&own, &policy));
    let example = permission(
        ToolCallUpdateFields::new()
            .locations(vec![ToolCallLocation::new("/home/dev/shop/.env.example")]),
    );
    assert!(!touches_protected(&example, &policy));
    assert_eq!(reject_option(&by_location).as_deref(), Some("no"));
}

#[test]
fn in_place_agent_cannot_read_root_env() {
    let policy = read_policy(&spec("/home/dev/shop", &["/home/dev/shop"]));
    let request = ReadTextFileRequest::new("s1", "/home/dev/shop/.env");
    let err = refuse_read(&request, &policy).expect_err("blocked");
    assert!(err.to_string().contains("blocked"), "{err}");
    let other = ReadTextFileRequest::new("s1", "/home/dev/shop/README.md");
    let err = refuse_read(&other, &policy).expect_err("unsupported");
    assert!(!err.to_string().contains("blocked"), "{err}");
}
