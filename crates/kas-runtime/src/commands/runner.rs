//! [`CommandRunner`] over [`ProcessRunner`].

use crate::RuntimeError;
use crate::process::{ProcessChild, ProcessRunner};
use kas_app::{AppResult, CommandRunner, RunningProcess};
use std::path::Path;

/// Spawns command processes through the shared [`ProcessRunner`].
#[derive(Debug, Default, Clone)]
pub struct ProcessCommandRunner {
    runner: ProcessRunner,
}

impl ProcessCommandRunner {
    /// Creates a runner that reuses [`ProcessRunner`].
    #[must_use]
    pub fn new() -> Self {
        Self {
            runner: ProcessRunner::new(),
        }
    }
}

#[async_trait::async_trait]
impl CommandRunner for ProcessCommandRunner {
    async fn spawn(
        &self,
        argv: &[String],
        cwd: &Path,
        env: &[(String, String)],
    ) -> AppResult<Box<dyn RunningProcess>> {
        let (program, rest) = split_argv(argv)?;
        let env_refs: Vec<(&str, &str)> = env
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .collect();
        let child = self.runner.spawn(program, rest, cwd, &env_refs).await?;
        Ok(Box::new(ProcessChild::new(child)))
    }
}

fn split_argv(argv: &[String]) -> AppResult<(&str, &[String])> {
    let (program, rest) = argv
        .split_first()
        .ok_or_else(|| RuntimeError::message("command argv must not be empty"))?;
    if program.is_empty() {
        return Err(RuntimeError::message("command program must not be empty").into());
    }
    Ok((program.as_str(), rest))
}
