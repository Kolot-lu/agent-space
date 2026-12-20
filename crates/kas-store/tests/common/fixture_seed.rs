//! Representative row seeding for schema fixture generation and migrate checks.

#![allow(dead_code)]
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::too_many_lines)]

use kas_domain::test_support::abs_path;
use kas_domain::{
    Agent, AgentCommand, AgentId, AgentKind, AgentName, Message, MessageId, MessageKind,
    ModelChoice, ModelId, PermissionMode, PermissionOption, PermissionOptionKind,
    PermissionRequest, PermissionRequestId, ProjectId, ProviderId, Recipient, Repo, RepoId,
    RepoName, RoleName, Sender, TaskCommand,
};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

/// Project/repo root used when seeding; checked-in fixtures store it as a token.
pub(crate) fn fixture_root() -> PathBuf {
    abs_path("fixture-project")
}

/// Inserts a fixed set of domain rows appropriate for schema `version`.
pub(crate) fn seed_representative_rows(path: &Path, version: u32) {
    let conn = Connection::open(path).expect("open");
    let project = ProjectId::from_uuid(Uuid::from_u128(0x1111_1111_1111_4111_8111_1111_1111_1111));
    let agent_idle = AgentId::from_uuid(Uuid::from_u128(0x2222_2222_2222_4222_8222_2222_2222_2222));
    let agent_run = AgentId::from_uuid(Uuid::from_u128(0x3333_3333_3333_4333_8333_3333_3333_3333));
    let root = fixture_root();
    let repo = Repo::new(
        RepoId::from_uuid(Uuid::from_u128(0x4444_4444_4444_4444_8444_4444_4444_4444)),
        project,
        RepoName::new("main").expect("repo"),
        root.clone(),
        "main".into(),
        None,
        vec![],
    )
    .expect("repo");
    let repos_json = serde_json::to_string(&vec![&repo]).expect("repos");

    if version >= 6 {
        conn.execute(
            "INSERT INTO projects (id, name, created_at_nanos, repos_json, root, isolation)
             VALUES (?1, 'Fixture', 0, ?2, ?3, 'worktrees')",
            rusqlite::params![project.to_string(), repos_json, root.to_string_lossy()],
        )
        .expect("project v6+");
    } else if version >= 2 {
        conn.execute(
            "INSERT INTO projects (id, name, created_at_nanos, repos_json)
             VALUES (?1, 'Fixture', 0, ?2)",
            rusqlite::params![project.to_string(), repos_json],
        )
        .expect("project v2+");
    } else {
        conn.execute(
            "INSERT INTO projects (id, name, created_at_nanos) VALUES (?1, 'Fixture', 0)",
            [project.to_string()],
        )
        .expect("project v1");
    }

    let model = ModelChoice {
        provider: ProviderId::new("claude").expect("provider"),
        model: ModelId::new("opus").expect("model"),
        reasoning_effort: None,
    };
    let idle = Agent::new(
        agent_idle,
        project,
        AgentName::new("idle-agent").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        model.clone(),
        PermissionMode::Manual,
    );
    let mut running = Agent::new(
        agent_run,
        project,
        AgentName::new("run-agent").expect("name"),
        RoleName::new("core").expect("role"),
        AgentKind::Worker,
        model,
        PermissionMode::Manual,
    );
    running.apply(AgentCommand::Start).expect("start");
    running.apply(AgentCommand::SessionReady).expect("ready");
    running.apply(AgentCommand::TurnStarted).expect("turn");

    for agent in [&idle, &running] {
        let payload = serde_json::to_string(agent).expect("agent json");
        let sql = if version >= 6 {
            "INSERT INTO agents (id, project_id, name, payload, workspace_kind)
             VALUES (?1, ?2, ?3, ?4, 'worktree')"
        } else {
            "INSERT INTO agents (id, project_id, name, payload) VALUES (?1, ?2, ?3, ?4)"
        };
        conn.execute(
            sql,
            rusqlite::params![
                agent.id().to_string(),
                project.to_string(),
                agent.name().as_str(),
                payload
            ],
        )
        .expect("agent");
    }

    seed_tasks(&conn, project);
    seed_message(&conn, project, agent_idle);
    seed_permission(&conn, agent_run);
    conn.execute(
        "INSERT INTO agent_events (agent_id, seq, at_nanos, kind_json)
         VALUES (?1, 1, 0, '{\"type\":\"status_changed\",\"status\":{\"type\":\"created\"}}')",
        [agent_idle.to_string()],
    )
    .expect("event");
    seed_settings(&conn, version);
    if version >= 13 {
        seed_memory(&conn, project);
    }
    if version >= 18 {
        seed_context_snapshot(&conn);
    }
}

