# 0032: Rust UI on Rune

Date: 2026-12-28. Status: accepted (owner, 2026-12-28); cutover applied 2026-12-30.

## Context
The UI is 153 app QML files (47,644 lines) and 184 kit QML files (32,754 lines), with 36 cxx-qt bridge files and 51 C++/header files. QML also holds state machines and flow logic in JavaScript. Memory measurements put most of the live heap in QML bindings, Qt Quick items and compiled QML.

The owner asked for a Rust UI that removes Qt, QML and cxx-qt, keeps full feature parity, the current visual design, the production speed and memory, and the same profiles and desktop integration. This fork supports Arch Linux on Hyprland only (0031).

## Decision

### Stack
- Use Rune as the only UI framework. Do not use GPUI or GTK 4 as fallback.
- Pin Rune as a git dependency at `ac0e23fe09372bc3f444b6d29b3c619dbc103023` with `Cargo.lock`. Do not vendor a Rune copy.
- Update Rune only at phase gates, after the full gate and captures pass. If the pinned revision fails to build or run in Phase 0, try tablenote's revision `22b484a2f18bfcabee83166f44f3e084381db019` and report.
- Build with `default-features = false` and a curated feature set. Wayland only. No X11, web or WASM features, no unused modules. Linux media uses GStreamer at runtime.
- Stay on upstream by default. File issues upstream. A small local patch or fork for a blocking hard-gate bug needs owner approval. If patches grow or remain blocked, report and keep Rune.
- Raise the workspace `rust-version` from 1.89 to what Rune needs. The pinned Rune workspace sets `rust-version = "1.99"`, so the workspace raises to 1.99; update `AGENTS.md` and docs in the same change.

### Crates and ownership
- `crates/app-core` is toolkit-free. It owns session state, view models, commands, events, state machines, settings and async coordination. It has no Rune and no Qt types.
- `crates/app-rune` is the Rune app during migration. Its package and binary are `mailbox-rune`. It owns Rune windows, views, input and platform wiring. At Phase 7 cutover it becomes `crates/app` and binary `mailbox`.
- `crates/app` stays the Qt/QML app until Phase 7. During migration it holds only adapters and the old UI. No new business logic goes there after Phase 2.
- `crates/ui` becomes the Rune kit in Phase 3. The old QML kit moves to `crates/ui-qml` until cutover.
- `crates/tokens` stays the source of design tokens and generates Rust and Rune style data. It keeps QML output until cutover. Audit tests stay the source of truth.
- `crates/render` keeps litehtml and its patches. Qt scene graph code is removed and replaced by a toolkit-neutral layout and draw list for Rune.
- Existing toolkit-free crates (`keymap`, `spell`, `avatars`, `desktop`, `demo`, `core`, `store`, network crates and others) stay toolkit-free. Existing Rust platform modules remain first choice for desktop services.
- Tools and capture drivers move to Rune headless and real-window tools. QML tests and drivers are a requirements checklist, not a one-to-one port.

### Application architecture
- Screens get a view model snapshot from `app-core` and send typed commands. `app-core` returns typed events. Views never call mail, store, network or files directly.
- One direction: command, core work, event, new snapshot, redraw.
- No blocking work on the UI thread. SQLite, network, file IO, theme generation, parsing, HTML layout, PDF render and image decode run on workers or Tokio. Results come back through Rune task or wake APIs.
- Rune views use keyed elements, `region`, `memo`, `virtual_rows` and `Live` values for high-rate scroll and transforms. A scroll frame does not rebuild a whole screen.
- The settings store is toolkit-free and reads and writes the same `settings.conf` INI categories and keys as QtCore `Settings`. Existing profiles need no manual migration.
- The theme engine stays in `crates/tokens` and `crates/desktop`. Rune consumes its palettes. First-frame cache, desktop theme sources and theme files keep their current behavior.
- Generated tokens drive colors, type, spacing, radius, sizes, shadows and motion. Views carry no raw visual values. A lint rejects hard-coded visual values. Component-only values need a named constant and a comment, as 0003 requires.
- Generated icons come from `icons.js`. Bundled Geist and Geist Mono stay bundled. The Settings UI font and text scale choices still work.
- The keymap crate stays the only place a key is written. A lint replaces `qml_literals`. Shortcuts show only in tooltips, menus, command palette and the `?` sheet.
- Accessibility roles, names, descriptions, states and focus order are part of every control. Keyboard-only use and IME in text fields are hard gates.
- Motion uses Rune springs and transitions with the motion tokens. Reduced motion scales durations to zero. Hidden windows stop loops and frame callbacks.
- Mail stays on litehtml with no web view. Mail pages are drawn by the app on Rune (0034).
- Rich text uses Rune `TextEdit` marks, chips and blocks in the composer. Mailbox keeps its own rich text model and HTML serializer for mail parts (0034).

