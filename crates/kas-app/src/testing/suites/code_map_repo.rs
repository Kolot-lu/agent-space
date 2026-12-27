//! Behaviour suite for [`CodeMapRepo`].

use crate::ports::{CodeMapRepo, ProjectRepo};
use crate::testing::suites::helpers::unwrap_ok;
use kas_domain::test_support::abs_path;
use kas_domain::{
    BlobHash, FileIndex, Language, Project, ProjectId, ProjectName, Repo, RepoId, RepoName, Symbol,
    SymbolKind,
};
use time::OffsetDateTime;
use uuid::Uuid;

const BLOB_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const BLOB_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

/// Runs the generic code-map checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, repo: &dyn CodeMapRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(31));
    let repo_id = RepoId::from_uuid(Uuid::from_u128(32));
    save_project_with_repo(projects, project, repo_id).await;

    assert!(matches!(repo.file_blobs(project, repo_id).await, Ok(list) if list.is_empty()));

    let file_a = file("src/a.rs", BLOB_A, "alpha", 10);
    let file_b = file("src/b.rs", BLOB_B, "beta", 4);
    let (Some(file_a), Some(file_b)) = (file_a, file_b) else {
        return;
    };
    assert!(repo.save_file(project, repo_id, &file_a).await.is_ok());
    assert!(repo.save_file(project, repo_id, &file_b).await.is_ok());

    let blobs = repo.file_blobs(project, repo_id).await.ok();
    assert_eq!(
        blobs.as_ref().map(|rows| rows
            .iter()
            .map(|(path, blob)| (path.as_str(), blob.as_str()))
            .collect::<Vec<_>>()),
        Some(vec![("src/a.rs", BLOB_A), ("src/b.rs", BLOB_B)])
    );

    assert!(
        repo.set_ranks(
            project,
            &[
                (repo_id, "src/a.rs".into(), "alpha".into(), 0.2),
                (repo_id, "src/b.rs".into(), "beta".into(), 0.8),
            ],
        )
        .await
        .is_ok()
    );

    let ranked = repo.symbols(project, None, None, 10).await.ok();
    assert_eq!(
        ranked.as_ref().map(|rows| rows
            .iter()
            .map(|symbol| symbol.qualified.as_str())
            .collect::<Vec<_>>()),
        Some(vec!["beta", "alpha"])
    );

    let prefixed = repo.symbols(project, None, Some("src/a"), 10).await.ok();
    assert_eq!(
        prefixed.as_ref().map(|rows| rows
            .iter()
            .map(|symbol| symbol.path.as_str())
            .collect::<Vec<_>>()),
        Some(vec!["src/a.rs"])
    );

    assert!(
        repo.remove_files(project, repo_id, &["src/a.rs".into()])
            .await
            .is_ok()
    );
    let after = repo.file_blobs(project, repo_id).await.ok();
    assert_eq!(after.as_ref().map(Vec::len), Some(1));
    let left = repo.symbols(project, None, None, 10).await.ok();
    assert_eq!(
        left.as_ref().map(|rows| rows
            .iter()
            .map(|symbol| symbol.qualified.as_str())
            .collect::<Vec<_>>()),
        Some(vec!["beta"])
    );

    light_reads(repo, project, repo_id).await;
    same_path_in_two_repos(repo, project, repo_id).await;
    duplicate_symbol_rejects_whole_file(repo, project, repo_id).await;
}

/// Outlines drop bodies only; top folders need a symbol and a folder.
async fn light_reads(repo: &dyn CodeMapRepo, project: ProjectId, repo_id: RepoId) {
    let (Some(mut nested), Some(mut empty), Some(root)) = (
        file("web/ui/c.ts", BLOB_A, "delta", 1),
        file("docs/d.rs", BLOB_A, "epsilon", 1),
        file("root.rs", BLOB_A, "zeta", 1),
    ) else {
        return;
    };
    for symbol in &mut nested.symbols {
        symbol.body = "return 1;".into();
        symbol.doc = Some("Docs stay.".into());
    }
    empty.symbols.clear();
    for item in [&nested, &empty, &root] {
        assert!(repo.save_file(project, repo_id, item).await.is_ok());
    }

    let folders = repo.top_folders(project).await.ok();
    assert_eq!(folders, Some(vec!["src".to_owned(), "web".to_owned()]));

    let full = repo.symbols(project, None, None, 10).await.ok();
    let expected = full.map(|mut symbols| {
        for symbol in &mut symbols {
            symbol.body.clear();
        }
        symbols
    });
    let outlines = repo.symbol_outlines(project, Some(repo_id)).await.ok();
    assert!(outlines.is_some());
    assert_eq!(outlines, expected);

    let added = ["web/ui/c.ts".into(), "docs/d.rs".into(), "root.rs".into()];
    assert!(repo.remove_files(project, repo_id, &added).await.is_ok());
}

