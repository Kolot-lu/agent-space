//! Rule tool argument structs.

use schemars::JsonSchema;
use serde::Deserialize;

/// `get_rules` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct GetRulesArgs {
    /// Optional scope text (`project`, `role:core`, `module:<id>`, `glob:<pattern>`).
    #[serde(default)]
    pub scope: Option<String>,
    /// Optional tags; a rule must carry every listed tag.
    #[serde(default)]
    pub tags: Option<Vec<String>>,
}

/// `propose_rule` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ProposeRuleArgs {
    /// Full rule text. The title is the first sentence, at most 120 characters.
    pub text: String,
    /// Scope text; omitted means `project`.
    #[serde(default)]
    pub scope: Option<String>,
    /// Optional tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Why the rule is proposed.
    #[serde(default)]
    pub reason: Option<String>,
}

/// `retire_rule` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RetireRuleArgs {
    /// Rule record id (uuid).
    pub id: String,
    /// Optional reason.
    #[serde(default)]
    pub reason: Option<String>,
}

/// One coordinator decision in `review_rule_proposals`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RuleDecisionArgs {
    /// Proposed rule id (uuid) from `list_rule_proposals`.
    pub rule_id: String,
    /// `approve` or `reject`.
    pub decision: String,
    /// Why; shown to the user in the feed and on the proposal's message.
    #[serde(default)]
    pub reason: Option<String>,
}

/// Which proposals a selector decision covers; set fields all have to match.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct RuleSelectorArgs {
    /// `import`, `agent`, `coordinator`, `user` or `correction`.
    #[serde(default)]
    pub source: Option<String>,
    /// Tag the rule must carry.
    #[serde(default)]
    pub tag: Option<String>,
    /// Exact scope text (`project`, `role:core`, `module:<id>`, `glob:<pattern>`).
    #[serde(default)]
    pub scope: Option<String>,
    /// Every open proposal.
    #[serde(default)]
    pub all: bool,
}

/// One decision applied to all proposals a selector matches.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct RuleSelectionArgs {
    /// Which proposals.
    pub select: RuleSelectorArgs,
    /// `approve` or `reject`.
    pub decision: String,
    /// Why; shown in the feed and on each proposal's message.
    #[serde(default)]
    pub reason: Option<String>,
}

/// `review_rule_proposals` arguments.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct ReviewRuleProposalsArgs {
    /// Selector decisions, applied first, in order (a later one overrides an earlier one).
    #[serde(default)]
    pub selectors: Vec<RuleSelectionArgs>,
    /// Decisions per rule id, applied after the selectors and overriding them.
    #[serde(default)]
    pub decisions: Vec<RuleDecisionArgs>,
}

/// `list_rule_proposals` arguments.
#[derive(Debug, Default, Deserialize, JsonSchema)]
pub(crate) struct ListRuleProposalsArgs {
    /// Read these proposals (uuids) in full; skips the summary.
    #[serde(default)]
    pub ids: Option<Vec<String>>,
    /// One line per proposal instead of the summary (paged).
    #[serde(default)]
    pub full: bool,
    /// Narrow to one source, as in the selectors.
    #[serde(default)]
    pub source: Option<String>,
    /// Narrow to one tag.
    #[serde(default)]
    pub tag: Option<String>,
    /// Narrow to one exact scope.
    #[serde(default)]
    pub scope: Option<String>,
    /// First line of a full listing; default 0.
    #[serde(default)]
    pub offset: Option<usize>,
    /// Lines of a full listing; default 50, at most 100.
    #[serde(default)]
    pub limit: Option<usize>,
}
