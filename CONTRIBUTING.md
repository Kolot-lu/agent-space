# Contributing to Kolot Agent Space

Thanks for your interest. The project is early; small, focused pull
requests are easiest to review.

## Prerequisites

- **Rust** (stable via [rustup](https://rustup.rs/); see
  `rust-toolchain.toml`)
- Optional: [`just`](https://github.com/casey/just)
- Recommended Cargo tools:
  [`cargo-machete`](https://github.com/bnjbvr/cargo-machete),
  [`cargo-deny`](https://github.com/EmbarkStudios/cargo-deny),
  [`cargo-nextest`](https://nexte.st/)
- [`jscpd`](https://github.com/kucherenko/jscpd) for copy-paste detection
- `nsh` (Native Shell) when working on the UI under `app/`

## Before every pull request

Run the full local suite and keep it green:

```bash
cargo xtask ci
```

## Commits and PRs

- Use [Conventional Commits](https://www.conventionalcommits.org/) with
  crate scopes, for example
  `feat(kas-store): add migration for agent sessions`.
- One logical change per PR.
- Include tests for behaviour you add or fix. **Do not call real LLMs in
  tests** — use the scripted fake agent and recorded fixtures.

## Branches and releases

- `main` is protected. Changes reach it only through a pull request, after CI
  passes on Linux, macOS and Windows. Nobody pushes to `main` directly or
  force-pushes, and the history stays linear.
- Work happens on short-lived branches from `main`, such as `feat/…`, `fix/…`
  or `docs/…`. A branch is deleted when its pull request is merged.
- Maintainers may group several reviewed changes into one pull request, one
  commit per change, merged with "Rebase and merge". A pull request with a
  single change is merged with "Squash and merge".
- A release is a `vX.Y.Z` tag on `main`, and each one needs its section in
  [CHANGELOG.md](CHANGELOG.md). People install from
  [GitHub Releases](https://github.com/Kolot-lu/agent-space/releases), so
  `main` can be ahead of the latest release.
- When an older release needs a fix and `main` already holds new features, the
  fix goes to a `release/X.Y` branch made from that release's tag.

## Code style (short)

- Library errors use `thiserror`; prefer `anyhow` only in the daemon
  binary.
- No `unwrap()` / `expect()` outside tests and binary setup.
- Document public items with rustdoc comments.
- Prefer small modules with a single responsibility.
- Dependency direction (inward): domain ← application ← adapters ←
  server ← daemon. Domain stays pure; adapters implement ports defined
  in the application layer; the server and daemon wire everything
  together.

## Licensing of contributions

By submitting a pull request, you agree that your contribution is licensed
under the [Apache License 2.0](LICENSE), as described in its section 5, and
that you have the right to submit it. Copyright in Kolot Agent Space is held by
Anton Kolot and the contributors; see [NOTICE](NOTICE).

Contributing code does not give rights to the project's name or logo; see
[TRADEMARKS.md](TRADEMARKS.md).

## Bugs and features

- **Bugs:** open an issue with the Bug report form. Include OS, steps to
  reproduce, and expected vs actual behaviour.
- **Features:** use the Feature request form and describe the problem
  before the proposed solution.
- **Security:** do not file a public issue — see [SECURITY.md](SECURITY.md).

By participating, you agree to follow the
[Code of Conduct](CODE_OF_CONDUCT.md).
