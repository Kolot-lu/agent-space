//! Push events and agent timeline DTOs.

mod agent;
#[cfg(test)]
mod tests;

use kas_app::AppEvent;
use kas_protocol::{self as wire, Event};

use super::agent::agent;
use super::command::{command_limits, command_run, system_load};
use super::message::message;
use super::permission::permission_request;
use super::project::project;
use super::task::task;

pub(crate) use agent::agent_event;

// Events with no wire counterpart.
use AppEvent::{QuestionsForUser, RemoteClientRevoked, RemoteClientsChanged};

/// Maps an application event onto a wire push event.
#[must_use]
pub(crate) fn event(event: AppEvent) -> Option<Event> {
    match event {
        AppEvent::ProjectSaved { project: p } => Event::ProjectSaved {
            project: project(&p),
        },
        AppEvent::ProjectDeleted { id } => Event::ProjectDeleted {
            id: wire::ProjectId::new(id.to_string()),
        },
        AppEvent::ProjectIdentityChangedByCoordinator { project: p } => {
            let project = project(&p);
            Event::ProjectIdentityChangedByCoordinator { project }
        }
        AppEvent::AgentSaved { agent: a } => Event::AgentSaved { agent: agent(&a) },
        AppEvent::AgentDeleted { id } => Event::AgentDeleted {
            id: wire::AgentId::new(id.to_string()),
        },
        AppEvent::AgentEventAppended { event: e } => Event::AgentEventAppended {
            event: agent_event(&e),
        },
        AppEvent::TaskSaved { task: t } => Event::TaskSaved { task: task(&t) },
        AppEvent::TaskDeleted { id } => Event::TaskDeleted {
            id: wire::TaskId::new(id.to_string()),
        },
        AppEvent::MessageSaved { message: m } => Event::MessageSaved {
            message: message(&m),
        },
        AppEvent::PermissionSaved { request: r } => Event::PermissionSaved {
            request: permission_request(&r),
        },
        AppEvent::ProviderStateChanged { status } => Event::ProviderStateChanged {
            status: super::provider_setup_status(&status),
        },
        AppEvent::ProviderInstallProgress { provider, progress } => {
            install_progress(&provider, &progress)
        }
        AppEvent::ProviderModelsChanged { provider } => Event::ProviderModelsChanged {
            provider: provider.as_str().to_owned(),
        },
        AppEvent::PromptQueueChanged { agent, items } => prompt_queue_changed(agent, &items),
        AppEvent::AccountUsageChanged { provider } => Event::AccountUsageChanged {
            provider: provider.as_str().to_owned(),
        },
        AppEvent::ModelSettingsChanged { project } => Event::ModelSettingsChanged {
            project: project.map(|id| wire::ProjectId::new(id.to_string())),
        },
        AppEvent::CommandSaved { run } => Event::CommandSaved {
            run: command_run(&run),
        },
        AppEvent::SystemLoadSampled {
            load,
            running_heavy,
            running_light,
            limits,
        } => Event::SystemLoad {
            load: system_load(&load),
            running_heavy,
            running_light: (running_light > 0).then_some(running_light),
            limits: command_limits(&limits),
        },
        AppEvent::MemoryChanged { project } => memory_changed(project),
        AppEvent::ResourcesChanged { view } => Event::ResourcesChanged {
            view: super::resource_view(&view),
        },
        AppEvent::SemanticSearchChanged { status } => Event::SemanticSearchChanged {
            status: super::semantic_search_status(&status),
        },
        AppEvent::StorageChanged { project } => Event::StorageChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::OverlapsChanged { project } => Event::OverlapsChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        },
        AppEvent::PlanChanged { project } => plan_changed(project),
        AppEvent::RulesChanged { project } => rules_changed(project),
        AppEvent::ReportCreated { report: r } => Event::ReportCreated {
            report: super::report::report(&r),
        },
        AppEvent::FeedAppended { entry } => Event::FeedAppended {
            entry: super::report::feed_entry(&entry),
        },
        AppEvent::AutonomyChanged { project } => autonomy_changed(project),
        AppEvent::SecretsChanged { project } => secrets_changed(project),
        AppEvent::ChangesetChanged { project, changeset } => changeset_changed(project, changeset),
        AppEvent::QuestionChanged { project, question } => question_changed(project, question),
        AppEvent::ToolingChanged { project } => tooling_changed(project),
        AppEvent::UsageChanged { project } => usage_changed(project),
        AppEvent::UsageBudget { project, status } => usage_budget(project, &status),
        AppEvent::TaskReviewChanged { project, task } => task_review_changed(project, task),
        AppEvent::ForgeChanged(link) => forge_changed(&link),
        AppEvent::MergeQueueChanged { project, entry } => merge_queue_changed(project, &entry),
        pushed @ (AppEvent::ExportProgress { .. }
        | AppEvent::ImportProgress { .. }
        | AppEvent::PreviewServersChanged { .. }
        | AppEvent::MemoryIndexProgress { .. }
        | AppEvent::EventsMissed { .. }
        | AppEvent::NoticeRaised(_)
        | AppEvent::SecretUsed { .. }
        | AppEvent::SessionSlotsChanged) => return pushed_event(pushed),
        RemoteClientRevoked(_) | RemoteClientsChanged | QuestionsForUser { .. } => return None,
    }
    .into()
}

