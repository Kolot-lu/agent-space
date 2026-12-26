//! Walks classified lines and builds the [`ParsedPlan`].

use super::hints::{Ctx, ParseHints};
use super::line::{Check, Line, classify, is_fence};
use super::refs::{Refs, parse_refs};
use super::status::{ImportStatus, marker};
use super::text::{TEXT_CAP, append, clean_md, cut_chars, phase_of, split_title};
use super::{
    ImportNode, ImportPhase, ImportTask, MAX_IMPORT_FILE_BYTES, MAX_IMPORT_NODES, MAX_IMPORT_TASKS,
    ParsedPlan,
};
use crate::plan::{PlanNodeKind, SourceRef};

const TASK_WORDS: [&str; 6] = ["task", "todo", "steps", "work", "задач", "шаг"];

struct Frame {
    level: u8,
    node: Option<usize>,
    phase: Option<u32>,
    status: Option<ImportStatus>,
    ignored: bool,
}

struct FileState<'a> {
    path: &'a str,
    ctx: &'a Ctx<'a>,
    stack: Vec<Frame>,
    area: Option<usize>,
    last_task: Option<(usize, usize)>,
}

/// Parses `(repo-relative path, text)` pairs into one plan. Never fails: problems become warnings.
#[must_use]
pub fn parse_plan(files: &[(String, String)]) -> ParsedPlan {
    parse_plan_with(files, &ParseHints::default())
}

/// Like [`parse_plan`], steered by `hints`.
#[must_use]
pub fn parse_plan_with(files: &[(String, String)], hints: &ParseHints) -> ParsedPlan {
    let ctx = Ctx::new(hints);
    let mut plan = ParsedPlan::default();
    for (path, text) in files {
        if ctx.ignores_file(path) {
            plan.warnings.push(format!("{path}: ignored by hint"));
            continue;
        }
        if text.len() > MAX_IMPORT_FILE_BYTES {
            plan.warnings
                .push(format!("{path}: larger than 1 MiB, skipped"));
            continue;
        }
        parse_file(&mut plan, &ctx, path, text);
    }
    plan
}

