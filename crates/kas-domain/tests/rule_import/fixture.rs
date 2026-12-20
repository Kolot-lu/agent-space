//! Shared AGENTS.md-like fixture for import tests.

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
