# Checks and local CI

This fork uses `local-ci` on the build machine. There are no GitHub Actions workflows.

## Commands

```sh
local-ci plan    # show resolved stages and deploy target
local-ci check   # run checks, build and local install
local-ci ship    # checks, build, install, release and smoke
bun run ci       # local-ci check
bun run deploy   # local-ci ship
```

The pre-push hook in `.githooks/pre-push` runs `local-ci check`. Enable it once:

```sh
git config core.hooksPath .githooks
```

After a push, `.lazygit.post-push.sh` runs `local-ci ship`.

## Stages

`.ci.jsonc` defines the pipeline:

| Stage | Kind | Command |
| --- | --- | --- |
| `rust:fmt` | format | `cargo fmt --all -- --check` (optional) |
| `docs:check` | test | `python3 scripts/check-docs.py` |
| `rust:test` | test | `cargo test --locked -p mailbox-core -p mailbox-auth -p mailbox-crash -p mailbox-mcp -p mailbox-app-core -p mailbox-rune -p mailbox-ui-rune --lib --bins` |
| `rune:integration` | test | `cargo test --locked -p mailbox-app-core --tests` |
| `rust:build` | build | `bash scripts/package-local.sh` |
| `rust:install` | pipeline | `bash scripts/install-local.sh` |

`rust:build` packs only the `mailbox` binary into the Arch Linux tarball. `rust:install` installs
that build under `~/.local` (binary, desktop entry, icons and D-Bus service) on this machine.

`local-ci` runs the stages one at a time. `.ci.jsonc` limits Cargo to two jobs, test threads to
two and Rayon to two threads. It enables Cargo incremental compilation and keeps Cargo's target
directory between runs, so builds reuse unchanged crates and do not occupy every CPU core. The
stage commands also run at a lower CPU priority.

The deploy target is the command `bash scripts/release.sh`. It builds the release tarball for
this machine if needed and creates or updates the GitHub release. `local-ci` reports live under
`.git/local-ci/`.

## Tooling

For local debugging on Arch Linux, run the cargo commands directly and use the Rune headless
`--snap` and `--tree` flags for captures.
