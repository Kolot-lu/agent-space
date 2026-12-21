//! Behaviour suite for [`UsageRepo`].

use crate::ports::{ProjectRepo, TaskRepo, UsageFilter, UsageRepo};
use crate::testing::suites::helpers::{save_suite_project, todo_task, unwrap_ok};
use kas_domain::{
    AgentId, BudgetId, BudgetLevel, BudgetPeriod, BudgetScope, ProjectId, ProviderId, RoleName,
    TaskId, TokenBudget, TokenUsage, UsageEntry, UsageGroup,
};
use time::{Date, Duration, Month, OffsetDateTime, Time, UtcOffset};
use uuid::Uuid;

/// Runs the generic usage-repo checks against `repo`.
///
/// # Panics
/// Panics when an assertion fails.
pub async fn run(projects: &dyn ProjectRepo, tasks: &dyn TaskRepo, repo: &dyn UsageRepo) {
    let project = ProjectId::from_uuid(Uuid::from_u128(81));
    let other = ProjectId::from_uuid(Uuid::from_u128(82));
    save_suite_project(projects, project, "UseAlpha", "usage-suite-a").await;
    save_suite_project(projects, other, "UseBeta", "usage-suite-b").await;
    let task = TaskId::from_uuid(Uuid::from_u128(83));
    if let Some(row) = todo_task(task, project, "ledger") {
        assert!(tasks.save(&row).await.is_ok());
    }
    totals_and_filters(repo, project, other, task).await;
    task_model_totals(repo, project, task).await;
    daily_with_offset(repo, project).await;
    budgets_crud(repo, project, other, task).await;
    warned_per_period(repo, project).await;
    delete_project_rows(projects, repo, project, task).await;
}

fn tokens(n: u64) -> TokenUsage {
    TokenUsage {
        input: n,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    }
}

fn at(hour: u8) -> Option<OffsetDateTime> {
    Some(
        Date::from_calendar_date(2026, Month::March, 10)
            .ok()?
            .with_time(Time::from_hms(hour, 0, 0).ok()?)
            .assume_utc(),
    )
}

fn entry(
    project: ProjectId,
    agent: u128,
    task: Option<TaskId>,
    role: &str,
    model: &str,
    hour: u8,
    count: u64,
) -> Option<UsageEntry> {
    Some(UsageEntry::new(
        at(hour)?,
        project,
        AgentId::from_uuid(Uuid::from_u128(agent)),
        task,
        RoleName::new(role).ok()?,
        (ProviderId::new("claude").ok()?, model.into()),
        tokens(count),
    ))
}

fn budget(
    id: u128,
    scope: BudgetScope,
    period: BudgetPeriod,
    max_tokens: u64,
) -> Option<TokenBudget> {
    TokenBudget::new(
        BudgetId::from_uuid(Uuid::from_u128(id)),
        scope,
        period,
        max_tokens,
    )
    .ok()
}

fn filter(project: Option<ProjectId>) -> UsageFilter {
    UsageFilter {
        project,
        since: OffsetDateTime::UNIX_EPOCH,
        task: None,
        role: None,
        offset: UtcOffset::UTC,
    }
}

async fn totals_and_filters(
    repo: &dyn UsageRepo,
    project: ProjectId,
    other: ProjectId,
    task: TaskId,
) {
    let Some(first) = entry(project, 1, Some(task), "core", "opus", 10, 10) else {
        return;
    };
    let Some(second) = entry(project, 2, None, "ui", "sonnet", 11, 5) else {
        return;
    };
    let Some(third) = entry(other, 3, None, "core", "opus", 12, 7) else {
        return;
    };
    assert!(repo.append(&first).await.is_ok());
    assert!(repo.append(&second).await.is_ok());
    assert!(repo.append(&third).await.is_ok());
    let by_role =
        unwrap_ok(repo.totals(filter(Some(project)), UsageGroup::Role).await).unwrap_or_default();
    assert_eq!(by_role.len(), 2);
    let by_agent =
        unwrap_ok(repo.totals(filter(Some(project)), UsageGroup::Agent).await).unwrap_or_default();
    assert_eq!(by_agent.len(), 2);
    let by_task =
        unwrap_ok(repo.totals(filter(Some(project)), UsageGroup::Task).await).unwrap_or_default();
    assert!(
        by_task
            .iter()
            .any(|(key, usage)| key == &task.to_string() && usage.total() == 10)
    );
    let mut only_task = filter(Some(project));
    only_task.task = Some(task);
    assert_eq!(unwrap_ok(repo.sum(only_task).await), Some(10));
    let mut only_role = filter(Some(project));
    only_role.role = RoleName::new("ui").ok();
    assert_eq!(unwrap_ok(repo.sum(only_role).await), Some(5));
    assert_eq!(unwrap_ok(repo.sum(filter(Some(project))).await), Some(15));
    assert_eq!(unwrap_ok(repo.has_entries(project).await), Some(true));
}

async fn task_model_totals(repo: &dyn UsageRepo, project: ProjectId, task: TaskId) {
    let Some(later) = entry(project, 1, Some(task), "core", "opus", 13, 4) else {
        return;
    };
    let Some(at_sonnet) = at(14) else {
        return;
    };
    let Some(role) = RoleName::new("core").ok() else {
        return;
    };
    let Some(provider) = ProviderId::new("claude").ok() else {
        return;
    };
    let other_model = UsageEntry::new(
        at_sonnet,
        project,
        AgentId::from_uuid(Uuid::from_u128(4)),
        Some(task),
        role,
        (provider, "sonnet".into()),
        tokens(6),
    );
    assert!(repo.append(&later).await.is_ok());
    assert!(repo.append(&other_model).await.is_ok());
    let rows = unwrap_ok(repo.task_model_totals(filter(Some(project))).await).unwrap_or_default();
    assert!(
        rows.iter()
            .any(|row| row.task == task && row.model == "opus" && row.tokens >= 14)
    );
    assert!(
        rows.iter()
            .any(|row| row.task == task && row.model == "sonnet" && row.tokens == 6)
    );
    assert!(rows.iter().all(|row| row.task == task));
}