/// A file whose symbols repeat a qualified name is refused and the stored version stays.
async fn duplicate_symbol_rejects_whole_file(
    repo: &dyn CodeMapRepo,
    project: ProjectId,
    repo_id: RepoId,
) {
    let Some(good) = file("src/dup.rs", BLOB_A, "gamma", 1) else {
        return;
    };
    let Some(mut twin) = file("src/dup.rs", BLOB_B, "gamma", 1) else {
        return;
    };
    let Some(mut repeat) = twin.symbols.first().cloned() else {
        return;
    };
    repeat.line_start = 5;
    repeat.line_end = 5;
    twin.symbols.push(repeat);
    assert!(repo.save_file(project, repo_id, &good).await.is_ok());
    assert!(repo.save_file(project, repo_id, &twin).await.is_err());
    let blobs = repo.file_blobs(project, repo_id).await.ok();
    assert!(blobs.is_some_and(|rows| {
        rows.iter()
            .any(|(path, blob)| path == "src/dup.rs" && blob.as_str() == BLOB_A)
    }));
    let kept = repo
        .symbols(project, Some(repo_id), Some("src/dup.rs"), 10)
        .await
        .ok();
    assert_eq!(qualified_names(kept.as_deref()), Some(vec!["gamma"]));
}

async fn same_path_in_two_repos(repo: &dyn CodeMapRepo, project: ProjectId, first: RepoId) {
    let second = RepoId::from_uuid(Uuid::from_u128(33));
    let Some(file_a) = file("src/lib.rs", BLOB_A, "alpha", 1) else {
        return;
    };
    let Some(file_b) = file("src/lib.rs", BLOB_B, "beta", 1) else {
        return;
    };
    assert!(repo.save_file(project, first, &file_a).await.is_ok());
    assert!(repo.save_file(project, second, &file_b).await.is_ok());
    assert!(
        repo.set_ranks(
            project,
            &[
                (first, "src/lib.rs".into(), "alpha".into(), 0.3),
                (second, "src/lib.rs".into(), "beta".into(), 0.9),
            ],
        )
        .await
        .is_ok()
    );
    let both = repo
        .symbols(project, None, Some("src/lib.rs"), 10)
        .await
        .ok();
    assert_eq!(both.as_ref().map(Vec::len), Some(2));
    assert!(
        both.as_ref()
            .is_some_and(|rows| rows.iter().any(|symbol| symbol.repo == Some(first)
                && symbol.qualified == "alpha"
                && (symbol.rank - 0.3).abs() < f64::EPSILON))
    );
    let only = repo
        .symbols(project, Some(second), Some("src/lib.rs"), 10)
        .await
        .ok();
    assert_eq!(qualified_names(only.as_deref()), Some(vec!["beta"]));
}

fn qualified_names(rows: Option<&[Symbol]>) -> Option<Vec<&str>> {
    rows.map(|symbols| {
        symbols
            .iter()
            .map(|symbol| symbol.qualified.as_str())
            .collect()
    })
}

fn file(path: &str, blob: &str, qualified: &str, line: u32) -> Option<FileIndex> {
    let blob = unwrap_ok(BlobHash::new(blob))?;
    Some(FileIndex {
        path: path.into(),
        repo: None,
        blob,
        language: Language::Rust,
        symbols: vec![Symbol {
            name: qualified.into(),
            qualified: qualified.into(),
            kind: SymbolKind::Function,
            path: path.into(),
            repo: None,
            line_start: line,
            line_end: line,
            signature: format!("fn {qualified}()"),
            doc: None,
            body: String::new(),
            rank: 0.0,
        }],
        references: Vec::new(),
    })
}

async fn save_project_with_repo(projects: &dyn ProjectRepo, project: ProjectId, repo_id: RepoId) {
    let Some(name) = unwrap_ok(ProjectName::new("CodeMap")) else {
        return;
    };
    let Some(repo_name) = unwrap_ok(RepoName::new("main")) else {
        return;
    };
    let Ok(attached) = Repo::new(
        repo_id,
        project,
        repo_name,
        abs_path("code-map-suite"),
        "main".into(),
        None,
        Vec::new(),
    ) else {
        return;
    };
    let mut stored = Project::new(project, name, OffsetDateTime::UNIX_EPOCH);
    assert!(stored.set_root(abs_path("code-map-suite")).is_ok());
    assert!(stored.set_repos(vec![attached]).is_ok());
    assert!(projects.save(&stored).await.is_ok());
}
