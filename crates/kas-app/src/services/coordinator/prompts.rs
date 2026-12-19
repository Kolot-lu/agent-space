//! Bootstrap and first-prompt text for a newly spawned coordinator.

use kas_domain::Project;

/// Bootstrap prompt: the coordinator system prompt plus a short project header.
fn bootstrap_prompt(project: &Project) -> String {
    let isolation_line = match project.isolation() {
        kas_domain::IsolationMode::InPlace => {
            "Agents share one folder: give each agent its own files or area, never two agents the same file."
        }
        kas_domain::IsolationMode::Worktrees => {
            "Each agent works in its own git worktree and branch."
        }
    };
    format!(
        "{}\n\nProject: {} ({})\n{isolation_line}",
        crate::prompts::COORDINATOR,
        project.name().as_str(),
        project.id()
    )
}

/// First prompt for a newly spawned coordinator, optionally including the user's first message.
pub(super) fn first_prompt(project: &Project, first_message: Option<&str>) -> String {
    let bootstrap = bootstrap_prompt(project);
    match first_message {
        Some(text) => format!("{bootstrap}\n\n---\n\nThe user's first message:\n{text}"),
        None => bootstrap,
    }
}

#[cfg(test)]
mod bootstrap_tests {
    #![allow(clippy::expect_used)]

    use super::{bootstrap_prompt, first_prompt};
    use kas_domain::test_support::abs_path;
    use kas_domain::{IsolationMode, Project, ProjectId, ProjectName};
    use time::OffsetDateTime;
    use uuid::Uuid;

    fn project_with(mode: IsolationMode) -> Project {
        let mut project = Project::new(
            ProjectId::from_uuid(Uuid::from_u128(1)),
            ProjectName::new("Demo").expect("name"),
            OffsetDateTime::UNIX_EPOCH,
        );
        project.set_root(abs_path("demo")).expect("root");
        project.set_isolation(mode);
        project
    }

    #[test]
    fn bootstrap_prompt_mentions_in_place_isolation() {
        let prompt = bootstrap_prompt(&project_with(IsolationMode::InPlace));
        assert!(prompt.contains(
            "Agents share one folder: give each agent its own files or area, never two agents the same file."
        ));
    }

    #[test]
    fn bootstrap_prompt_mentions_worktrees_isolation() {
        let prompt = bootstrap_prompt(&project_with(IsolationMode::Worktrees));
        assert!(prompt.contains("Each agent works in its own git worktree and branch."));
    }

    #[test]
    fn first_prompt_appends_user_message() {
        let prompt = first_prompt(
            &project_with(IsolationMode::InPlace),
            Some("set up the repo"),
        );
        assert!(prompt.contains("The user's first message:\nset up the repo"));
        assert!(prompt.contains("---"));
    }
}
