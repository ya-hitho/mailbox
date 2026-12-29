# Rune UI alpha (Phases 3 to 6)

The Rune app is a separate development binary, `mailbox-rune`, in `crates/app-rune`. The installed
`mailbox` binary stays Qt/QML until the owner approves Phase 7 cutover. Do not install, release or
package `mailbox-rune`, and do not delete QML or Qt code before that approval.

## Build and run

```sh
cargo check -p mailbox-rune
cargo test -p mailbox-rune
cargo test -p mailbox-ui-rune
cargo build -p mailbox-rune
target/debug/mailbox-rune --demo
```

`--demo` uses in-memory demo data and never opens the profile store. A windowed run without
`--demo` reads the existing `SettingsStore` appearance keys through the profile lock; headless
captures are also read-only.

Rune is pinned to a git revision in the workspace `Cargo.toml`. Keep the feature set Wayland-only
(no X11, web or WASM). Copy release profile settings into the app manifest because Cargo ignores
profiles from git dependencies.

## Headless captures and checks

The tooling flags come from Rune's headless runtime (`--snap`, `--tree`, `--script`, `--settle`).
Use the Phase 3 harness so every run has a private home and no session bus:

```sh
python3 .scratch/ui-rust-rewrite/phase3/run_checks.py
```

It writes PNGs, element/accessibility trees, logs and `summary.json` under
`.scratch/ui-rust-rewrite/phase3/output/`. Scenes include `dark`, `light`, `classic`, `islands`,
`inverted`, `loading`, `empty`, `error`, `settings`, `calendar`, `bookings`, `compose`, `palette`,
`shortcuts`, `accounts`, `add-account`, `themes`, `attachment`, `booking-flow` and more.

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
  Keep `--tree` warnings empty; overflow warnings fail the harness.
- Scenes are registered in `state::SCENES` and make deterministic states for captures.

## Current gaps

The Rune app is an alpha slice. Real mail store/sync/send, rich text and IME, secondary windows,
drag/resize calendar editing, full keymap dispatch, packaging, D-Bus/service installation and
performance measurement on a real display are not done. See
`.scratch/ui-rust-rewrite/phase3-6-status.md` for the current inventory and gaps.
