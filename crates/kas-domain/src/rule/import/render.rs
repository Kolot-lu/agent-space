//! Render active rules to AGENTS.md, CLAUDE.md or `.cursor/rules/*.mdc`.

use super::text::heading_slug;
use super::{ExportFile, RuleFileFormat};
use crate::rule::RuleScope;
use crate::{PlanNodeId, RoleName};
use std::collections::{BTreeMap, HashMap, HashSet};

const EMPTY_LINE: &str = "No active rules.";

/// Renders `rules` sorted by scope group, then title.
pub(super) fn render_rules(
    format: RuleFileFormat,
    rules: &[(String, String, RuleScope)],
    module_names: &HashMap<PlanNodeId, String>,
) -> Vec<ExportFile> {
    let groups = grouped(rules, module_names);
    match format {
        RuleFileFormat::AgentsMd => vec![markdown_file("AGENTS.md", &groups)],
        RuleFileFormat::ClaudeMd => vec![markdown_file("CLAUDE.md", &groups)],
        RuleFileFormat::CursorMdc => mdc_files(&groups),
    }
}

struct Group {
    title: String,
    slug: String,
    glob: Option<String>,
    always_apply: bool,
    rules: Vec<(String, String)>,
}

fn grouped(
    rules: &[(String, String, RuleScope)],
    module_names: &HashMap<PlanNodeId, String>,
) -> Vec<Group> {
    let mut buckets: BTreeMap<(u8, String), Group> = BTreeMap::new();
    for (title, body, scope) in rules {
        let key = group_key(scope, module_names);
        buckets
            .entry(key)
            .or_insert_with(|| new_group(scope, module_names))
            .rules
            .push((title.clone(), body.clone()));
    }
    let mut groups: Vec<Group> = buckets.into_values().collect();
    for group in &mut groups {
        group.rules.sort_by(|left, right| left.0.cmp(&right.0));
    }
    groups
}

fn group_key(scope: &RuleScope, module_names: &HashMap<PlanNodeId, String>) -> (u8, String) {
    match scope {
        RuleScope::Project => (0, String::new()),
        RuleScope::Role(name) => (1, name.as_str().to_owned()),
        RuleScope::Module(id) => (2, module_label(*id, module_names)),
        RuleScope::Glob(glob) => (3, glob.as_str().to_owned()),
    }
}

fn new_group(scope: &RuleScope, module_names: &HashMap<PlanNodeId, String>) -> Group {
    match scope {
        RuleScope::Project => Group {
            title: "Whole project".into(),
            slug: "project".into(),
            glob: None,
            always_apply: true,
            rules: Vec::new(),
        },
        RuleScope::Role(name) => role_group(name),
        RuleScope::Module(id) => module_group(*id, module_names),
        RuleScope::Glob(glob) => glob_group(glob.as_str()),
    }
}

fn role_group(name: &RoleName) -> Group {
    Group {
        title: format!("Role: {}", name.as_str()),
        slug: format!("role-{}", name.as_str()),
        glob: None,
        always_apply: false,
        rules: Vec::new(),
    }
}

fn module_group(id: PlanNodeId, module_names: &HashMap<PlanNodeId, String>) -> Group {
    let label = module_label(id, module_names);
    let slug = heading_slug(&label).unwrap_or_else(|| "module".into());
    Group {
        title: format!("Module: {label}"),
        slug: format!("module-{slug}"),
        glob: None,
        always_apply: false,
        rules: Vec::new(),
    }
}

fn glob_group(pattern: &str) -> Group {
    let slug = heading_slug(pattern).unwrap_or_else(|| "files".into());
    Group {
        title: format!("Files: `{pattern}`"),
        slug: format!("files-{slug}"),
        glob: Some(pattern.to_owned()),
        always_apply: false,
        rules: Vec::new(),
    }
}

fn module_label(id: PlanNodeId, module_names: &HashMap<PlanNodeId, String>) -> String {
    module_names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| id.to_string())
}

fn markdown_file(path: &str, groups: &[Group]) -> ExportFile {
    let mut content = String::from("# Project rules\n");
    if groups.is_empty() {
        content.push_str(EMPTY_LINE);
        content.push('\n');
        return ExportFile {
            path: path.to_owned(),
            content,
        };
    }
    for group in groups {
        content.push('\n');
        content.push_str("## ");
        content.push_str(&group.title);
        content.push('\n');
        append_rules(&mut content, &group.rules);
    }
    ExportFile {
        path: path.to_owned(),
        content,
    }
}

fn mdc_files(groups: &[Group]) -> Vec<ExportFile> {
    if groups.is_empty() {
        return vec![mdc_file(
            "project",
            &Group {
                title: "Whole project".into(),
                slug: "project".into(),
                glob: None,
                always_apply: true,
                rules: Vec::new(),
            },
        )];
    }
    let mut used = HashSet::new();
    groups
        .iter()
        .map(|group| {
            let slug = unique_slug(&group.slug, &mut used);
            mdc_file(&slug, group)
        })
        .collect()
}

fn mdc_file(slug: &str, group: &Group) -> ExportFile {
    let mut content = String::from("---\n");
    content.push_str("description: ");
    content.push_str(&group.title);
    content.push('\n');
    if let Some(glob) = &group.glob {
        content.push_str("globs: ");
        content.push_str(glob);
        content.push('\n');
    }
    content.push_str("alwaysApply: ");
    content.push_str(if group.always_apply { "true" } else { "false" });
    content.push_str("\n---\n");
    if group.rules.is_empty() {
        content.push_str(EMPTY_LINE);
        content.push('\n');
    } else {
        append_rules(&mut content, &group.rules);
    }
    ExportFile {
        path: format!(".cursor/rules/{slug}.mdc"),
        content,
    }
}

fn append_rules(content: &mut String, rules: &[(String, String)]) {
    for (title, body) in rules {
        content.push_str("- ");
        content.push_str(title);
        content.push('\n');
        if body != title {
            for line in body.lines() {
                content.push_str("  ");
                content.push_str(line);
                content.push('\n');
            }
        }
    }
}

fn unique_slug(base: &str, used: &mut HashSet<String>) -> String {
    if used.insert(base.to_owned()) {
        return base.to_owned();
    }
    let mut suffix = 2_u32;
    loop {
        let candidate = format!("{base}-{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        suffix = suffix.saturating_add(1);
    }
}
