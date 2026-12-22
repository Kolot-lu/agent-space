//! Working out what applying a template does: the preview lines and the changeset items.

use super::format::{TemplateDoc, TemplateRole};
use super::placeholder::placeholder_names;
use super::service::TemplateService;
use super::types::{ChangeOp, ItemKind, TemplateChange, TemplatePreview};
use crate::AppResult;
use crate::services::RuleFilter;
use kas_domain::{AutonomyMode, AutonomyPolicy, ChangeKind, ProjectId, RecordStatus};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The preview plus the changeset items that realise its `Add` lines.
pub(super) struct Plan {
    pub preview: TemplatePreview,
    /// Items to propose, each with the label of the preview line it belongs to.
    pub items: Vec<(String, ChangeKind)>,
}

pub(super) struct Known {
    pub(super) secret_ids: BTreeMap<String, String>,
    rule_titles: BTreeSet<String>,
}

impl TemplateService {
    /// Compares `doc` with `project`. `stage` is a folder that receives the skill files
    /// (the skill items point at it); without one the skill items are only placeholders
    /// and must not be applied.
    pub(super) async fn plan(
        &self,
        doc: &TemplateDoc,
        project: ProjectId,
        stage: Option<&Path>,
    ) -> AppResult<Plan> {
        let known = self.known(project).await?;
        let mut plan = Plan {
            preview: TemplatePreview::default(),
            items: Vec::new(),
        };
        for role in &doc.roles {
            self.plan_role(&mut plan, project, role);
        }
        plan_rules(&mut plan, doc, &known)?;
        self.plan_servers(&mut plan, doc, project, &known).await?;
        self.plan_skills(&mut plan, doc, project, stage).await?;
        self.plan_autonomy(&mut plan, doc, project).await?;
        let missing = doc
            .mcp_servers
            .iter()
            .flat_map(placeholder_names)
            .filter(|name| !known.secret_ids.contains_key(name))
            .collect::<BTreeSet<_>>();
        plan.preview.missing_secrets = missing.into_iter().collect();
        Ok(plan)
    }

    async fn known(&self, project: ProjectId) -> AppResult<Known> {
        let secret_ids = self
            .secret_names(project)
            .await?
            .into_iter()
            .map(|(id, name)| (name, id))
            .collect();
        let filter = RuleFilter {
            statuses: vec![RecordStatus::Active, RecordStatus::Proposed],
            tag: None,
            scope: None,
        };
        let rule_titles = self
            .d
            .rules
            .list(project, filter)
            .await?
            .iter()
            .map(|view| normalize(view.record.title()))
            .collect();
        Ok(Known {
            secret_ids,
            rule_titles,
        })
    }

    fn plan_role(&self, plan: &mut Plan, project: ProjectId, role: &TemplateRole) {
        let model = format!("{} {}", capitalize(role.provider.as_str()), role.model);
        let current = self.d.settings.role_override(project, &role.name);
        let choice = role.choice();
        match current {
            None => {
                let label = format!("Role {} · {model}", role.name);
                plan.add(
                    ItemKind::Role,
                    label,
                    "",
                    Some(ChangeKind::SetRoleModel {
                        role: role.name.clone(),
                        choice: Some(choice),
                    }),
                );
            }
            Some(existing) if existing == choice => {
                plan.line(
                    ChangeOp::Same,
                    ItemKind::Role,
                    format!("Role {}", role.name),
                    "already present",
                );
            }
            Some(_) => {
                let label = format!("Role {}: {model} → keep current", role.name);
                plan.line(
                    ChangeOp::Keep,
                    ItemKind::Role,
                    label,
                    "conflict, current kept",
                );
            }
        }
    }

    async fn plan_autonomy(
        &self,
        plan: &mut Plan,
        doc: &TemplateDoc,
        project: ProjectId,
    ) -> AppResult<()> {
        let Some(policy) = &doc.autonomy else {
            return Ok(());
        };
        let current = self.d.autonomy.get(project).await?.policy;
        let mode = match policy.mode() {
            AutonomyMode::Manual => "manual",
            AutonomyMode::Semi => "semi",
            AutonomyMode::Auto => "auto",
        };
        let label = format!("Autonomy · {mode}");
        if &current == policy {
            plan.line(ChangeOp::Same, ItemKind::Autonomy, label, "already present");
        } else if current == AutonomyPolicy::new_default() {
            plan.add(
                ItemKind::Autonomy,
                label,
                "",
                Some(ChangeKind::SetAutonomy {
                    policy: policy.clone(),
                }),
            );
        } else {
            plan.line(
                ChangeOp::Keep,
                ItemKind::Autonomy,
                label,
                "conflict, current kept",
            );
        }
        Ok(())
    }
}

fn plan_rules(plan: &mut Plan, doc: &TemplateDoc, known: &Known) -> AppResult<()> {
    let mut seen = known.rule_titles.clone();
    let (mut added, mut skipped) = (0_u32, 0_u32);
    for rule in &doc.rules {
        if seen.insert(normalize(&rule.title)) {
            added += 1;
            let input = rule.input(&doc.name)?;
            plan.items.push((
                format!("Rule {}", rule.title),
                ChangeKind::ProposeRule { input },
            ));
        } else {
            skipped += 1;
        }
    }
    let plural = |n: u32, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    if added > 0 {
        let note = if skipped > 0 {
            format!("{} skipped", plural(skipped, "duplicate"))
        } else {
            "proposed for review".to_owned()
        };
        plan.line(ChangeOp::Add, ItemKind::Rule, plural(added, "rule"), &note);
    } else if skipped > 0 {
        plan.line(
            ChangeOp::Same,
            ItemKind::Rule,
            plural(skipped, "rule"),
            "already present",
        );
    }
    Ok(())
}

impl Plan {
    pub(super) fn line(&mut self, op: ChangeOp, kind: ItemKind, label: String, note: &str) {
        self.preview.changes.push(TemplateChange {
            op,
            kind,
            label,
            note: note.to_owned(),
        });
    }

    pub(super) fn add(
        &mut self,
        kind: ItemKind,
        label: String,
        note: &str,
        change: Option<ChangeKind>,
    ) {
        if let Some(change) = change {
            self.items.push((label.clone(), change));
        }
        self.line(ChangeOp::Add, kind, label, note);
    }
}

pub(super) fn normalize(title: &str) -> String {
    title
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}