fn task_like_sections(lines: &[(u32, Line<'_>)]) -> Vec<bool> {
    let mut out = vec![false];
    for (_, line) in lines {
        match line {
            Line::Heading { text, .. } => {
                let lower = text.to_lowercase();
                out.push(TASK_WORDS.iter().any(|w| lower.contains(w)));
            }
            Line::Item { check: Some(_), .. } => {
                if let Some(last) = out.last_mut() {
                    *last = true;
                }
            }
            _ => {}
        }
    }
    out
}

fn parse_file(plan: &mut ParsedPlan, ctx: &Ctx<'_>, path: &str, text: &str) {
    let mut fenced = false;
    let mut lines = Vec::new();
    for (i, raw) in text.lines().enumerate() {
        if is_fence(raw) {
            fenced = !fenced;
        } else if !fenced {
            lines.push((u32::try_from(i + 1).unwrap_or(u32::MAX), classify(raw)));
        }
    }
    let task_like = task_like_sections(&lines);
    let mut state = FileState {
        path,
        ctx,
        stack: Vec::new(),
        area: None,
        last_task: None,
    };
    let mut section = 0;
    for (no, line) in &lines {
        match line {
            Line::Heading { level, text } => {
                section += 1;
                heading(plan, &mut state, *level, text, *no);
            }
            Line::Item {
                indent,
                check,
                text,
            } => {
                item(
                    plan,
                    &mut state,
                    task_like[section],
                    (*indent, *check, text),
                    *no,
                );
            }
            Line::Text { indent, text } => prose(plan, &mut state, *indent, text),
            Line::Blank => {}
        }
    }
}

fn source(state: &FileState<'_>, line: u32) -> SourceRef {
    SourceRef {
        file: state.path.to_owned(),
        line,
    }
}

fn add_node(
    plan: &mut ParsedPlan,
    state: &FileState<'_>,
    node: (Option<usize>, PlanNodeKind, String, u32),
) -> Option<usize> {
    if plan.nodes.len() >= MAX_IMPORT_NODES {
        if !plan.warnings.iter().any(|w| w.starts_with("node limit")) {
            plan.warnings.push(format!(
                "node limit {MAX_IMPORT_NODES} reached, the rest is dropped"
            ));
        }
        return None;
    }
    plan.nodes.push(ImportNode {
        parent: node.0,
        kind: node.1,
        title: node.2,
        description: String::new(),
        source: source(state, node.3),
        paths: Vec::new(),
    });
    Some(plan.nodes.len() - 1)
}

fn file_area(plan: &mut ParsedPlan, state: &mut FileState<'_>) -> Option<usize> {
    if state.area.is_none() {
        let stem = state.path.rsplit('/').next().unwrap_or(state.path);
        let title = stem.rsplit_once('.').map_or(stem, |(s, _)| s).to_owned();
        state.area = add_node(plan, state, (None, PlanNodeKind::Area, title, 1));
    }
    state.area
}

fn current_node(plan: &mut ParsedPlan, state: &mut FileState<'_>) -> Option<usize> {
    let found = state.stack.iter().rev().find_map(|f| f.node);
    found.or_else(|| file_area(plan, state))
}

fn heading(plan: &mut ParsedPlan, state: &mut FileState<'_>, level: u8, text: &str, no: u32) {
    state.last_task = None;
    while state.stack.last().is_some_and(|f| f.level >= level) {
        state.stack.pop();
    }
    if state.ctx.ignores_section(text) {
        state.stack.push(Frame {
            level,
            node: None,
            phase: None,
            status: None,
            ignored: true,
        });
        return;
    }
    let extra = state.ctx.extra();
    let status = marker(text, extra);
    if let Some((number, name)) = phase_for(plan, state, level, text) {
        if !plan.phases.iter().any(|p| p.number == number) {
            plan.phases.push(ImportPhase {
                number,
                name,
                source: source(state, no),
            });
        }
        state.stack.push(Frame {
            level,
            node: None,
            phase: Some(number),
            status,
            ignored: false,
        });
        return;
    }
    let (title, rest) = split_title(text, extra);
    if title.is_empty() {
        plan.unmapped += 1;
        return;
    }
    let parent = state.stack.iter().rev().find_map(|f| f.node);
    let hints = state.ctx.hints;
    let top = hints.area_level.map_or(level == 1, |l| l == level);
    let (parent, kind) = if top {
        (None, PlanNodeKind::Area)
    } else {
        let parent = parent.or_else(|| file_area(plan, state));
        let under = parent.map(|p| plan.nodes[p].kind);
        let module = under == Some(PlanNodeKind::Area)
            || (hints.module_level == Some(level) && under != Some(PlanNodeKind::Feature));
        (
            parent,
            if module {
                PlanNodeKind::Module
            } else {
                PlanNodeKind::Feature
            },
        )
    };
    let node = add_node(plan, state, (parent, kind, title, no));
    if let Some(idx) = node {
        plan.nodes[idx].description = cut_chars(&rest, TEXT_CAP);
        plan.nodes[idx].paths = parse_refs(text).paths;
        if top && state.area.is_none() {
            state.area = Some(idx);
        }
    }
    state.stack.push(Frame {
        level,
        node,
        phase: None,
        status,
        ignored: false,
    });
}

fn phase_for(
    plan: &ParsedPlan,
    state: &FileState<'_>,
    level: u8,
    text: &str,
) -> Option<(u32, String)> {
    let extra = state.ctx.extra();
    if let Some(found) = phase_of(text, extra) {
        return Some(found);
    }
    if !state.ctx.is_phase_heading(level, text) {
        return None;
    }
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    let ordinal = u32::try_from(plan.phases.len() + 1).unwrap_or(u32::MAX);
    let number = digits.parse().unwrap_or(ordinal);
    let (name, _) = split_title(text, extra);
    Some((
        number,
        if name.is_empty() {
            format!("Phase {number}")
        } else {
            cut_chars(&name, 80)
        },
    ))
}

/// Appends an indented continuation line to the task above it; false when there is none.
fn continue_task(plan: &mut ParsedPlan, state: &FileState<'_>, indent: usize, text: &str) -> bool {
    let Some((task, task_indent)) = state.last_task else {
        return false;
    };
    if indent <= task_indent {
        return false;
    }
    append(&mut plan.tasks[task].spec, text);
    merge_refs(&mut plan.tasks[task], parse_refs(text));
    true
}

fn prose(plan: &mut ParsedPlan, state: &mut FileState<'_>, indent: usize, text: &str) {
    if state.stack.iter().any(|f| f.ignored) {
        return;
    }
    if continue_task(plan, state, indent, text) {
        return;
    }
    state.last_task = None;
    if let Some(node) = state.stack.iter().rev().find_map(|f| f.node) {
        append(&mut plan.nodes[node].description, text);
    }
}

fn merge_refs(task: &mut ImportTask, refs: Refs) {
    let mut mine = Refs {
        paths: std::mem::take(&mut task.paths),
        symbols: std::mem::take(&mut task.symbols),
        keys: std::mem::take(&mut task.keys),
    };
    mine.merge(refs);
    task.paths = mine.paths;
    task.symbols = mine.symbols;
    task.keys = mine.keys;
}

fn item(
    plan: &mut ParsedPlan,
    state: &mut FileState<'_>,
    task_section: bool,
    (indent, check, text): (usize, Option<Check>, &str),
    no: u32,
) {
    if state.stack.iter().any(|f| f.ignored) {
        return;
    }
    if check.is_none() && continue_task(plan, state, indent, text) {
        return;
    }
    if check.is_none() && !task_section {
        state.last_task = None;
        if let Some(node) = state.stack.iter().rev().find_map(|f| f.node) {
            append(
                &mut plan.nodes[node].description,
                &format!("- {}", clean_md(text)),
            );
        }
        return;
    }
    if plan.tasks.len() >= MAX_IMPORT_TASKS {
        if !plan.warnings.iter().any(|w| w.starts_with("task limit")) {
            plan.warnings.push(format!(
                "task limit {MAX_IMPORT_TASKS} reached, the rest is dropped"
            ));
        }
        return;
    }
    let extra = state.ctx.extra();
    let (title, rest) = split_title(text, extra);
    if title.is_empty() {
        plan.unmapped += 1;
        return;
    }
    let explicit = match check {
        Some(Check::Done) => Some(ImportStatus::Done),
        Some(Check::Doing) => Some(ImportStatus::InProgress),
        Some(Check::Todo) => Some(ImportStatus::Todo),
        None => marker(text, extra),
    };
    let inherited = state
        .stack
        .iter()
        .rev()
        .find_map(|f| f.status)
        .filter(|s| *s == ImportStatus::Done);
    let node = current_node(plan, state);
    let refs = parse_refs(text);
    plan.tasks.push(ImportTask {
        title,
        spec: cut_chars(&rest, TEXT_CAP),
        status: explicit.or(inherited).unwrap_or(ImportStatus::Todo),
        implied: explicit.is_none(),
        node,
        phase: state.stack.iter().rev().find_map(|f| f.phase),
        source: source(state, no),
        paths: refs.paths,
        symbols: refs.symbols,
        keys: refs.keys,
    });
    state.last_task = Some((plan.tasks.len() - 1, indent));
}
