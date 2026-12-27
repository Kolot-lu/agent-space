//! Maps application events to notice drafts, looking up names only.

use super::notice::NoticeKind;
use super::text::{cap, plain};
use crate::ports::{AutonomyRepo, QuestionRepo};
use crate::{AppEvent, Deps};
use kas_domain::autonomy::StopReason;
use kas_domain::{
    AgentId, AutonomyState, BudgetLevel, PermissionStatus, ProjectId, QuestionId, ReportOutcome,
    TaskId,
};
use std::sync::Arc;

/// A notice before throttling: the item key drives deduplication.
pub(super) struct Draft {
    pub kind: NoticeKind,
    pub item: String,
    pub project: ProjectId,
    pub agent: Option<AgentId>,
    pub task: Option<TaskId>,
    pub question: Option<QuestionId>,
    pub title: String,
    pub body: String,
}

pub(super) struct Source {
    pub deps: Deps,
    pub questions: Arc<dyn QuestionRepo>,
    pub autonomy: Arc<dyn AutonomyRepo>,
}

impl Source {
    pub(super) async fn draft(&self, event: &AppEvent) -> Option<Draft> {
        match event {
            AppEvent::PermissionSaved { request } => {
                if *request.status() != PermissionStatus::Pending {
                    return None;
                }
                let agent = request.agent_id();
                let (project, name) = self.agent(agent).await?;
                let place = self.project_name(project).await;
                Some(Draft {
                    kind: NoticeKind::NeedsInput,
                    item: request.id().to_string(),
                    project,
                    agent: Some(agent),
                    task: None,
                    question: None,
                    title: cap(&format!("{name} needs your approval")),
                    body: cap(&format!("A permission request is waiting in {place}")),
                })
            }
            AppEvent::QuestionsForUser {
                project,
                agent,
                first,
                count,
            } => {
                let task = self.questions.get(*first).await.ok().flatten()?.task();
                let name = self.agent(*agent).await.map(|(_, name)| name);
                let name = name.unwrap_or_else(|| "An agent".to_owned());
                let place = self.project_name(*project).await;
                let (title, body) = if *count == 1 {
                    (
                        format!("{name} has a question for you"),
                        format!("Open the question in {place}"),
                    )
                } else {
                    (
                        format!("{name} has {count} questions for you"),
                        format!("Open the questions in {place}"),
                    )
                };
                Some(Draft {
                    kind: NoticeKind::NeedsInput,
                    item: first.to_string(),
                    project: *project,
                    agent: Some(*agent),
                    task,
                    question: Some(*first),
                    title: cap(&title),
                    body: cap(&body),
                })
            }
            AppEvent::ReportCreated { report } => self.report_draft(report).await,
            AppEvent::AutonomyChanged { project } => self.autonomy_draft(*project).await,
            AppEvent::UsageBudget { project, status } => {
                if status.level() != BudgetLevel::Exceeded {
                    return None;
                }
                let place = self.project_name(*project).await;
                Some(Draft {
                    kind: NoticeKind::BudgetExceeded,
                    item: format!("{project}:{}", status.period_start().unix_timestamp()),
                    project: *project,
                    agent: None,
                    task: None,
                    question: None,
                    title: "Token budget exceeded".to_owned(),
                    body: cap(&format!("{place} used up its token budget")),
                })
            }
            _ => None,
        }
    }

    async fn report_draft(&self, report: &kas_domain::Report) -> Option<Draft> {
        let task = report.task()?;
        let kind = match report.outcome() {
            ReportOutcome::Completed => NoticeKind::TaskDone,
            ReportOutcome::Failed | ReportOutcome::Crashed => NoticeKind::TaskFailed,
            ReportOutcome::Blocked => return None,
        };
        let title = match self.deps.tasks.get(task).await.ok().flatten() {
            Some(found) => plain(found.title().as_str()),
            None => String::new(),
        };
        let what = if title.is_empty() {
            "A task".to_owned()
        } else {
            title
        };
        let verb = if kind == NoticeKind::TaskDone {
            "is done"
        } else {
            "failed"
        };
        let place = self.project_name(report.project()).await;
        Some(Draft {
            kind,
            item: task.to_string(),
            project: report.project(),
            agent: Some(report.agent()),
            task: Some(task),
            question: None,
            title: cap(&format!("{what} {verb}")),
            body: cap(&format!("In {place}")),
        })
    }

    async fn autonomy_draft(&self, project: ProjectId) -> Option<Draft> {
        let (_, state) = self.autonomy.get(project).await.ok().flatten()?;
        let AutonomyState::Stopped { reason, at } = state else {
            return None;
        };
        let (kind, title) = match reason {
            StopReason::UserPaused => return None,
            StopReason::PhaseFinished { .. } => (NoticeKind::PhaseDone, "A phase is finished"),
            StopReason::PlanFinished => (NoticeKind::PlanDone, "The plan is finished"),
            StopReason::BudgetTokens { .. } => {
                (NoticeKind::AutonomyStopped, "Autonomy hit its token budget")
            }
            StopReason::BudgetTime { .. } => {
                (NoticeKind::AutonomyStopped, "Autonomy hit its time budget")
            }
            StopReason::RepeatedFailures { .. } => (
                NoticeKind::AutonomyStopped,
                "Autonomy stopped after repeated failures",
            ),
            StopReason::UnanswerablePermission { .. } => (
                NoticeKind::AutonomyStopped,
                "Autonomy needs a permission decision",
            ),
        };
        let place = self.project_name(project).await;
        Some(Draft {
            kind,
            item: format!("{project}:{}", at.unix_timestamp()),
            project,
            agent: None,
            task: None,
            question: None,
            title: title.to_owned(),
            body: cap(&format!("In {place}")),
        })
    }

    async fn agent(&self, id: AgentId) -> Option<(ProjectId, String)> {
        let agent = self.deps.agents.get(id).await.ok().flatten()?;
        Some((agent.project_id(), plain(agent.name().as_str())))
    }

    async fn project_name(&self, id: ProjectId) -> String {
        match self.deps.projects.get(id).await.ok().flatten() {
            Some(project) => plain(project.name().as_str()),
            None => "your project".to_owned(),
        }
    }
}
