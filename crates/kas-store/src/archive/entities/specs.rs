//! The entity table of format v1.

use super::derive;
use super::{Bind, Load, Section, Shape, Spec};
use kas_app::ArchiveOptions;

pub(super) const fn payload(
    file: &'static str,
    section: Section,
    sql: &'static str,
    loads: &'static [Load],
) -> Spec {
    Spec {
        file,
        section,
        sql,
        shape: Shape::Payload,
        json_cols: &[],
        strip: &[],
        loads,
        fresh: None,
    }
}

pub(super) const fn columns(
    file: &'static str,
    section: Section,
    sql: &'static str,
    json_cols: &'static [&'static str],
    loads: &'static [Load],
) -> Spec {
    Spec {
        file,
        section,
        sql,
        shape: Shape::Columns,
        json_cols,
        strip: &[],
        loads,
        fresh: None,
    }
}

/// `?1` is the target project id; `?2..` are the listed keys of the row (`""` is the whole row).
pub(super) const fn keys(sql: &'static str, keys: &'static [&'static str]) -> Load {
    Load {
        sql,
        bind: Bind::Keys(keys),
    }
}

/// Parameters come from the typed row; `?1` is not used.
pub(super) const fn typed(sql: &'static str, derive: derive::Derive) -> Load {
    Load {
        sql,
        bind: Bind::Typed(derive),
    }
}

use Section::Core;

static CORE: &[Spec] = &[
    payload(
        "tasks.jsonl",
        Core,
        "SELECT payload FROM tasks WHERE project_id = ?1 ORDER BY id",
        &[keys(
            "INSERT INTO tasks (id, project_id, payload) VALUES (?2, ?1, ?3)",
            &["id", ""],
        )],
    ),
    payload(
        "reports.jsonl",
        Core,
        "SELECT payload FROM reports WHERE project_id = ?1 ORDER BY created_at, id",
        &[typed(
            "INSERT INTO reports (id, project_id, task_id, created_at, payload)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            derive::report,
        )],
    ),
    payload(
        "task_reviews.jsonl",
        Core,
        "SELECT payload FROM task_reviews WHERE project_id = ?1 ORDER BY requested_at, id",
        &[typed(
            "INSERT INTO task_reviews (id, project_id, task_id, author, state, payload,
                                       requested_at, finished_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            derive::review,
        )],
    ),
    columns(
        "plan_nodes.jsonl",
        Core,
        "SELECT id, parent_id, ord, kind, payload, created_at, updated_at
         FROM plan_nodes WHERE project_id = ?1 ORDER BY id",
        &["payload"],
        &[keys(
            "INSERT INTO plan_nodes (id, project_id, parent_id, ord, kind, payload, created_at,
                                     updated_at)
             VALUES (?2, ?1, ?3, ?4, ?5, ?6, ?7, ?8)",
            &[
                "id",
                "parent_id",
                "ord",
                "kind",
                "payload",
                "created_at",
                "updated_at",
            ],
        )],
    ),
    columns(
        "plan_edges.jsonl",
        Core,
        "SELECT from_id, to_id, kind FROM plan_edges
         WHERE project_id = ?1 ORDER BY from_id, to_id, kind",
        &[],
        &[keys(
            "INSERT INTO plan_edges (project_id, from_id, to_id, kind) VALUES (?1, ?2, ?3, ?4)",
            &["from_id", "to_id", "kind"],
        )],
    ),
    columns(
        "plan_phases.jsonl",
        Core,
        "SELECT id, number, payload FROM plan_phases WHERE project_id = ?1 ORDER BY number, id",
        &["payload"],
        &[keys(
            "INSERT INTO plan_phases (id, project_id, number, payload) VALUES (?2, ?1, ?3, ?4)",
            &["id", "number", "payload"],
        )],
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
        &[MEMORY_LOAD, RULE_META_LOAD],
    ),
    columns(
        "memory_records.jsonl",
        Core,
        "SELECT id, kind, status, title, body, tags, links, author, created_at,
                supersedes, superseded_by
         FROM memory_records
         WHERE project_id = ?1 AND id NOT IN (SELECT record_id FROM rule_meta) ORDER BY id",
        &["tags", "links"],
        &[MEMORY_LOAD],
    ),
    payload(
        "mcp_servers.jsonl",
        Core,
        "SELECT payload FROM mcp_servers WHERE project_id = ?1 ORDER BY name, id",
        &[keys(
            "INSERT INTO mcp_servers (id, project_id, name, payload) VALUES (?2, ?1, ?3, ?4)",
            &["id", "name", ""],
        )],
    ),
    payload(
        "skills.jsonl",
        Core,
        "SELECT payload FROM skills WHERE project_id = ?1 ORDER BY name, id",
        &[keys(
            "INSERT INTO skills (id, project_id, name, payload) VALUES (?2, ?1, ?3, ?4)",
            &["id", "name", ""],
        )],
    ),
    payload(
        "secrets.jsonl",
        Core,
        "SELECT payload FROM secrets WHERE project_id = ?1 ORDER BY name, id",
        &[typed(
            "INSERT INTO secrets (id, project_id, scope_kind, scope_repo, env, name, payload)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            derive::secret,
        )],
    ),
    columns(
        "attachments.jsonl",
        Core,
        "SELECT id, name, mime, size, sha256, created_at
         FROM attachments WHERE project_id = ?1 ORDER BY created_at, id",
        &[],
        &[keys(
            "INSERT INTO attachments (id, project_id, name, mime, size, sha256, created_at)
             VALUES (?2, ?1, ?3, ?4, ?5, ?6, ?7)",
            &["id", "name", "mime", "size", "sha256", "created_at"],
        )],
    ),
];