async fn daily_with_offset(repo: &dyn UsageRepo, project: ProjectId) {
    let Some(offset) = UtcOffset::from_hms(2, 0, 0).ok() else {
        return;
    };
    // 22:00 UTC is next local day at +2.
    let Some(late) = entry(project, 1, None, "core", "opus", 22, 3) else {
        return;
    };
    assert!(repo.append(&late).await.is_ok());
    let Some(midnight) = at(0) else {
        return;
    };
    let mut filt = filter(Some(project));
    filt.offset = offset;
    filt.since = midnight - Duration::days(1);
    let days = unwrap_ok(repo.daily(filt, 7).await).unwrap_or_default();
    let Some(eleventh) = Date::from_calendar_date(2026, Month::March, 11).ok() else {
        return;
    };
    assert!(
        days.iter()
            .any(|row| row.day() == eleventh && row.total() >= 3)
    );
}

async fn budgets_crud(repo: &dyn UsageRepo, project: ProjectId, other: ProjectId, task: TaskId) {
    let Some(all) = budget(91, BudgetScope::AllProjects, BudgetPeriod::Month, 1000) else {
        return;
    };
    let Some(one) = budget(92, BudgetScope::Project(project), BudgetPeriod::Day, 200) else {
        return;
    };
    let Some(foreign) = budget(93, BudgetScope::Project(other), BudgetPeriod::Week, 300) else {
        return;
    };
    let Some(task_budget) = budget(94, BudgetScope::Task(task), BudgetPeriod::Total, 50) else {
        return;
    };
    for row in [&all, &one, &foreign, &task_budget] {
        assert!(repo.save_budget(row).await.is_ok());
    }
    let listed = unwrap_ok(repo.list_budgets(Some(project)).await).unwrap_or_default();
    assert!(listed.iter().any(|row| row.id() == all.id()));
    assert!(listed.iter().any(|row| row.id() == one.id()));
    assert!(listed.iter().any(|row| row.id() == task_budget.id()));
    assert!(!listed.iter().any(|row| row.id() == foreign.id()));
    let loaded = unwrap_ok(repo.get_budget(one.id()).await).flatten();
    assert_eq!(loaded.as_ref().map(TokenBudget::max_tokens), Some(200));
    assert!(repo.delete_budget(one.id()).await.is_ok());
    assert_eq!(unwrap_ok(repo.get_budget(one.id()).await).flatten(), None);
}

async fn warned_per_period(repo: &dyn UsageRepo, project: ProjectId) {
    let id = BudgetId::from_uuid(Uuid::from_u128(95));
    let Some(saved) = budget(95, BudgetScope::Project(project), BudgetPeriod::Day, 100) else {
        return;
    };
    assert!(repo.save_budget(&saved).await.is_ok());
    let Some(start) = at(0) else {
        return;
    };
    assert_eq!(unwrap_ok(repo.warned(id, start).await).flatten(), None);
    assert!(
        repo.set_warned(id, start, BudgetLevel::Warning)
            .await
            .is_ok()
    );
    assert_eq!(
        unwrap_ok(repo.warned(id, start).await).flatten(),
        Some(BudgetLevel::Warning)
    );
    let next = start + Duration::days(1);
    assert_eq!(unwrap_ok(repo.warned(id, next).await).flatten(), None);
}

async fn delete_project_rows(
    projects: &dyn ProjectRepo,
    repo: &dyn UsageRepo,
    project: ProjectId,
    task: TaskId,
) {
    assert!(projects.delete_data(project).await.is_ok());
    assert_eq!(unwrap_ok(repo.has_entries(project).await), Some(false));
    let listed = unwrap_ok(repo.list_budgets(None).await).unwrap_or_default();
    assert!(
        listed
            .iter()
            .any(|row| matches!(row.scope(), BudgetScope::AllProjects))
    );
    assert!(
        !listed
            .iter()
            .any(|row| row.scope() == &BudgetScope::Project(project))
    );
    let _ = task;
}

#[cfg(test)]
mod fake_suite {
    use super::run;
    use crate::ports::TaskRepo;
    use crate::testing::repos::{
        FakeOnboardingRepo, FakeToolingRepo, FakeUsageRepo, InMemoryProjectDataLinks,
        InMemoryProjectRepo, InMemoryTaskRepo,
    };
    use std::sync::Arc;

    #[tokio::test]
    async fn fake_usage_repo_suite() {
        let projects = InMemoryProjectRepo::new();
        let tasks = Arc::new(InMemoryTaskRepo::new());
        let usage = Arc::new(FakeUsageRepo::with_tasks(
            Arc::clone(&tasks) as Arc<dyn TaskRepo>
        ));
        let mut links = InMemoryProjectDataLinks::fresh(
            Arc::clone(&tasks),
            Arc::new(FakeOnboardingRepo::new()),
            Arc::new(FakeToolingRepo::new()),
        );
        links.usage = Some(Arc::clone(&usage));
        projects.attach_data(links);
        run(&projects, tasks.as_ref(), usage.as_ref()).await;
    }
}
