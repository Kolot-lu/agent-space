//! Project aggregate root.

mod aggregate;
mod identity;
mod patch;

#[cfg(test)]
mod tests;

pub use aggregate::Project;
pub use identity::{
    IconColor, IsolationMode, PROJECT_DESCRIPTION_MAX_CHARS, ProjectDescription, ProjectIcon,
    ProjectIdentity,
};
pub use patch::ProjectPatch;
