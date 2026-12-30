# Mailbox: instructions for OpenCode and every agent

Every agent reads this file at the start. A rule that matters to more than one task goes here; a lesson about one area goes in that area's file in `docs/agents/`. Write each rule once, without history notes.

## Fork scope
- This is my personal home fork of Mailbox, maintained for my Arch Linux + Hyprland machine and workflow. Work only for that workflow: Arch Linux packages, Hyprland on Wayland, the systemd user session and this checkout. Do not add support for other distributions, desktops or operating systems.
- Upstream material is for reading and attribution only. Do not add upstream community links, chat invites, discussion forums, website links or redirects to this repository, the app or its docs.

## Name and slogan
- The product is **Mailbox**. Write "Mailbox" in sentences; lowercase `mailbox` is the logo only. App ID `email.mailbox.Mailbox`.
- Only these external names keep the old name: the D1 database `hushbox-booking`, the site repo `daedlock/hushbox-site` and the git history. Do not add the old name anywhere else.
- The only slogan: "Hyper fast email client for the modern human, written in Rust." Use these words, unchanged, wherever a tagline goes. The platform (Arch Linux on Hyprland) goes in a separate line.

## Communication
- Write to the owner in ASD-STE100 Simplified Technical English. Docs and ADRs use it too.
- Never do a destructive action without the owner's approval: deleting files or published artifact files, any git operation that loses work. Exception: `tools/disk_clean.py --apply` (see **Disk**).
- Ask the owner questions directly in the chat thread. Ask only for a decision that is the owner's: a new screen or component, a contract change, a real trade-off.
- Never rewrite or reset git history.