### Migration and profile compatibility
- Keep full feature parity before cutover. Do not drop a feature without a separate owner decision.
- Keep the visual design. No redesign during the rewrite. Separate design work needs its own approved design.
- Keep the same profile paths (`~/.mailbox` or `~/.mailbox-<profile>`), app IDs, profile rules, SQLite store, account files, theme files, keymap, signatures, drafts, outbox and spill files.
- Read and write `settings.conf` compatibly. Add round-trip fixtures written by the old app.
- Add a profile writer lock so old and new binaries never write one profile at the same time.
- Keep `mailbox` as the installed and released binary through Phase 6. Run `mailbox-rune` from the checkout with its own dev profile and a copied store. Add a developer run command from Phase 3. Do not install a desktop entry for `mailbox-rune`.
- Keep the D-Bus name, app ID, desktop entry, URI scheme and launcher socket unchanged at cutover. Keep a working release tarball and git history for rollback.
- At Phase 7, after owner acceptance, delete QML, cxx-qt, Qt C++, QML tests, QML generators and Qt dependencies. Update packaging, local CI, install docs, README, ADRs, `CONTEXT.md` and `AGENTS.md`.

### Why not the other frameworks
- GPUI has open gaps in Linux static text AT-SPI exposure and accessible frame bounds, no rich document model like Rune, and less turnkey headless capture. It is also pre-1.0 with breaking releases.
- GTK 4 would replace a custom GPU UI with native widgets and CSS, require large styling and custom heavy widgets, and has different text and shadow rendering.
- egui is immediate mode with weak native text, IME and accessibility. iced is young for rich text, IME and accessibility. Slint adds a UI language close to the QML problem. Qt Widgets keeps Qt. A custom winit plus wgpu stack needs its own widget, text, IME and accessibility systems.

## Consequences
- Old ADRs stay accurate for the current QML app until Phase 7. New ADRs describe the target and the migration gates.
- `mailbox-rune` is an alpha until its phase gates pass. The installed `mailbox` keeps working.
- Rune build time, disk use and API churn are project risks tracked in Phase 0 and Phase 1.
- No fallback framework is kept ready. A failed Rune gate stops work and returns to the owner with measurements and options.


## Cutover note (2026-12-30)
- The Qt/QML crates (`crates/app`, `crates/ui`, `crates/render`) and all cxx-qt/Qt/WebEngine
  dependencies are removed. Git history keeps the previous implementation and release v0.2.19 is
  the Qt rollback build.
- The workspace keeps the crate names `mailbox-app-core`, `mailbox-ui-rune` and `mailbox-rune`.
  Packaging and installation publish the Rune binary as `mailbox` with the same app ID, profile
  paths, storage formats, D-Bus service and launcher socket.
- PDF export uses the pure Rust writer in `mailbox-app-core::pdf_export`. HTML mail is parsed in
  `mailbox-app-core::html` and drawn by the Rune reader without litehtml C++.
- The side-by-side `mailbox-rune` alpha install and its desktop entry are removed after cutover.
