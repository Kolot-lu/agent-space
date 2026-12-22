//! Templates that ship with the app. They are embedded, never stored.

use super::format::TemplateDoc;
use super::types::{Template, TemplateCounts, TemplateOrigin, TemplateSummary};
use crate::{AppError, AppResult};

/// Id prefix of every starter template.
pub const STARTER_PREFIX: &str = "starter-";

const STARTERS: [(&str, &str); 2] = [
    (
        "starter-rust-service",
        include_str!("starters/rust-service.kastemplate"),
    ),
    (
        "starter-nextjs-app",
        include_str!("starters/nextjs-app.kastemplate"),
    ),
];

/// Every starter, in gallery order.
///
/// # Errors
/// [`AppError::Runtime`] when an embedded file does not parse (a build defect).
pub(super) fn all() -> AppResult<Vec<Template>> {
    STARTERS
        .iter()
        .map(|(id, text)| {
            let doc = TemplateDoc::parse(text.as_bytes()).map_err(|err| {
                AppError::Runtime(format!("starter template `{id}` is broken: {err}"))
            })?;
            Ok(Template {
                summary: TemplateSummary {
                    id: (*id).to_owned(),
                    name: doc.name.clone(),
                    description: doc.description.clone(),
                    origin: TemplateOrigin::Starter,
                    imported_at: None,
                    counts: TemplateCounts::of(&doc),
                },
                doc,
            })
        })
        .collect()
}

/// One starter by id, when `id` names one.
pub(super) fn find(id: &str) -> AppResult<Option<Template>> {
    if !id.starts_with(STARTER_PREFIX) {
        return Ok(None);
    }
    Ok(all()?.into_iter().find(|item| item.summary.id == id))
}
