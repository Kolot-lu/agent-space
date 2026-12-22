//! Project templates: starter and imported sets of roles, rules, MCP servers, skills and
//! autonomy that can be applied to a project after a preview.

mod apply;
mod export;
mod format;
mod placeholder;
mod plan;
mod plan_tooling;
mod service;
mod source;
mod starters;
mod types;

pub use format::{
    TEMPLATE_EXTENSION, TEMPLATE_FILE_NAME, TEMPLATE_FORMAT, TemplateDoc, TemplateFile,
    TemplateRole, TemplateRule, TemplateSkill,
};
pub use service::{TemplateDeps, TemplateService};
pub use starters::STARTER_PREFIX;
pub use types::{
    ChangeOp, ItemKind, Template, TemplateApplyReport, TemplateChange, TemplateCounts,
    TemplateOrigin, TemplatePreview, TemplateSource, TemplateSummary,
};
