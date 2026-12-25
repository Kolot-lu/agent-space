//! Shared rule-file fixtures for import tests.

pub(crate) const SAMPLE: &str = "\
# Project instruction file

Intro paragraph that is long enough to become a candidate rule.

## Git workflow

- Squash merges only. Rebase onto main before opening a review.
  Keep the subject line under seventy characters.
  - Nested note stays inside the parent item body.
  ```
  git merge --squash topic
  ```
- tiny
* Star marker lists a rule with enough words here.
+ Plus marker lists another rule with enough words.
1. Numbered marker lists a rule with enough words.
2) Alternate numbered marker also lists a rule here.

A second paragraph outside any list with enough words.

| col | skip |
| --- | --- |
| a | b |

<!-- this HTML comment is skipped entirely -->

@docs/extra.md

```
fn skipped_top_level() {}
```

## Code

Short.

### Tests

- Always run the crate tests before opening a review.
";

/// Cursor rule with a review checklist, a lead-in, temp links and one-word fragments.
pub(crate) const CHECKLIST_MDC: &str = "\
---
description: API review
globs: src/**/*.ts
alwaysApply: false
---
# API review

## Review checklist

- [ ] PII minimized in responses
- [x] Errors logged with request id

## Error handling

Return typed errors from every handler.
Do this instead:
- wrap failures in `ApiError` with a stable code
- [Old notes](../tmp/abc/notes.md)

## Module layout

Each src/modules/<name>/ must follow:
- index.ts exports the public surface only
- tests live next to the code they cover

## Art

Art

## Further reading

- [Guide](https://example.com/guide)
- <https://example.com/more>
";
