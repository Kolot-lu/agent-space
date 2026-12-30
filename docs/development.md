# Building and running from source

## Building from source

Requirements: [rustup](https://rustup.rs/) with the stable toolchain
(see `rust-toolchain.toml`).

```bash
cargo build
cargo xtask ci
```

`cargo xtask ci` runs the same checks as continuous integration: formatting,
Clippy, tests, documentation, unused and banned dependencies, and duplicate
code detection.

## Running the app from source

Requires Rust, [nsh](https://nsh.dev), and at least one provider CLI (Claude
Code or Cursor) logged in. From the repo root:

```bash
cargo xtask run
```

Builds `kas` and `fake-acp-agent`, then starts the desktop app (`--release` for
a release build). App data: macOS `~/Library/Application Support/lu.kolot.kas`,
Linux `~/.local/share/kas`, Windows `%APPDATA%\kolot\kas\data`. When the UI is
frozen, `kas panic --yes` stops all agent commands and pauses agents via the
running daemon (same as the Panic button).

`cargo xtask run --isolated` starts a second, development instance next to a
working KAS: its own data in `app/target/kas-isolated`, a file vault for secrets, no
update offers, and ports derived from the checkout path (`KAS_PORT` sets the first
of three).
