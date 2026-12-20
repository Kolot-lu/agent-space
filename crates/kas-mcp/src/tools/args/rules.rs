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
