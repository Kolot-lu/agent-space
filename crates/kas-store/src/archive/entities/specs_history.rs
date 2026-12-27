//! Export specs of the history and index sections (see `specs.rs` for the core ones).

use super::derive;
use super::specs::{columns, keys, payload, typed};
use super::{Section, Shape, Spec};

use Section::{History, Index};

pub(super) static HISTORY: &[Spec] = &[
    Spec {
        file: "history/agents.jsonl",
        section: History,
        sql: "SELECT payload FROM agents WHERE project_id = ?1 ORDER BY id",
        shape: Shape::Payload,
        json_cols: &[],
        strip: &["session_id"],
        loads: &[keys(
            "INSERT INTO agents (id, project_id, name, payload, workspace_kind)
             VALUES (?2, ?1,
                 CASE WHEN json_extract(?4, '$.removed_at') IS NULL THEN ?3 ELSE ?3 || '#' || ?2 END,
                 ?4, NULL)",
            &["id", "name", ""],
        )],
        fresh: Some(derive::fresh_agent),
    },
    columns(
        "history/agent_events.jsonl",
        History,
        "SELECT e.agent_id, e.seq, e.at_nanos, e.kind_json
         FROM agent_events e JOIN agents a ON a.id = e.agent_id
         WHERE a.project_id = ?1 ORDER BY e.agent_id, e.seq",
        &["kind_json"],
        &[keys(
            "INSERT INTO agent_events (agent_id, seq, at_nanos, kind_json)
             VALUES (?2, ?3, ?4, ?5)",
            &["agent_id", "seq", "at_nanos", "kind_json"],
        )],
    ),
    columns(
        "history/messages.jsonl",
        History,
        "SELECT id, recipient_agent_id, created_at_nanos, read_at_nanos, payload, attachments
         FROM messages WHERE project_id = ?1 ORDER BY created_at_nanos, id",
        &["payload", "attachments"],
        &[keys(
            "INSERT INTO messages (id, project_id, recipient_agent_id, created_at_nanos,
                                   read_at_nanos, payload, attachments)
             VALUES (?2, ?1, ?3, ?4, ?5, ?6, ?7)",
            &[
                "id",
                "recipient_agent_id",
                "created_at_nanos",
                "read_at_nanos",
                "payload",
                "attachments",
            ],
        )],
    ),
    payload(
        "history/feed_entries.jsonl",
        History,
        "SELECT payload FROM feed_entries WHERE project_id = ?1 ORDER BY at, id",
        &[typed(
            "INSERT INTO feed_entries (id, project_id, at, payload) VALUES (?1, ?2, ?3, ?4)",
            derive::feed_entry,
        )],
    ),
    payload(
        "history/questions.jsonl",
        History,
        "SELECT payload FROM questions WHERE project_id = ?1 ORDER BY created_at, id",
        &[
            typed(
                "INSERT INTO questions (id, project_id, asker_id, task_id, status, fingerprint,
                                        created_at, answered_at, payload)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                derive::question,
            ),
            typed(crate::repos::INSERT_ASKS, derive::question_asks),
        ],
    ),
    payload(
        "history/permission_requests.jsonl",
        History,
        "SELECT p.payload FROM permission_requests p JOIN agents a ON a.id = p.agent_id
         WHERE a.project_id = ?1 AND p.is_pending = 0 ORDER BY p.created_at_nanos, p.id",
        &[typed(
            "INSERT INTO permission_requests (id, agent_id, created_at_nanos, is_pending, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            derive::permission_request,
        )],
    ),
    columns(
        "history/usage_entries.jsonl",
        History,
        "SELECT at, agent_id, task_id, role, provider, model, input, output, cache_read,
                cache_write
         FROM usage_entries WHERE project_id = ?1 ORDER BY at, agent_id",
        &[],
        &[keys(
            "INSERT INTO usage_entries (at, project_id, agent_id, task_id, role, provider, model,
                                        input, output, cache_read, cache_write)
             VALUES (?2, ?1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            &[
                "at",
                "agent_id",
                "task_id",
                "role",
                "provider",
                "model",
                "input",
                "output",
                "cache_read",
                "cache_write",
            ],
        )],
    ),
    columns(
        "history/changesets.jsonl",
        History,
        "SELECT id, created_at, open, payload FROM changesets
         WHERE project_id = ?1 ORDER BY created_at, id",
        &["payload"],
        &[keys(
            "INSERT INTO changesets (id, project_id, created_at, open, payload)
             VALUES (?2, ?1, ?3, ?4, ?5)",
            &["id", "created_at", "open", "payload"],
        )],
    ),
    columns(
        "index/code_files.jsonl",
        Index,
        "SELECT repo_id, path, blob, language, refs_json FROM code_files
         WHERE project_id = ?1 ORDER BY repo_id, path",
        &["refs_json"],
        &[keys(
            "INSERT INTO code_files (project_id, repo_id, path, blob, language, refs_json)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            &["repo_id", "path", "blob", "language", "refs_json"],
        )],
    ),
    columns(
        "index/code_symbols.jsonl",
        Index,
        "SELECT repo_id, path, qualified, name, kind, line_start, line_end, signature, doc,
                body, rank
         FROM code_symbols WHERE project_id = ?1 ORDER BY repo_id, path, qualified",
        &[],
        &[keys(
            "INSERT INTO code_symbols (project_id, repo_id, path, qualified, name, kind,
                                       line_start, line_end, signature, doc, body, rank)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            &[
                "repo_id",
                "path",
                "qualified",
                "name",
                "kind",
                "line_start",
                "line_end",
                "signature",
                "doc",
                "body",
                "rank",
            ],
        )],
    ),
    columns(
        "index/search_chunks.jsonl",
        Index,
        "SELECT key, kind, source, path, title, text, repo_id FROM search_chunks
         WHERE project_id = ?1 ORDER BY key",
        &[],
        &[keys(
            "INSERT INTO search_chunks (project_id, key, kind, source, path, title, text, repo_id)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            &["key", "kind", "source", "path", "title", "text", "repo_id"],
        )],
    ),
];
