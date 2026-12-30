# Rune app: build, checks and kit

The installed Mailbox app is the Rune app in `crates/app-rune` (package `mailbox-rune`). The
release binary is packaged and installed as `mailbox`, with the app ID `email.mailbox.Mailbox`
and the existing profile paths and storage formats. `mailbox-rune` is also the binary name for
development builds.

## Build and run

```sh
cargo check -p mailbox-rune
cargo test -p mailbox-rune
cargo test -p mailbox-ui-rune
cargo build -p mailbox-rune
target/debug/mailbox-rune --demo
```

`--demo` uses in-memory demo data and never opens the profile store. A windowed run without
`--demo` opens the real profile store and settings through the profile lock.

Rune is pinned to a git revision in the workspace `Cargo.toml`. Keep the feature set Wayland-only
(no X11, web or WASM). Copy release profile settings into the app manifest because Cargo ignores
profiles from git dependencies.

## Headless captures and checks

The tooling flags come from Rune's headless runtime (`--snap`, `--tree`, `--script`, `--settle`).
Every automated run must use a private home and no session bus. The historical Phase 3 harness
lives under `.scratch/ui-rust-rewrite/phase3/run_checks.py` when that local scratch directory
exists.

A capture example:

```sh
target/debug/mailbox-rune --demo --scene dark --snap /tmp/opencode/dark.png --tree /tmp/opencode/tree.json --settle
```

## Kit and screens

- `crates/ui-rune` owns the token-driven kit. Load colors, spacing, radii, type and motion from
  `mailbox-tokens` and `crates/tokens/data/`; do not hard-code raw colors or geometry in screens.
- `crates/app-rune` owns screen state and views. Business rules stay in `mailbox-app-core`; screens
  call those functions and keep only view, focus, timer and localized copy glue.
- Every interactive control needs a stable `.key(...)`, accessible role/label and keyboard focus.
  Keep `--tree` warnings empty; overflow warnings fail visual checks.
- Scenes are registered in `state::SCENES` and make deterministic states for captures.
- Shared windows (compose pop-out, reader, signature editor) use the app's shared-window routing
  and close cleanup, not separate app instances.

## Verification

- Run `cargo test -p mailbox-rune` and `cargo test -p mailbox-app-core --lib` for changed logic.
- Run `local-ci check` for packaging or installation changes.
- For visual changes, check the rendered window on the hidden virtual desktop and compare both
  dark and light themes.