fn seed_context_snapshot(conn: &Connection) {
    conn.execute(
        "INSERT INTO context_snapshots (task_id, agent_id, pack, delivered_at)
         VALUES (?1, ?2, ?3, 0)",
        rusqlite::params![
            "55555555-5555-4555-8555-555555555501",
            "22222222-2222-4222-8222-222222222222",
            r#"{"task":"55555555-5555-4555-8555-555555555501","budget":4000,"tokens":0,"sections":[],"notes":[],"built_at":[1970,1,0,0,0,0,0,0,0]}"#,
        ],
    )
    .expect("context snapshot");
}

fn seed_tasks(conn: &Connection, project: ProjectId) {
    let task_specs: &[(u128, &str, &[TaskCommand])] = &[
        (0x5555_5555_5555_4555_8555_5555_5555_5501, "Todo", &[]),
        (
            0x5555_5555_5555_4555_8555_5555_5555_5502,
            "In progress",
            &[TaskCommand::Start],
        ),
        (
            0x5555_5555_5555_4555_8555_5555_5555_5503,
            "Review",
            &[TaskCommand::Start, TaskCommand::SubmitForReview],
        ),
        (
            0x5555_5555_5555_4555_8555_5555_5555_5504,
            "Done",
            &[
                TaskCommand::Start,
                TaskCommand::SubmitForReview,
                TaskCommand::Approve,
            ],
        ),
        (
            0x5555_5555_5555_4555_8555_5555_5555_5505,
            "Blocked",
            &[TaskCommand::Block],
        ),
    ];
    for &(n, title, commands) in task_specs {
        let mut task = super::sample_task(n, project, title);
        for command in commands {
            task.apply(*command).expect("apply");
        }
        let payload = serde_json::to_string(&task).expect("task json");
        conn.execute(
            "INSERT INTO tasks (id, project_id, payload) VALUES (?1, ?2, ?3)",
            rusqlite::params![task.id().to_string(), project.to_string(), payload],
        )
        .expect("task");
    }
}

