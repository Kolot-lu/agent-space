//! Project-rule list, write and hygiene UI commands.

use super::{Handler, done, failure};
use crate::mapping;
use kas_app::{AppResult, RuleInput as AppInput, RuleView};
use kas_protocol::{
    ApiError, CommandOutput, MemoryRecordId, Outcome, ProjectId, RecordStatus, RuleCheck,
    RuleInput, RuleScope,
};

impl Handler {
    pub(super) async fn list_rules(
        &self,
        project_id: ProjectId,
        statuses: Vec<RecordStatus>,
        tag: Option<String>,
        scope: Option<RuleScope>,
    ) -> Outcome {
        let filter = match mapping::rule_filter_in(statuses, tag, scope) {
            Ok(filter) => filter,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            listed(self.rules.list(id, filter).await)
        })
        .await
    }

    pub(super) async fn get_rule(&self, project_id: ProjectId, rule_id: MemoryRecordId) -> Outcome {
        self.with_rule(project_id, rule_id, |project, id| async move {
            self.inspected_rule(project, id).await
        })
        .await
    }

    pub(super) async fn add_rule(&self, project_id: ProjectId, input: RuleInput) -> Outcome {
        let input = match parsed_input(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            written(self.rules.add_by_user(id, input).await)
        })
        .await
    }

    pub(super) async fn approve_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        edit: Option<RuleInput>,
    ) -> Outcome {
        let edit = match edit.map(parsed_input).transpose() {
            Ok(edit) => edit,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_rule(project_id, rule_id, |project, id| async move {
            written(self.rules.approve(project, id, edit).await)
        })
        .await
    }

    pub(super) async fn reject_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        reason: Option<String>,
    ) -> Outcome {
        self.done_rule(project_id, rule_id, RuleDone::Reject { reason })
            .await
    }

    pub(super) async fn restore_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
    ) -> Outcome {
        self.with_rule(project_id, rule_id, |project, id| async move {
            written(self.rules.restore(project, id).await)
        })
        .await
    }

    pub(super) async fn undo_rule_batch(&self, project_id: ProjectId, batch_id: String) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.undo_batch(id, &batch_id).await {
                Ok(done) => Outcome::Success {
                    output: CommandOutput::RuleBatchUndone {
                        restored: done.restored,
                        skipped: done.skipped,
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn last_rule_batch(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.last_batch(id).await {
                Ok(batch) => Outcome::Success {
                    output: CommandOutput::LastRuleBatch {
                        batch: batch.as_ref().map(mapping::rule_batch),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn edit_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        input: RuleInput,
    ) -> Outcome {
        let input = match parsed_input(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_rule(project_id, rule_id, |project, id| async move {
            written(self.rules.edit(project, id, input).await)
        })
        .await
    }

    pub(super) async fn retire_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        reason: Option<String>,
    ) -> Outcome {
        self.done_rule(project_id, rule_id, RuleDone::Retire { reason })
            .await
    }

    pub(super) async fn confirm_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
    ) -> Outcome {
        self.done_rule(project_id, rule_id, RuleDone::Confirm).await
    }

    pub(super) async fn set_rule_checks(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        checks: Vec<RuleCheck>,
    ) -> Outcome {
        let checks = mapping::rule_checks_in(checks);
        self.with_rule(project_id, rule_id, |project, id| async move {
            written(self.rules.set_checks(project, id, checks).await)
        })
        .await
    }

    pub(super) async fn list_stale_rules(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.stale(id).await {
                Ok(rows) => Outcome::Success {
                    output: CommandOutput::StaleRules {
                        rules: rows.iter().map(mapping::stale_rule).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn list_rule_conflicts(&self, project_id: ProjectId) -> Outcome {
        self.with_project_id(project_id, |id| async move {
            match self.rules.conflicts(id).await {
                Ok(pairs) => Outcome::Success {
                    output: CommandOutput::RuleConflicts {
                        pairs: pairs.iter().map(mapping::rule_pair).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    pub(super) async fn check_rule(
        &self,
        project_id: ProjectId,
        input: RuleInput,
        exclude: Option<MemoryRecordId>,
    ) -> Outcome {
        let input = match parsed_input(input) {
            Ok(input) => input,
            Err(error) => return Outcome::Failure { error },
        };
        let exclude = match exclude
            .as_ref()
            .map(mapping::parse_memory_record_id)
            .transpose()
        {
            Ok(id) => id,
            Err(error) => return Outcome::Failure { error },
        };
        self.with_project_id(project_id, |id| async move {
            match self.rules.check(id, &input, exclude).await {
                Ok(issues) => Outcome::Success {
                    output: CommandOutput::RuleIssues {
                        issues: issues.iter().map(mapping::rule_issue).collect(),
                    },
                },
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn done_rule(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        action: RuleDone,
    ) -> Outcome {
        self.with_rule(project_id, rule_id, |project, id| async move {
            let result = match action {
                RuleDone::Reject { reason } => self.rules.reject(project, id, reason).await,
                RuleDone::Retire { reason } => self.rules.retire(project, id, reason).await,
                RuleDone::Confirm => self.rules.confirm(project, id).await,
            };
            match result {
                Ok(()) => done(),
                Err(err) => failure(err),
            }
        })
        .await
    }

    async fn with_rule<F, Fut>(
        &self,
        project_id: ProjectId,
        rule_id: MemoryRecordId,
        f: F,
    ) -> Outcome
    where
        F: FnOnce(kas_domain::ProjectId, kas_domain::MemoryRecordId) -> Fut,
        Fut: std::future::Future<Output = Outcome>,
    {
        self.with_project_id(project_id, move |project| async move {
            match mapping::parse_memory_record_id(&rule_id) {
                Ok(id) => f(project, id).await,
                Err(error) => Outcome::Failure { error },
            }
        })
        .await
    }

    async fn inspected_rule(
        &self,
        project: kas_domain::ProjectId,
        id: kas_domain::MemoryRecordId,
    ) -> Outcome {
        let view = match self.rules.get(project, id).await {
            Ok(view) => view,
            Err(err) => return failure(err),
        };
        match self.memory.history(project, id).await {
            Ok(history) => Outcome::Success {
                output: CommandOutput::Rule {
                    rule: mapping::rule_view(&view),
                    history: mapping::rule_history(&history),
                },
            },
            Err(err) => failure(err),
        }
    }
}

enum RuleDone {
    Reject { reason: Option<String> },
    Retire { reason: Option<String> },
    Confirm,
}

fn parsed_input(input: RuleInput) -> Result<AppInput, ApiError> {
    mapping::rule_input_in(input)
}

fn written(result: AppResult<RuleView>) -> Outcome {
    match result {
        Ok(view) => Outcome::Success {
            output: CommandOutput::Rule {
                rule: mapping::rule_view(&view),
                history: Vec::new(),
            },
        },
        Err(err) => failure(err),
    }
}

fn listed(result: AppResult<Vec<RuleView>>) -> Outcome {
    match result {
        Ok(rules) => Outcome::Success {
            output: CommandOutput::Rules {
                rules: rules.iter().map(mapping::rule_view).collect(),
            },
        },
        Err(err) => failure(err),
    }
}
