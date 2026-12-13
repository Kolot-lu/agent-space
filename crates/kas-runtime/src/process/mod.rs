//! Process spawning and process-tree kill.

mod kill;
mod runner;

pub use kill::{KILL_TREE_GRACE, kill_tree};
pub use runner::{ChildHandle, ProcessLine, ProcessRunner, StdioKind};