fn seed_message(conn: &Connection, project: ProjectId, agent_idle: AgentId) {
    let message = Message::new(
        MessageId::from_uuid(Uuid::from_u128(0x6666_6666_6666_4666_8666_6666_6666_6666)),
        project,
        Sender::User,
        Recipient::Agent { id: agent_idle },
        MessageKind::Note,
        "subject".into(),
        "hello".into(),
        None,
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("message");
    let msg_payload = serde_json::to_string(&message).expect("msg json");
    conn.execute(
        "INSERT INTO messages (id, project_id, recipient_agent_id, created_at_nanos, read_at_nanos, payload)
         VALUES (?1, ?2, ?3, 0, NULL, ?4)",
        rusqlite::params![
            message.id().to_string(),
            project.to_string(),
            agent_idle.to_string(),
            msg_payload
        ],
    )
    .expect("message");
}

fn seed_permission(conn: &Connection, agent_run: AgentId) {
    let permission = PermissionRequest::new(
        PermissionRequestId::from_uuid(Uuid::from_u128(0x7777_7777_7777_4777_8777_7777_7777_7777)),
        agent_run,
        "Edit".into(),
        "write".into(),
        seed_permission_options(),
        OffsetDateTime::UNIX_EPOCH,
    )
    .expect("permission");
    let perm_payload = serde_json::to_string(&permission).expect("perm json");
    conn.execute(
        "INSERT INTO permission_requests (id, agent_id, created_at_nanos, is_pending, payload)
         VALUES (?1, ?2, 0, 1, ?3)",
        rusqlite::params![
            permission.id().to_string(),
            agent_run.to_string(),
            perm_payload
        ],
    )
    .expect("permission row");
}

fn seed_permission_options() -> Vec<PermissionOption> {
    [
        ("allow-once", "Allow once", PermissionOptionKind::AllowOnce),
        ("reject", "Reject", PermissionOptionKind::RejectOnce),
    ]
    .into_iter()
    .map(|(id, label, kind)| PermissionOption {
        id: id.to_owned(),
        label: label.to_owned(),
        kind,
    })
    .collect()
}

fn seed_settings(conn: &Connection, version: u32) {
    if version >= 3 {
        conn.execute(
            "INSERT INTO settings_global (
                id, coordinator_provider, coordinator_model, coordinator_reasoning_effort,
                worker_provider, worker_model, worker_reasoning_effort
             ) VALUES (1, 'claude', 'opus', NULL, 'claude', 'sonnet', NULL)",
            [],
        )
        .expect("settings_global");
    }
    if version >= 8 {
        conn.execute(
            "INSERT INTO settings_command_limits (
                id, heavy_cap, min_ram_available_percent, max_cpu_percent,
                act_ram_percent, memory_policy
             ) VALUES (1, 2, 15, 90, 95, 'ask')",
            [],
        )
        .expect("command_limits");
    }
    if version >= 9 {
        conn.execute(
            "INSERT INTO settings_backup_keep_daily (id, keep_daily) VALUES (1, 7)",
            [],
        )
        .expect("keep_daily");
    }
    if version >= 12 {
        conn.execute(
            "INSERT INTO account_usage (provider, observed_at, snapshot)
             VALUES ('claude', '0', '{\"provider\":\"claude\",\"source\":\"acp_quota\",\"observed_at\":[1970,1,0,0,0,0,0,0,0],\"pools\":[{\"id\":\"plan\",\"label\":\"Plan usage\",\"state\":\"available\",\"description\":null,\"scope\":null,\"meters\":[{\"id\":\"five_hour\",\"label\":\"5-hour limit\",\"kind\":\"window_5h\",\"window\":\"PT5H\",\"used_percent\":62.0,\"resets_at\":null,\"status\":\"ok\"}]}]}')",
            [],
        )
        .expect("account_usage");
    }
}

fn seed_memory(conn: &Connection, project: ProjectId) {
    let record = "88888888-8888-4888-8888-888888888888";
    conn.execute(
        "INSERT INTO memory_records
            (id, project_id, kind, status, title, body, tags, links, author, created_at,
             supersedes, superseded_by)
         VALUES (?1, ?2, 'fact', 'active', 'Fixture fact', 'Stored fixture body',
                 '[\"core\"]', '[{\"type\":\"path\",\"path\":\"crates/kas-store\"}]',
                 '{\"type\":\"user\"}', 0, NULL, NULL)",
        rusqlite::params![record, project.to_string()],
    )
    .expect("memory record");
    conn.execute(
        "INSERT INTO module_summaries (project_id, path, text, source_hash, generated_at)
         VALUES (?1, '', 'Fixture overview', 'tree', 0)",
        [project.to_string()],
    )
    .expect("summary");
    conn.execute(
        "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text)
         VALUES (?1, ?2, 'fact', ?3, NULL, 'Fixture fact', 'Stored fixture body')",
        rusqlite::params![
            project.to_string(),
            format!("rec:{record}"),
            format!("{{\"type\":\"record\",\"id\":\"{record}\"}}")
        ],
    )
    .expect("chunk");
}
