//! Behaviour suite for [`TemplateRepo`].

use crate::ports::{StoredSource, StoredTemplate, TemplateRepo};
use crate::testing::suites::helpers::unwrap_ok;

fn row(id: &str, at: i64, source: StoredSource) -> StoredTemplate {
    StoredTemplate {
        id: id.to_owned(),
        name: format!("Template {id}"),
        description: "A description".to_owned(),
        source,
        imported_at: at,
        body: "{\"format\":1}".to_owned(),
    }
}

/// Runs the generic template-repo checks against `repo`, which must start empty.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(repo: &dyn TemplateRepo) {
    assert_eq!(unwrap_ok(repo.list().await), Some(Vec::new()));
    assert_eq!(unwrap_ok(repo.get("missing").await), Some(None));

    let file = row(
        "a",
        10,
        StoredSource::File {
            path: "/tmp/a.kastemplate".to_owned(),
        },
    );
    let git = row(
        "b",
        20,
        StoredSource::Git {
            url: "https://example.invalid/team/templates.git".to_owned(),
            path: Some("rust".to_owned()),
        },
    );
    let root_git = row(
        "c",
        5,
        StoredSource::Git {
            url: "https://example.invalid/team/other.git".to_owned(),
            path: None,
        },
    );
    for item in [&file, &git, &root_git] {
        assert!(unwrap_ok(repo.save(item).await).is_some());
    }
    assert_eq!(unwrap_ok(repo.get("a").await), Some(Some(file.clone())));
    assert_eq!(unwrap_ok(repo.get("b").await), Some(Some(git.clone())));
    assert_eq!(unwrap_ok(repo.get("c").await), Some(Some(root_git.clone())));

    let listed = unwrap_ok(repo.list().await).unwrap_or_default();
    let ids: Vec<&str> = listed.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids, ["b", "a", "c"], "newest import first");

    let mut changed = file.clone();
    "Renamed".clone_into(&mut changed.name);
    changed.imported_at = 30;
    assert!(unwrap_ok(repo.save(&changed).await).is_some());
    assert_eq!(unwrap_ok(repo.get("a").await), Some(Some(changed)));
    assert_eq!(unwrap_ok(repo.list().await).map(|rows| rows.len()), Some(3));

    assert!(unwrap_ok(repo.delete("a").await).is_some());
    assert!(unwrap_ok(repo.delete("a").await).is_some());
    assert_eq!(unwrap_ok(repo.get("a").await), Some(None));
    assert_eq!(unwrap_ok(repo.list().await).map(|rows| rows.len()), Some(2));
}
