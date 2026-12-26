//! Changeset use cases: propose, approve, reject, retry, undo and settings reads.

mod access;
mod apply;
mod apply_identity;
mod apply_import;
mod apply_plan;
mod apply_repo;
mod apply_tooling;
mod normalize;
mod pick;
mod secret_proposal;
mod service;
mod summary;
mod undo;
mod view;
mod view_helpers;
mod view_types;

pub(crate) use apply::one_line_error;
pub use secret_proposal::SecretProposal;
pub use service::{ChangesetService, ChangesetTargets, PlanSlot};
pub use view_types::{
    ChangesetBrief, MySettings, ProjectSettingsView, RepoView, RoleModelSource, RoleModelView,
    RuleCounts, SecretNameView, SettingsSection,
};
