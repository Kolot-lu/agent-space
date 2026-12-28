//! JSON-schema argument structs for MCP tools.

mod agents;
mod commands;
mod mailbox;
mod memory;
mod merge_queue;
mod models;
mod plan;
mod project;
mod question;
mod reviewer;
mod rules;
mod secrets;
mod storage;
mod tasks;

pub(crate) use mailbox::{
    GetAttachmentArgs, ListAttachmentsArgs, ListMessagesArgs, ReadInboxArgs, SendMessageArgs,
};

pub(crate) use agents::{
    AgentRefArgs, CapturePreviewArgs, GetAgentOutputArgs, SendInputArgs, SetAgentModelArgs,
    SetPermissionModeArgs, SpawnAgentArgs,
};

pub(crate) use merge_queue::{CancelMergeArgs, MergeCheckArg, RetryMergeArgs, SetMergeChecksArgs};

pub(crate) use tasks::{
    AddTaskDecisionArgs, AnswerPermissionArgs, AssignTaskArgs, CheckpointNumberArgs,
    CheckpointTaskArgs, CreateCheckpointArgs, CreateTaskArgs, EditTaskArgs, GetTaskArgs,
    GetTaskReviewArgs, LinkTasksArgs, ListTasksArgs, RemoveTaskDecisionArgs, UpdateTaskArgs,
};

pub(crate) use project::{
    AskCoordinatorArgs, CompleteTaskArgs, NoteArgs, PostStatusArgs, SetProjectIsolationArgs,
    UpdateProjectArgs,
};
pub(crate) use question::{AskUserArgs, OptionArgs, WithdrawQuestionArgs};

pub(crate) use models::{
    ListModelsArgs, ModelChoiceArgs, ModelDefaultsArgs, SetProjectModelsArgs, SetRoleModelArgs,
};

pub(crate) use commands::{
    CommandOutputArgs, CommandRefArgs, KillCommandArgs, ListCommandsArgs, ReadCommandOutputArgs,
    RunCommandArgs, SearchCommandOutputArgs, SetCommandLimitsArgs,
};

pub(crate) use storage::{
    CleanupItemsArg, CleanupStorageArgs, RequestWorkspaceArgs, WorkspaceRepoArgs,
};

pub(crate) use memory::{
    GetCodeMapArgs, GetMemoryRecordArgs, GetModuleSummaryArgs, GetTaskContextArgs, RememberArgs,
    RememberLinkArgs, RetireMemoryArgs, SearchMemoryArgs, SupersedeArgs,
};

pub(crate) use rules::{
    GetRulesArgs, ListRuleProposalsArgs, ProposeRuleArgs, RetireRuleArgs, ReviewRuleProposalsArgs,
    RuleDecisionArgs, RuleSelectionArgs,
};
pub(crate) use secrets::{ListSecretsArgs, ProposeSecretArgs};

pub(crate) use plan::{
    DeletePhaseArgs, DeletePlanNodeArgs, GetPhaseArgs, GetPlanNodeArgs, GetPlanOverviewArgs,
    LinkNodesArgs, SetTaskPlanArgs, UpsertPhaseArgs, UpsertPlanNodeArgs,
};
pub(crate) use reviewer::{GetReviewArgs, SubmitFindingArgs, SubmitReviewArgs};
