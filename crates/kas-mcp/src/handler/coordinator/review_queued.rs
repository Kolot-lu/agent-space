//! MCP text for a queued merge-approve outcome.

use kas_app::QueuedRepo;

pub(super) fn format_queued(repos: &[QueuedRepo]) -> String {
    if let [only] = repos {
        return format!("queued for merge: #{}", only.position);
    }
    let parts: Vec<String> = repos
        .iter()
        .map(|repo| format!("{} #{}", repo.repo_name, repo.position))
        .collect();
    format!("queued for merge: {}", parts.join(", "))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::format_queued;
    use kas_app::QueuedRepo;
    use kas_domain::RepoId;

    fn repo(name: &str, position: u32) -> QueuedRepo {
        QueuedRepo {
            repo: "00000000-0000-0000-0000-000000000002"
                .parse::<RepoId>()
                .expect("repo id"),
            repo_name: name.into(),
            position,
        }
    }

    #[test]
    fn queued_one_repo_omits_repo_name() {
        assert_eq!(format_queued(&[repo("app", 2)]), "queued for merge: #2");
    }

    #[test]
    fn queued_many_repos_names_each() {
        assert_eq!(
            format_queued(&[repo("app", 2), repo("web", 1)]),
            "queued for merge: app #2, web #1"
        );
    }
}