fn install_progress(
    provider: &kas_domain::ProviderId,
    progress: &kas_app::InstallProgress,
) -> Event {
    Event::ProviderInstallProgress {
        provider: provider.as_str().to_owned(),
        progress: super::install_progress(progress),
    }
}

fn prompt_queue_changed(agent: kas_domain::AgentId, items: &[kas_domain::QueuedPrompt]) -> Event {
    Event::PromptQueueChanged {
        agent: wire::AgentId::new(agent.to_string()),
        prompts: items.iter().map(super::queued_prompt).collect(),
    }
}

fn pushed_event(event: AppEvent) -> Option<Event> {
    match event {
        AppEvent::PreviewServersChanged { agent, servers } => Some(Event::PreviewServersChanged {
            agent: wire::AgentId::new(agent.to_string()),
            servers: servers.iter().map(super::preview_server).collect(),
        }),
        AppEvent::ExportProgress {
            project,
            name,
            index,
            total,
            entity,
            rows,
            bytes,
        } => Some(Event::ExportProgress {
            project: wire::ProjectId::new(project.to_string()),
            name,
            index,
            total,
            entity,
            rows,
            bytes,
        }),
        AppEvent::ImportProgress { done, total } => Some(Event::ImportProgress { done, total }),
        AppEvent::EventsMissed { missed } => Some(Event::Resync { missed }),
        AppEvent::SecretUsed { project, .. } => Some(secret_used(project)),
        AppEvent::NoticeRaised(notice) => Some(Event::NoticeRaised(super::notice(&notice))),
        AppEvent::MemoryIndexProgress {
            project,
            embedded,
            total,
        } => Some(memory_index_progress(project, embedded, total)),
        AppEvent::SessionSlotsChanged => Some(Event::SessionSlotsChanged),
        _ => None,
    }
}

fn memory_changed(project: kas_domain::ProjectId) -> Event {
    Event::MemoryChanged {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn forge_changed(link: &kas_domain::ForgeLink) -> Event {
    Event::ForgeChanged {
        project: super::project_id_out(link.project()),
        link: super::forge_link(link),
    }
}

fn memory_index_progress(project: kas_domain::ProjectId, embedded: u64, total: u64) -> Event {
    Event::MemoryIndexProgress {
        project: wire::ProjectId::new(project.to_string()),
        embedded,
        total,
    }
}

fn rules_changed(project: kas_domain::ProjectId) -> Event {
    Event::RulesChanged {
        project_id: wire::ProjectId::new(project.to_string()),
    }
}

fn autonomy_changed(project: kas_domain::ProjectId) -> Event {
    Event::AutonomyChanged {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn secrets_changed(project: kas_domain::ProjectId) -> Event {
    Event::SecretsChanged {
        project_id: wire::ProjectId::new(project.to_string()),
    }
}

fn secret_used(project: kas_domain::ProjectId) -> Event {
    Event::SecretUsed {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn plan_changed(project: kas_domain::ProjectId) -> Event {
    Event::PlanChanged {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn tooling_changed(project: kas_domain::ProjectId) -> Event {
    Event::ToolingChanged {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn changeset_changed(project: kas_domain::ProjectId, changeset: kas_domain::ChangesetId) -> Event {
    Event::ChangesetChanged {
        project: wire::ProjectId::new(project.to_string()),
        changeset: wire::ChangesetId::new(changeset.to_string()),
    }
}

fn question_changed(project: kas_domain::ProjectId, question: kas_domain::QuestionId) -> Event {
    Event::QuestionChanged {
        project: wire::ProjectId::new(project.to_string()),
        question: wire::QuestionId::new(question.to_string()),
    }
}

fn usage_changed(project: kas_domain::ProjectId) -> Event {
    Event::UsageChanged {
        project: wire::ProjectId::new(project.to_string()),
    }
}

fn merge_queue_changed(project: kas_domain::ProjectId, entry: &kas_domain::MergeEntry) -> Event {
    Event::MergeQueueChanged {
        project: wire::ProjectId::new(project.to_string()),
        entry: super::merge_entry(entry),
    }
}

fn task_review_changed(project: kas_domain::ProjectId, task: kas_domain::TaskId) -> Event {
    Event::TaskReviewChanged {
        project: wire::ProjectId::new(project.to_string()),
        task: wire::TaskId::new(task.to_string()),
    }
}

fn usage_budget(project: kas_domain::ProjectId, status: &kas_domain::BudgetStatus) -> Event {
    Event::UsageBudget {
        project: wire::ProjectId::new(project.to_string()),
        status: super::usage::budget_status(status),
    }
}
