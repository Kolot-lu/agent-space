//! The entity table of format v1.

use super::{Section, Shape, Spec};
use kas_app::ArchiveOptions;

const fn payload(file: &'static str, section: Section, sql: &'static str) -> Spec {
    Spec {
        file,
        section,
        sql,
        shape: Shape::Payload,
        json_cols: &[],
        strip: &[],
    }
}

const fn columns(
    file: &'static str,
    section: Section,
    sql: &'static str,
    json_cols: &'static [&'static str],
) -> Spec {
    Spec {
        file,
        section,
        sql,
        shape: Shape::Columns,
        json_cols,
        strip: &[],
    }
}

use Section::{Core, History, Index};

static SPECS: &[Spec] = &[
    payload(
        "tasks.jsonl",
        Core,
        "SELECT payload FROM tasks WHERE project_id = ?1 ORDER BY id",
    ),
    payload(
        "reports.jsonl",
        Core,
        "SELECT payload FROM reports WHERE project_id = ?1 ORDER BY created_at, id",
    ),
    payload(
        "task_reviews.jsonl",
        Core,
        "SELECT payload FROM task_reviews WHERE project_id = ?1 ORDER BY requested_at, id",
    ),
    columns(
        "plan_nodes.jsonl",
        Core,
        "SELECT id, parent_id, ord, kind, payload, created_at, updated_at
         FROM plan_nodes WHERE project_id = ?1 ORDER BY id",
        &["payload"],
    ),
    columns(
        "plan_edges.jsonl",
        Core,
        "SELECT from_id, to_id, kind FROM plan_edges
         WHERE project_id = ?1 ORDER BY from_id, to_id, kind",
        &[],
    ),
    columns(
        "plan_phases.jsonl",
        Core,
        "SELECT id, number, payload FROM plan_phases WHERE project_id = ?1 ORDER BY number, id",
        &["payload"],
    ),
    columns(
        "rules.jsonl",
        Core,
        "SELECT m.id, m.kind, m.status, m.title, m.body, m.tags, m.links, m.author,
                m.created_at, m.supersedes, m.superseded_by,
                r.scope, r.source, r.reason, r.proposed_by, r.enforced_by,
                r.last_confirmed_at, r.last_matched_at
         FROM memory_records m JOIN rule_meta r ON r.record_id = m.id
         WHERE m.project_id = ?1 ORDER BY m.id",
        &["tags", "links"],
    ),
    columns(
        "memory_records.jsonl",
        Core,
        "SELECT id, kind, status, title, body, tags, links, author, created_at,
                supersedes, superseded_by
         FROM memory_records
         WHERE project_id = ?1 AND id NOT IN (SELECT record_id FROM rule_meta) ORDER BY id",
        &["tags", "links"],
    ),
    payload(
        "mcp_servers.jsonl",
        Core,
        "SELECT payload FROM mcp_servers WHERE project_id = ?1 ORDER BY name, id",
    ),
    payload(
        "skills.jsonl",
        Core,
        "SELECT payload FROM skills WHERE project_id = ?1 ORDER BY name, id",
    ),
    payload(
        "secrets.jsonl",
        Core,
        "SELECT payload FROM secrets WHERE project_id = ?1 ORDER BY name, id",
    ),
    columns(
        "attachments.jsonl",
        Core,
        "SELECT id, name, mime, size, sha256, created_at
         FROM attachments WHERE project_id = ?1 ORDER BY created_at, id",
        &[],
    ),
    Spec {
        file: "history/agents.jsonl",
        section: History,
        sql: "SELECT payload FROM agents WHERE project_id = ?1 ORDER BY id",
        shape: Shape::Payload,
        json_cols: &[],
        strip: &["session_id"],
    },
    columns(
        "history/agent_events.jsonl",
        History,
        "SELECT e.agent_id, e.seq, e.at_nanos, e.kind_json
         FROM agent_events e JOIN agents a ON a.id = e.agent_id
         WHERE a.project_id = ?1 ORDER BY e.agent_id, e.seq",
        &["kind_json"],
    ),
    columns(
        "history/messages.jsonl",
        History,
        "SELECT id, recipient_agent_id, created_at_nanos, read_at_nanos, payload, attachments
         FROM messages WHERE project_id = ?1 ORDER BY created_at_nanos, id",
        &["payload", "attachments"],
    ),
    payload(
        "history/feed_entries.jsonl",
        History,
        "SELECT payload FROM feed_entries WHERE project_id = ?1 ORDER BY at, id",
    ),
    payload(
        "history/questions.jsonl",
        History,
        "SELECT payload FROM questions WHERE project_id = ?1 ORDER BY created_at, id",
    ),
    payload(
        "history/permission_requests.jsonl",
        History,
        "SELECT p.payload FROM permission_requests p JOIN agents a ON a.id = p.agent_id
         WHERE a.project_id = ?1 AND p.is_pending = 0 ORDER BY p.created_at_nanos, p.id",
    ),
    columns(
        "history/usage_entries.jsonl",
        History,
        "SELECT at, agent_id, task_id, role, provider, model, input, output, cache_read,
                cache_write
         FROM usage_entries WHERE project_id = ?1 ORDER BY at, agent_id",
        &[],
    ),
    columns(
        "history/changesets.jsonl",
        History,
        "SELECT id, created_at, open, payload FROM changesets
         WHERE project_id = ?1 ORDER BY created_at, id",
        &["payload"],
    ),
    columns(
        "index/code_files.jsonl",
        Index,
        "SELECT repo_id, path, blob, language, refs_json FROM code_files
         WHERE project_id = ?1 ORDER BY repo_id, path",
        &["refs_json"],
    ),
    columns(
        "index/code_symbols.jsonl",
        Index,
        "SELECT repo_id, path, qualified, name, kind, line_start, line_end, signature, doc,
                body, rank
         FROM code_symbols WHERE project_id = ?1 ORDER BY repo_id, path, qualified",
        &[],
    ),
    columns(
        "index/search_chunks.jsonl",
        Index,
        "SELECT key, kind, source, path, title, text, repo_id FROM search_chunks
         WHERE project_id = ?1 ORDER BY key",
        &[],
    ),
];

/// Specs selected by the export options, in write order.
pub(in crate::archive) fn specs_for(
    options: ArchiveOptions,
) -> impl Iterator<Item = &'static Spec> {
    SPECS.iter().filter(move |spec| match spec.section {
        Section::Core => true,
        Section::History => options.include_history,
        Section::Index => options.include_index,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEVER_EXPORTED: &[&str] = &[
        "forge_links",
        "merge_entries",
        "limit_timers",
        "context_snapshots",
        "storage_marks",
        "command_output_bytes",
        "secret_uses",
        "account_usage",
        "settings_provider_binary",
        "project_identity_undo",
        "vector_keys",
    ];

    #[test]
    fn no_spec_reads_a_never_exported_table() {
        for spec in SPECS {
            for table in NEVER_EXPORTED {
                assert!(!spec.sql.contains(table), "{} reads {table}", spec.file);
            }
        }
    }

    #[test]
    fn files_are_unique_and_jsonl() {
        let mut seen = std::collections::BTreeSet::new();
        for spec in SPECS {
            assert!(
                std::path::Path::new(spec.file)
                    .extension()
                    .is_some_and(|ext| ext == "jsonl")
            );
            assert!(seen.insert(spec.file), "duplicate {}", spec.file);
        }
    }
}
