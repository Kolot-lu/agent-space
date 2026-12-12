//! Process supervision, process-tree control, git worktrees and system observation.
//!
//! Supervises processes, kills process trees, manages git worktrees and observes system load.
//! All process spawning and git command execution goes through this crate. It does not own
//! provider protocol logic or SQL.
