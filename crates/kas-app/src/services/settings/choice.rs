//! Maps a requested [`ModelChoice`] onto one catalog entry (exact id or unambiguous alias).

use crate::ports::ModelOption;
use kas_domain::ModelChoice;

/// Most model ids named in one "ambiguous" or "did you mean" message.
const MAX_LISTED: usize = 5;

/// Resolves `choice` against `models` and returns the canonical choice to store.
///
/// Model: the exact id, else the one entry whose id without its `[...]` options matches
/// case-insensitively (`auto` means `default`). When several option variants match, an effort
/// narrows them to the variants that list it.
///
/// Effort: kept when the model lists it, dropped when the model lists no efforts (it could not
/// change anything), rejected when the model lists other efforts.
pub(super) fn resolve_choice(
    models: &[ModelOption],
    choice: &ModelChoice,
) -> Result<ModelChoice, String> {
    let model = find_model(models, choice)?;
    let reasoning_effort = match &choice.reasoning_effort {
        Some(_) if model.reasoning_efforts.is_empty() => None,
        Some(effort) if !model.reasoning_efforts.contains(effort) => {
            let allowed = model
                .reasoning_efforts
                .iter()
                .map(kas_domain::ReasoningEffort::as_str)
                .collect::<Vec<_>>()
                .join(", ");
            return Err(format!(
                "unsupported reasoning effort `{effort}` for model `{}`; allowed: {allowed}",
                model.id
            ));
        }
        other => other.clone(),
    };
    Ok(ModelChoice {
        provider: choice.provider.clone(),
        model: model.id.clone(),
        reasoning_effort,
    })
}

fn find_model<'a>(
    models: &'a [ModelOption],
    choice: &ModelChoice,
) -> Result<&'a ModelOption, String> {
    if let Some(exact) = models.iter().find(|option| option.id == choice.model) {
        return Ok(exact);
    }
    let wanted = choice.model.as_str();
    let matches: Vec<&ModelOption> = models
        .iter()
        .filter(|option| is_alias_of(option, wanted))
        .collect();
    let narrowed: Vec<&ModelOption> = match &choice.reasoning_effort {
        Some(effort) if matches.len() > 1 => matches
            .iter()
            .copied()
            .filter(|option| option.reasoning_efforts.contains(effort))
            .collect(),
        _ => Vec::new(),
    };
    let candidates = if narrowed.is_empty() {
        matches
    } else {
        narrowed
    };
    let provider = choice.provider.as_str();
    match candidates.as_slice() {
        [one] => Ok(one),
        [] => Err(unknown_model_message(wanted, provider, models)),
        many => Err(format!(
            "model `{wanted}` matches several `{provider}` models: {}; pass one exact id",
            quoted_ids(many.iter().map(|option| option.id.as_str()))
        )),
    }
}

/// Whether `wanted` names `option` by its id without `[...]` options.
fn is_alias_of(option: &ModelOption, wanted: &str) -> bool {
    let wanted = if wanted.eq_ignore_ascii_case("auto") {
        "default"
    } else {
        wanted
    };
    let id = option.id.as_str();
    let base = id.split_once('[').map_or(id, |(base, _)| base);
    base.eq_ignore_ascii_case(wanted)
}

/// Builds the unknown-model validation message, optionally suggesting catalog ids.
fn unknown_model_message(model: &str, provider: &str, models: &[ModelOption]) -> String {
    let base = format!("unknown model `{model}` for provider `{provider}`");
    let needle = model.to_ascii_lowercase();
    let mut suggestions = models
        .iter()
        .map(|option| option.id.as_str())
        .filter(|id| id.to_ascii_lowercase().starts_with(&needle))
        .peekable();
    if suggestions.peek().is_none() {
        return base;
    }
    format!("{base}; did you mean {}?", quoted_ids(suggestions))
}

fn quoted_ids<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    ids.take(MAX_LISTED)
        .map(|id| format!("`{id}`"))
        .collect::<Vec<_>>()
        .join(", ")
}
