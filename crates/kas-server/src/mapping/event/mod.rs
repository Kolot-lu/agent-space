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

/// Maps an application event onto a wire push event.
///
/// Report and feed events are not on the wire yet, so they map to nothing.
#[must_use]
pub(crate) fn event(event: AppEvent) -> Option<Event> {
    match event {
        AppEvent::ProjectSaved { project: p } => Some(Event::ProjectSaved {
            project: project(&p),
        }),
        AppEvent::ProjectDeleted { id } => Some(Event::ProjectDeleted {
            id: wire::ProjectId::new(id.to_string()),
        }),
        AppEvent::ProjectIdentityChangedByCoordinator { project: p } => {
            Some(Event::ProjectIdentityChangedByCoordinator {
                project: project(&p),
            })
        }
        AppEvent::AgentSaved { agent: a } => Some(Event::AgentSaved { agent: agent(&a) }),
        AppEvent::AgentDeleted { id } => Some(Event::AgentDeleted {
            id: wire::AgentId::new(id.to_string()),
        }),
        AppEvent::AgentEventAppended { event: e } => Some(Event::AgentEventAppended {
            event: agent_event(&e),
        }),
        AppEvent::TaskSaved { task: t } => Some(Event::TaskSaved { task: task(&t) }),
        AppEvent::TaskDeleted { id } => Some(Event::TaskDeleted {
            id: wire::TaskId::new(id.to_string()),
        }),
        AppEvent::MessageSaved { message: m } => Some(Event::MessageSaved {
            message: message(&m),
        }),
        AppEvent::PermissionSaved { request: r } => Some(Event::PermissionSaved {
            request: permission_request(&r),
        }),
        AppEvent::ProviderStateChanged { status } => Some(Event::ProviderStateChanged {
            status: super::provider_setup_status(&status),
        }),
        AppEvent::ProviderInstallProgress { provider, progress } => {
            Some(Event::ProviderInstallProgress {
                provider: provider.as_str().to_owned(),
                progress: super::install_progress(&progress),
            })
        }
        AppEvent::ProviderModelsChanged { provider } => Some(Event::ProviderModelsChanged {
            provider: provider.as_str().to_owned(),
        }),
        AppEvent::AccountUsageChanged { provider } => Some(Event::AccountUsageChanged {
            provider: provider.as_str().to_owned(),
        }),
        AppEvent::ModelSettingsChanged { project } => Some(Event::ModelSettingsChanged {
            project: project.map(|id| wire::ProjectId::new(id.to_string())),
        }),
        AppEvent::CommandSaved { run } => Some(Event::CommandSaved {
            run: command_run(&run),
        }),
        AppEvent::SystemLoadSampled {
            load,
            running_heavy,
            limits,
        } => Some(Event::SystemLoad {
            load: system_load(&load),
            running_heavy,
            limits: command_limits(&limits),
        }),
        AppEvent::MemoryChanged { project } => Some(Event::MemoryChanged {
            project: wire::ProjectId::new(project.to_string()),
        }),
        AppEvent::MemoryIndexProgress {
            project,
            embedded,
            total,
        } => Some(Event::MemoryIndexProgress {
            project: wire::ProjectId::new(project.to_string()),
            embedded,
            total,
        }),
        AppEvent::ResourcesChanged { view } => Some(Event::ResourcesChanged {
            view: super::resource_view(&view),
        }),
        AppEvent::SemanticSearchChanged { status } => Some(Event::SemanticSearchChanged {
            status: super::semantic_search_status(&status),
        }),
        AppEvent::StorageChanged { project } => Some(Event::StorageChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        }),
        AppEvent::OverlapsChanged { project } => Some(Event::OverlapsChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        }),
        AppEvent::PlanChanged { project } => Some(Event::PlanChanged {
            project: wire::ProjectId::new(project.to_string()),
        }),
        AppEvent::RulesChanged { project } => Some(Event::RulesChanged {
            project_id: wire::ProjectId::new(project.to_string()),
        }),
        AppEvent::ReportCreated { .. } | AppEvent::FeedAppended { .. } => None,
    }
}
