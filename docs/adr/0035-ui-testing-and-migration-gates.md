# 0035: UI testing, migration gates and cutover

Date: 2026-12-28. Status: accepted (owner, 2026-12-28). Extends 0032, 0033 and 0034.

## Context
The current UI has 281 app QML tests, 76 UI QML tests and 68 capture drivers. The plan needs proof of visual parity, behavior, accessibility, performance and data safety at every phase. The owner settled phase sign-off in Round 3.

## Decision

### Test layers
1. Core Rust tests stay and grow for `app-core` state machines, commands, events and settings.
2. Rune headless tests use `Runtime::headless_runtime` and scripted input for view state, focus, layout and accessibility tree checks.
3. Critical input flows run in a nested Wayland compositor or Xvfb with real pointer and key paths.
4. Golden captures cover screens, states, dark and light themes, three layouts, reading pane positions, narrow and wide windows, and 1.25x, 1.5x and 1.6x scale.
5. Interaction tests click or key every wired control and check the result. A screen with a kit component handles every signal of that component.
6. Accessibility tests check roles, names, states and focus order through the Rune tree and AT-SPI2. Keyboard-only tests cover every screen.
7. Performance benches port current scenarios: 10,000-row list scroll and jump, window resize, thread open, long HTML mail layout and scroll, calendar drag and resize, theme switch, compose typing, startup, warm show, hide and quit.
8. Memory checks measure process tree PSS for the real window, hidden window and idle.
9. Mail fidelity ports `tools/fidelity` to the Rune renderer and keeps every litehtml patch regression.
10. Untrusted input keeps fuzz-style tests for mail bytes, server JSON, themes, calendar data and queries.

### Golden capture rule
- Token checks, clipping, overlap, focus order and squashed control checks are hard failures.
- Golden PNG diffs use a small tolerance and require review of every changed screen.
- Reviewed Rune rendering differences become new baselines.
- Diffs against old Qt captures are reference material only, not a blocking pixel gate.
- Tests use demo data, example.com addresses and scratch profiles only. No real mail, accounts, passwords or tokens.

### Performance and accessibility gates
- 4.17 ms per frame at 240 Hz.
- Warm reopen in single-digit milliseconds.
- Window hide under 16 ms and normal explicit quit under 100 ms when no work is pending.
- Memory as low as Geary on this machine.
- 100 ms startup theme fallback deadline.
- Native AT-SPI roles, names, states and focus order, keyboard-only use of every screen, and IME support.
- Phase 1 spikes measure list, HTML mail, composer, theme switch, startup, hide, quit, memory, PDF and media lifetime, capture and accessibility before Phase 2.

### Phase gates and sign-off
Report at the end of every phase. Explicit owner approval is required at Phase 1, Phase 3 and Phase 7. Phases 2, 4, 5 and 6 pass technical gates and report results.

| Phase | Gate |
| --- | --- |
| 0 | Baseline captures and numbers exist. Pinned Rune revision builds and passes smoke test. Feature list and replacement versions are recorded. |
| 1 | Rune spikes pass every hard gate. If Rune misses a gate, stop and report the gap and options. Keep Rune. Do not switch to GPUI or GTK 4. The next step is an agreed fix in Rune configuration, a newer revision, a local patch with owner approval or a revised gate with owner approval. |
| 2 | Target areas have no business logic in QML JavaScript. Current gates pass. Settings round trips pass. |
| 3 | Owner can read real mail in the alpha on the demo and a copied profile. List and reader meet frame, memory and startup gates. Both themes and all layouts work for the slice. These are the owner's go-ahead after Phase 1 and before Phase 4 continues. |
| 4 | Owner can write, reply, forward, schedule, retry and undo mail from the new app. Compose and window lifecycle tests pass. No message loss in interrupted-send tests. |
| 5 | Fresh profile reaches Unified Inbox. Existing profile keeps settings and themes. Theme, keymap and settings tests pass. |
| 6 | Calendar holds frame budget with 300 events and drag or resize motion. Booking flows pass on demo service. All states have captures. |
| 7 | Full parity matrix, accessibility, keyboard, IME, offline, slow, error and recovery pass. The Rune binary becomes `mailbox` with same app ID, D-Bus name, profile paths and desktop entries. Owner approves cutover and old UI deletion. `local-ci check` builds, installs and passes. Installed binary works on Hyprland. Rollback release recorded. |

### Migration policy
- Before Phase 3, QML work continues as usual.
- After the new UI alpha starts in Phase 3, the old QML app gets bug fixes only. New features go to the new UI.
- QML tests are a requirements checklist. They are not ported one to one.
- Keep `mailbox` installed and released through Phase 6. `mailbox-rune` runs from the checkout with its own dev profile and copied store.
- At Phase 7, after owner acceptance, delete QML, cxx-qt, Qt C++, QML tests, QML generators and Qt dependencies. Update packaging, local CI, install docs, README, ADRs, `CONTEXT.md` and `AGENTS.md`.

## Consequences
- The verification harness is part of each slice, not a final task.
- A failed hard gate stops the phase and goes to the owner with measured numbers and options.
- The last release tarball and git history stay as rollback until the owner retires them.
