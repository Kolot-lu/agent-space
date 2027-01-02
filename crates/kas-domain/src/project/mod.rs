//! Project aggregate root.

mod aggregate;
mod identity;
mod moved;
mod patch;
mod repos;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_repos;

pub use aggregate::Project;
pub use identity::{
    IconColor, IsolationMode, PROJECT_DESCRIPTION_MAX_CHARS, ProjectDescription, ProjectIcon,
    ProjectIdentity,
};
pub use moved::{MoveMode, ProjectMoved};
pub use patch::ProjectPatch;
