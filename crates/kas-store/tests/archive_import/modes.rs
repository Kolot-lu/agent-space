//! Copy, Replace and Merge semantics.

use crate::harness::*;
use crate::support::{PROJECT, all};
use kas_app::ArchiveOptions;
use kas_app::ports::WriteMode;

#[tokio::test(flavor = "multi_thread")]
async fn copy_rewrites_every_reference_and_never_collides() {
    let Exported {
        seeded,
        before: original,
        manifest,
        out,
        ..
    } = exported(all()).await;
    let first = import(&seeded, out.path(), &manifest, WriteMode::Copy).await;
    let second = import(&seeded, out.path(), &manifest, WriteMode::Copy).await;
    let (one, two) = (first.project.to_string(), second.project.to_string());
    assert_ne!(one, uid(PROJECT));
    assert_ne!(one, two);
    let (copy_one, copy_two) = (dump(&seeded, &one), dump(&seeded, &two));
    let old_ids = uuids_in(&original);
    let (ids_one, ids_two) = (uuids_in(&copy_one), uuids_in(&copy_two));
    assert!(
        ids_one.is_disjoint(&old_ids),
        "{:?}",
        ids_one.intersection(&old_ids)
    );
    assert!(ids_two.is_disjoint(&old_ids));
    assert!(ids_one.is_disjoint(&ids_two), "copies share ids");
    for table in [
        "tasks",
        "reports",
        "plan_nodes",
        "plan_edges",
        "memory_records",
        "secrets",
    ] {
        assert_eq!(copy_one[table].len(), original[table].len(), "{table}");
    }
    let task = &copy_one["tasks"][0][0];
    assert!(
        copy_one["plan_nodes"]
            .iter()
            .flatten()
            .any(|c| c.contains(task))
    );
    assert!(
        copy_one["memory_records"]
            .iter()
            .flatten()
            .any(|c| c.contains(task))
    );
    assert!(
        copy_one["reports"]
            .iter()
            .flatten()
            .any(|c| c.contains(task))
    );
    assert!(
        copy_one["code_files"].is_empty(),
        "a copy rebuilds its index"
    );
    assert!(first.warnings.iter().any(|w| w.contains("index")));
    assert_eq!(
        dump(&seeded, &uid(PROJECT)),
        original,
        "the source was touched"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn replace_discards_local_changes_but_keeps_local_secrets() {
    let Exported {
        seeded,
        before,
        manifest,
        out,
        ..
    } = exported(all()).await;
    raw(&seeded, "DELETE FROM tasks WHERE id = ?1", &[&uid(710)]);
    raw(
        &seeded,
        "INSERT INTO memory_records (id, project_id, kind, status, title, body, tags, links, author, created_at)
         VALUES (?1, ?2, 'note', 'active', 'Local', 'x', '[]', '[]', 'user', 1)",
        &[&uid(899), &uid(PROJECT)],
    );
    raw(
        &seeded,
        "INSERT INTO secrets (id, project_id, scope_kind, scope_repo, env, name, payload)
         VALUES (?1, ?2, 'project', '', 'default', 'LOCAL_ONLY', ?3)",
        &[&uid(898), &uid(PROJECT), &local_secret_payload()],
    );
    import(&seeded, out.path(), &manifest, WriteMode::Replace).await;
    let after = dump(&seeded, &uid(PROJECT));
    assert_eq!(after["tasks"], before["tasks"], "the deleted task is back");
    assert_eq!(
        after["memory_records"], before["memory_records"],
        "local note is gone"
    );
    let names: Vec<_> = after["secrets"].iter().map(|row| row[5].clone()).collect();
    assert!(names.contains(&"LOCAL_ONLY".to_owned()), "{names:?}");
    assert!(names.contains(&"API_TOKEN".to_owned()));
}

fn local_secret_payload() -> String {
    format!(
        r#"{{"id":"{}","project":"{}","name":"LOCAL_ONLY","description":"","scope":{{"type":"project"}},"env":"default","roles":{{"type":"all"}},"source":null,"created_at":[1970,1,0,0,0,0,0,0,0],"updated_at":[1970,1,0,0,0,0,0,0,0]}}"#,
        uid(898),
        uid(PROJECT)
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_adds_missing_rows_and_never_edits_existing_ones() {
    let Exported {
        seeded,
        manifest,
        out,
        ..
    } = exported(all()).await;
    raw(
        &seeded,
        "UPDATE tasks SET payload = ?1 WHERE id = ?2",
        &[&"{\"local\":\"edit\"}", &uid(710)],
    );
    raw(
        &seeded,
        "DELETE FROM feed_entries WHERE id = ?1",
        &[&uid(761)],
    );
    let edited = scalar(
        &seeded,
        "SELECT payload FROM tasks WHERE id = ?1",
        &[&uid(710)],
    );
    let done = import(&seeded, out.path(), &manifest, WriteMode::Merge).await;
    assert_eq!(
        scalar(
            &seeded,
            "SELECT payload FROM tasks WHERE id = ?1",
            &[&uid(710)]
        ),
        edited,
        "an existing row changed"
    );
    assert_eq!(done.inserted["tasks.jsonl"], 0);
    assert_eq!(done.kept["tasks.jsonl"], 1);
    assert_eq!(done.inserted["history/feed_entries.jsonl"], 1);
    let feed = scalar(
        &seeded,
        "SELECT COUNT(*) FROM feed_entries WHERE id = ?1",
        &[&uid(761)],
    );
    assert_eq!(feed, "1");
}

#[tokio::test(flavor = "multi_thread")]
async fn merge_into_a_missing_project_creates_it() {
    let options = ArchiveOptions::default();
    let Exported {
        seeded,
        before,
        manifest,
        out,
        ..
    } = exported(options).await;
    wipe(&seeded).await;
    import(&seeded, out.path(), &manifest, WriteMode::Merge).await;
    assert_eq!(
        trim(dump(&seeded, &uid(PROJECT)), options),
        trim(before, options)
    );
}