const MEMORY_LOAD: Load = keys(
    "INSERT INTO memory_records (id, project_id, kind, status, title, body, tags, links, author,
                                 created_at, supersedes, superseded_by)
     VALUES (?2, ?1, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
    &[
        "id",
        "kind",
        "status",
        "title",
        "body",
        "tags",
        "links",
        "author",
        "created_at",
        "supersedes",
        "superseded_by",
    ],
);

const RULE_META_LOAD: Load = keys(
    "INSERT INTO rule_meta (record_id, scope, source, reason, proposed_by, enforced_by,
                            last_confirmed_at, last_matched_at)
     VALUES (?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
    &[
        "id",
        "scope",
        "source",
        "reason",
        "proposed_by",
        "enforced_by",
        "last_confirmed_at",
        "last_matched_at",
    ],
);

/// Every spec, in write order.
pub(in crate::archive) fn all_specs() -> impl Iterator<Item = &'static Spec> {
    CORE.iter().chain(super::specs_history::HISTORY)
}

/// Specs selected by the export options, in write order.
pub(in crate::archive) fn specs_for(
    options: ArchiveOptions,
) -> impl Iterator<Item = &'static Spec> {
    all_specs().filter(move |spec| match spec.section {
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
        "command_journal",
        "command_history",
        "secret_uses",
        "account_usage",
        "settings_provider_binary",
        "project_identity_undo",
        "vector_keys",
    ];

    #[test]
    fn no_spec_reads_a_never_exported_table() {
        for spec in all_specs() {
            for table in NEVER_EXPORTED {
                assert!(!spec.sql.contains(table), "{} reads {table}", spec.file);
            }
        }
    }

    #[test]
    fn files_are_unique_and_jsonl() {
        let mut seen = std::collections::BTreeSet::new();
        for spec in all_specs() {
            assert!(
                std::path::Path::new(spec.file)
                    .extension()
                    .is_some_and(|ext| ext == "jsonl")
            );
            assert!(seen.insert(spec.file), "duplicate {}", spec.file);
        }
    }
}
