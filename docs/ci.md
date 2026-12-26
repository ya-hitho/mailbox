# Checks and local CI

This fork uses `local-ci` on the build machine. There are no GitHub Actions workflows.

## Commands

```sh
local-ci plan    # show resolved stages and deploy target
local-ci check   # run checks only
local-ci ship    # checks, build, release and smoke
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
| `rust:test` | test | `cargo test --locked -p mailbox-core -p mailbox-auth -p mailbox-crash -p mailbox-mcp --lib --bins` |
| `rust:build` | build | `bash scripts/package-local.sh` |

The deploy target is the command `bash scripts/release.sh`. It builds the release tarball for
this machine and creates or updates the GitHub release. `local-ci` reports live under
`.git/local-ci/`.

## Tooling

The full upstream test and QML harness remains available through `tools/hb.py` and
`tools/ci.py` for local debugging on Arch Linux.
