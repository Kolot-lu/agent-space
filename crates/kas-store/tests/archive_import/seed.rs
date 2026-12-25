//! Rows written with plain SQL for the entities that need no domain builder.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use crate::harness::uid;
use crate::support::PROJECT;
use rusqlite::Connection;
use std::path::{Path, PathBuf};

/// Rows written with plain SQL: the entities that need no domain builder here.
#[allow(clippy::too_many_lines)]
pub(crate) fn seed_raw(db: &Path, data_dir: &Path) -> PathBuf {
    let conn = Connection::open(db).expect("db");
    let (p, task, repo) = (uid(PROJECT), uid(710), uid(701));
    let run = |sql: &str, params: &[&dyn rusqlite::ToSql]| {
        conn.execute(sql, params).expect(sql);
    };
    run(
        "INSERT INTO plan_nodes (id, project_id, parent_id, ord, kind, payload, created_at, updated_at)
         VALUES (?1, ?2, NULL, 0, 'goal', ?3, 1, 2)",
        &[&uid(800), &p, &format!(r#"{{"title":"Root","task":"{task}"}}"#)],
    );
    run(
        "INSERT INTO plan_nodes (id, project_id, parent_id, ord, kind, payload, created_at, updated_at)
         VALUES (?1, ?2, ?3, 1, 'step', '{\"title\":\"Child\"}', 1, 2)",
        &[&uid(801), &p, &uid(800)],
    );
    run(
        "INSERT INTO plan_edges (project_id, from_id, to_id, kind) VALUES (?1, ?2, ?3, 'blocks')",
        &[&p, &uid(800), &uid(801)],
    );
    run(
        "INSERT INTO plan_phases (id, project_id, number, payload) VALUES (?1, ?2, 1, '{\"name\":\"One\"}')",
        &[&uid(810), &p],
    );
    run(
        "INSERT INTO memory_records (id, project_id, kind, status, title, body, tags, links, author,
                                     created_at, supersedes, superseded_by)
         VALUES (?1, ?2, 'note', 'active', 'Note', 'body', '[\"a\"]', ?3, 'user', 5, NULL, NULL)",
        &[&uid(820), &p, &format!(r#"[{{"kind":"task","id":"{task}"}}]"#)],
    );
    run(
        "INSERT INTO memory_records (id, project_id, kind, status, title, body, tags, links, author,
                                     created_at, supersedes, superseded_by)
         VALUES (?1, ?2, 'rule', 'active', 'Rule', 'be kind', '[]', '[]', 'user', 6, NULL, NULL)",
        &[&uid(821), &p],
    );
    run(
        "INSERT INTO rule_meta (record_id, scope, source, reason, proposed_by, enforced_by,
                                last_confirmed_at, last_matched_at)
         VALUES (?1, 'project', 'user', NULL, 'user', 'none', NULL, 7)",
        &[&uid(821)],
    );
    run(
        "INSERT INTO changesets (id, project_id, created_at, open, payload) VALUES (?1, ?2, 3, 0, '{\"k\":1}')",
        &[&uid(830), &p],
    );
    run(
        "INSERT INTO usage_entries (at, project_id, agent_id, task_id, role, provider, model, input,
                                    output, cache_read, cache_write)
         VALUES (9, ?1, ?2, ?3, 'core', 'claude', 'opus', 1, 2, 3, 4)",
        &[&p, &uid(720), &task],
    );
    run(
        "INSERT INTO code_files (project_id, repo_id, path, blob, language, refs_json)
         VALUES (?1, ?2, 'src/lib.rs', 'abc', 'rust', '[]')",
        &[&p, &repo],
    );
    run(
        "INSERT INTO code_symbols (project_id, repo_id, path, qualified, name, kind, line_start,
                                   line_end, signature, doc, body, rank)
         VALUES (?1, ?2, 'src/lib.rs', 'run', 'run', 'fn', 1, 3, 'fn run()', NULL, 'fn run() {}', 0.5)",
        &[&p, &repo],
    );
    run(
        "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text, repo_id)
         VALUES (?1, 'sym:one', 'symbol', 'code', 'src/lib.rs', 'run',
                 'fn run() {' || char(10) || '    start();' || char(10) || '}', ?2)",
        &[&p, &repo],
    );
    run(
        "INSERT INTO settings_project (project_id, coordinator_provider, coordinator_model,
                                       coordinator_reasoning_effort, worker_provider, worker_model,
                                       worker_reasoning_effort)
         VALUES (?1, 'claude', 'opus', NULL, 'claude', 'sonnet', 'low')",
        &[&p],
    );
    run(
        "INSERT INTO settings_role (project_id, role, provider, model, reasoning_effort)
         VALUES (?1, 'core', 'claude', 'opus', NULL)",
        &[&p],
    );
    run(
        "INSERT INTO project_autonomy (project_id, payload) VALUES (?1, '{\"level\":\"low\"}')",
        &[&p],
    );
    let forge = serde_json::json!({
        "connection": {
            "kind": "github",
            "api_base": "https://api.example.com/",
            "token": uid(730),
            "account": "demo",
        },
        "repos": [{"repo": repo, "slug": "demo/core"}],
        "import_label": "kas",
        "options": kas_domain::ForgeOptions::default(),
    })
    .to_string();
    run(
        "UPDATE projects SET forge_json = ?2 WHERE id = ?1",
        &[&p, &forge],
    );
    let sha = "a".repeat(64);
    run(
        "INSERT INTO attachments (id, project_id, name, mime, size, sha256, created_at)
         VALUES (?1, ?2, 'note.txt', 'text/plain', 5, ?3, 'now')",
        &[&uid(840), &p, &sha],
    );
    let blob = data_dir
        .join("projects")
        .join(&p)
        .join("attachments")
        .join(&sha);
    std::fs::create_dir_all(&blob).expect("blob dir");
    std::fs::write(blob.join("note.txt"), b"hello").expect("blob");
    run(
        "INSERT INTO skills (id, project_id, name, payload) VALUES (?1, ?2, 'review', ?3)",
        &[
            &uid(850),
            &p,
            &format!(r#"{{"id":"{}","name":"review"}}"#, uid(850)),
        ],
    );
    let skills = data_dir.join("skills-root");
    std::fs::create_dir_all(skills.join("review/refs")).expect("skills");
    std::fs::write(skills.join("review/SKILL.md"), b"# review").expect("skill");
    std::fs::write(skills.join("review/refs/a.jsonl"), b"not a row\n").expect("skill file");
    skills
}