## The repo
- `origin` is the private Gitea home repo `centira/mailbox` and the normal push target. `github` points to the public release repo `ya-hitho/mailbox`. `upstream` (`daedlock/hyperbox`) is for reading only.
- Never commit personal data (the owner's addresses, real mail, screenshots of real accounts) or secrets. Keys go in the gitignored `.env` (`.env.example`) or in the build environment.
- The repo holds code and what stays true with it: ADRs, `CONTEXT.md`, install and release docs, these agent docs. Put task notes in the task description or commit message, not in new files.

## Do a task
Work in the current checkout. Create a branch or worktree only when the owner asks for one. If you need a warm worktree slot, run `python3 tools/slot.py claim <branch>` and work in the printed path.

1. **Start**: read `README.md` (repo map), `CONTEXT.md` (glossary), the ADRs in `docs/adr/` that the task touches (follow them, or stop and report why one is wrong), and the `docs/agents/` file of each area you touch.
2. **Work** with the commands in **Build and test**.
3. **Test the feature**: drive the real feature in the running app (`target/debug/mailbox-rune`, with `--demo` for deterministic data) or with the real tools it uses, in the states you touched. Run `local-ci check` when Rust, packaging or installation changes.
4. **Commit and push**: make one commit for each logical change with only that change's files. Push `main` to `origin` when the work is complete. The pre-push hook runs `local-ci check`; the git-workflow post-push step runs `local-ci ship`, which builds, installs and releases.
5. **Clean up**: run `python3 tools/disk_clean.py --apply` when `df -h /home` is low or after a release, and delete your own scratch files.
6. **Report**: the commit hashes, what changed, the checks that ran, what you saw in the app, and each open question. A follow-up request after the task is new work.

## Product and design flow
- New UI (a screen, a pane, a component variant) needs an approved design from the owner before you build it. Read the local design sources first: `crates/ui-rune/README.md`, `crates/tokens/data/`, `crates/app-rune/src/`, and the matching Rune screen. No agreed design: stop and ask.
- A feature that needs a spec (who, goal, steps, states: empty, error, offline, slow) gets it in the task description or commit message.
- The design council runs only when the owner asks for it, for **at most 3 rounds**. Then show the owner the renders, the scores and the open points, and let the owner decide, also when a score is below the goal. More rounds, or a new count after the owner changes the design, need the owner's word. From round 2, render only the states that changed.

## Build and test
- **Machine limits**: at most 2 cargo-heavy agents at once on the machine. The gate runs cargo with low priority.
- **Slots** are optional worktrees that keep a warm `target/`. `tools/slot.py list` shows them.
- The build uses plain `cargo`; no sccache wrapper is configured.
- `cargo check -p mailbox-rune`: type-checks the Rune app. Search for every call site before the first check.
- `cargo check -p mailbox-app-core` or `cargo test -p mailbox-app-core --lib`: toolkit-free core.
- `cargo test -p mailbox-rune`: Rune app state and view tests.
- `cargo test -p mailbox-ui-rune`: kit tests.
- `cargo test -p mailbox-tokens audit`: color audit tests.
- Build the Rune app: `cargo build -p mailbox-rune` or `MAILBOX_PROFILE=Rune cargo build -p mailbox-rune --release`.
- `local-ci check` runs the configured checks, including the release build and local install.
- A test that passes only on its retry is FLAKY: fix it, or name it in the report.
- Bench and visual-regression runs happen when the owner asks. Compare a bench run with `docs/bench/README.md`; a new baseline updates it in the same change.
- **Waiting**: run a long step in the background with a time limit, never in a `sleep` loop. After 15 minutes, check that it still makes progress (the process uses CPU, the log grows). If it does not, stop your own step and find the cause.
- Any build, test or CI step that takes more than one minute is a problem: report it to the owner.
- **Dev profile**: a debug build is the `Devel` profile (app ID `email.mailbox.Mailbox.Devel`, its own data, settings and secret store). Code that names the app ID, a data, config or cache folder, or a secret store name uses `mailbox_core::profile`, never a literal.
- Test copies of the app run only with the demo or a scratch home. Never run one on the production profile; manual checks use a gitignored copy under `/tmp/opencode`.

## Disk
Run `python3 tools/disk_clean.py --apply` without asking at session start, after each merge, before you start builders, and when `df -h /home` shows less than 100 GB free. It never touches the main checkout, a busy worktree, uncommitted work or unmerged commits (run it without `--apply` to see the plan). Delete your own scratch files when you finish. Report what was freed.

## Design
The design sources live in the repo:
- Tokens and icons: `crates/tokens/data/` (`tokens.json`, `icons.js`).
- Components and screen parts: `crates/ui-rune/`; screens live in `crates/app-rune/src/`.
- Brand files and logo rules: `docs/brand/README.md` and `crates/desktop/data/icons/`.
- UI lessons: `docs/agents/rune.md`.

- **The design system is the source of truth.** Before you build or change UI, read the matching existing screen or component and its tokens. Build every state and theme the owner approved. A difference between the implemented screen and the approved design is a UI bug.
- **Tokens and icons** that the code builds from are copies in `crates/tokens/data/` (`tokens.json`, `icons.js`). A design change updates them in the same change. The color rules are the `audit` tests: `cargo test -p mailbox-tokens audit`.
- The upstream landing page is the separate repo `daedlock/hushbox-site`.

### Design rules
- Look: Vercel/Geist monochrome, polished like Linear, dark-first, one electric-indigo accent. Radii 4/6/8/12/16. Accounts show a colored dot.
- Color: author every color in OKLCH, never rgba or hex in tokens. Text is AAA (7:1) on every surface. System theme: the palette comes from the desktop accent (docs/adr/0005).
- Design every state: hover, pressed, focus, selected, disabled, loading, empty, error. Capture every screen you touched, in both themes.
- Keyboard: full support, but no "keyboard-first" look. Shortcuts show only in tooltips, menus, the palette and the `?` sheet.
- Copy: glossary words are lowercase (account, thread, folder, draft), except proper names (Unified Inbox, Outbox). No contractions. "Mailbox" is the subject when the app did or could not do something, never "we"; the provider by name when it did something ("Gmail asked Mailbox to wait."); "you" only for the person's own state or step. A toast is one short sentence with no final period; an error says what happened, then the next step. No em dashes.

## Engineering rules
- Rust app on the Rune UI toolkit, Cargo only. `mailbox-app-core` is toolkit-free. tokio + rusqlite (FTS5). New accounts use IMAP and SMTP; the Gmail API serves existing accounts. Edition 2024, rust-version 1.99. GPL-3.0-or-later.
- Clean, modular, reusable code. No dead code, no speculative options, comments only where they say why.
- **Contracts** (`crates/core/src/contract/`, docs/adr/0006) change only with the owner's approval. If one is wrong, stop and report; never work around it. A contract value that can mean two things is a bug: ask the owner to split it.
- **GPU and frame rate**: everything renders through Rune's GPU renderer; every frame fits the display refresh (240 Hz on the dev machine: 4.17 ms). docs/adr/0004, 0032, 0034.
- **No blocking work on the GUI thread** (D-Bus, files, network, SQLite): use `Service::spawn` or a thread and send the result back to state.
- **Platform code lives in platform modules**: this fork is Arch Linux on Hyprland only. A `target_os` cfg is written only in `crates/app-rune/src/platform/`, `crates/desktop/src/lib.rs` or `crates/desktop/src/notifications.rs`. The lint test `crates/app-rune/tests/platform_cfg.rs` enforces the module boundary.
- **Docs stay local**: `python3 scripts/check-docs.py` checks every repository file for the retired upstream domains and checks active docs for removed community links and redirects.
- **Keys come from the keymap** (docs/adr/0029): never write a key in the app views. A shortcut is a keymap action; a new key is a new action in `crates/keymap/src/actions.rs`. Key handling goes through the live keymap dispatch and scope.
- **No real accounts, passwords, tokens or mail** in code, tests or tool runs. Tests use fakes and example.com addresses.
- **Done means verified**: the checks ran, and you saw the result in the running app when the change is visual. A check that did not run is not ticked.

### Builder self-check
Reviews found each of these once.
- Every failure maps to the contract kind that says what the app does (`Auth`, `Offline`, `Server` retry, `Rejected` never retry, `CursorExpired` full sync). A retried permanent error is a bug. Batches stop at the first error.
- Untrusted input (mail bytes, server JSON, user queries) never panics and never reaches SQL, headers or FTS syntax unescaped. A fuzz-style test exists.
- Network clients: rustls only, no redirects to other hosts, no URLs, tokens or ids in error text. Every client has a rate limiter; check the provider's current quota page first (`crates/gmail/src/quota.rs`).
- Mail heuristics get tests for both sides: real personal mail is not caught (list posts rewritten for DMARC, Proton headers), real machine mail is.
- Code that deletes or moves mail gets a test of its worst interrupted case: cut off mid-way, offline, restarted, with an old cursor.
- Each new test can fail: break the code once and see it fail. Undo the break with the reverse edit, never `git checkout -- <file>`.
- A screen that uses a kit component handles each of its signals, and a view test checks each control the screen wires and its result.

## Lessons
Read the file for each area you touch before you start. When you learn a lesson that will save another agent time, add it to the right file in your change (short: the rule, then the reason).

| File | Area |
| --- | --- |
| `docs/agents/rune.md` | Rune app build, headless checks, kit and screens |
| `docs/agents/app-lifecycle.md` | Start, quit, D-Bus, launcher socket, tray and desktop identity |
| `docs/agents/mail-rendering.md` | Mail pages, reader, PDF and composer |
| `docs/agents/memory.md` | Measuring memory and performance |
