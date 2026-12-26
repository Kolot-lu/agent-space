//! Changeset, onboarding findings and project-settings mapping.

mod kind;
mod kind_import;
mod kind_in;
mod kind_plan;
#[cfg(test)]
mod tests;
mod tooling;
mod view;

pub(crate) use kind::{changeset, parse_changeset_id};
pub(crate) use kind_in::kinds_in;
pub(crate) use view::{findings, onboarding_run, section_in, settings_view};

use kas_domain::{self as domain, ChangeAuthor, ItemStatus};
use kas_protocol::{self as wire, ChangeAuthorDto, ChangeItemDto, ItemStatusDto};

pub(super) fn item_out(item: &domain::ChangeItem) -> ChangeItemDto {
    let error = match item.status() {
        ItemStatus::Failed { error } => Some(error.clone()),
        ItemStatus::Pending | ItemStatus::Applied | ItemStatus::Rejected | ItemStatus::Undone => {
            None
        }
    };
    ChangeItemDto {
        index: item.index(),
        kind: kind::kind_out(item.kind()),
        status: status_out(item.status()),
        error,
        has_undo: item.undo().is_some(),
    }
}

pub(super) fn author_out(author: &ChangeAuthor) -> ChangeAuthorDto {
    match author {
        ChangeAuthor::User => ChangeAuthorDto::User,
        ChangeAuthor::Agent { agent } => ChangeAuthorDto::Agent {
            agent: wire::AgentId::new(agent.to_string()),
        },
        ChangeAuthor::Client { name } => ChangeAuthorDto::Client { name: name.clone() },
        ChangeAuthor::System => ChangeAuthorDto::System,
    }
}

fn status_out(status: &ItemStatus) -> ItemStatusDto {
    match status {
        ItemStatus::Pending => ItemStatusDto::Pending,
        ItemStatus::Applied => ItemStatusDto::Applied,
        ItemStatus::Rejected => ItemStatusDto::Rejected,
        ItemStatus::Failed { .. } => ItemStatusDto::Failed,
        ItemStatus::Undone => ItemStatusDto::Undone,
    }
}
