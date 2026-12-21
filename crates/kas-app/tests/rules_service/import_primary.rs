//! Rule import sources read the flagged primary repository.

use super::support::{fx, tracked_file};

struct RootFiles {
    primary: std::path::PathBuf,
}

#[async_trait::async_trait]
impl kas_app::ports::RepoFiles for RootFiles {
    async fn tracked(
        &self,
        root: &std::path::Path,
    ) -> kas_app::AppResult<Vec<(String, kas_domain::BlobHash)>> {
        if root == self.primary {
            Ok(vec![tracked_file("AGENTS.md")])
        } else {
            Ok(vec![tracked_file("README.md")])
        }
    }

    async fn read(
        &self,
        _root: &std::path::Path,
        path: &str,
        _max_bytes: u64,
    ) -> kas_app::AppResult<Option<String>> {
        Ok((path == "AGENTS.md").then(|| "# Rules\n".to_owned()))
    }

    async fn tree_hash(
        &self,
        _root: &std::path::Path,
        _dir: &str,
    ) -> kas_app::AppResult<Option<String>> {
        Ok(None)
    }
}

#[tokio::test]
async fn import_sources_reads_the_flagged_primary_repo() {
    let fx = fx().await;
    let other = abs_other();
    let mut stored = fx.deps.projects.get(fx.project).await.unwrap().unwrap();
    let flagged = kas_domain::RepoId::from_uuid(uuid::Uuid::from_u128(55));
    let extra = kas_domain::Repo::new(
        flagged,
        stored.id(),
        kas_domain::RepoName::new("rules-root").unwrap(),
        other.clone(),
        "develop".into(),
        None,
        Vec::new(),
    )
    .expect("repo");
    let mut repos = stored.repos().to_vec();
    repos.push(extra);
    stored.set_repos(repos).unwrap();
    stored.set_primary_repo(flagged).unwrap();
    fx.deps.projects.save(&stored).await.unwrap();
    let fakes = kas_app::testing::MemoryFakes::new();
    let mut memory = fakes.deps();
    memory.files = std::sync::Arc::new(RootFiles { primary: other });
    let rules = kas_app::RulesService::new(
        fx.deps.clone(),
        memory,
        std::sync::Arc::new(kas_app::testing::FakeRuleRepo::new(std::sync::Arc::clone(
            &fakes.records,
        ) as _)) as _,
    );
    let sources = rules.import_sources(fx.project).await.expect("sources");
    let paths: Vec<&str> = sources.iter().map(|row| row.path.as_str()).collect();
    assert_eq!(paths, vec!["rules-root:AGENTS.md"]);
}

fn abs_other() -> std::path::PathBuf {
    kas_domain::test_support::abs_path("rules-primary-other")
}
