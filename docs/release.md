# Release and local CI

Mailbox on this fork is built and released on an Arch Linux machine with `local-ci`. There are
no GitHub Actions workflows and no remote runners.

## One-time setup

```sh
git config core.hooksPath .githooks
```

The pre-push hook runs `local-ci check` from the committed tree. A red check stops the push.

## What runs

`.ci.jsonc` defines three checks:

| Stage | Command | Purpose |
| --- | --- | --- |
| `rust:fmt` | `cargo fmt --all -- --check` | Formatting (optional, reports warnings) |
| `rust:test` | `cargo test --locked -p mailbox-core -p mailbox-auth -p mailbox-crash -p mailbox-mcp --lib --bins` | Core tests |
| `rust:build` | `bash scripts/package-local.sh` | Release build for this machine |

`local-ci check` runs those stages without deploying. `bun run ci` is an alias.

## Push and release

1. Commit the change on `main`.
2. Push. The pre-push hook runs `local-ci check`.
3. `.lazygit.post-push.sh` runs `local-ci ship`.
4. `ship` repeats the checks, runs `scripts/release.sh` as the raw deploy step, then finishes.

`scripts/release.sh` does these steps:

- It runs `scripts/package-local.sh`, which builds `mailbox` in release mode with the system Qt 6
  packages and packs `dist/mailbox-<version>-x86_64.tar.gz` and `dist/SHA256SUMS`.
- The version is `0.2.<count>`, where `<count>` is `git rev-list --count HEAD~1`, unless
  `MAILBOX_VERSION` is set. The tag is `v<version>`.
- It pushes the current commit to the release remote (`MAILBOX_RELEASE_REMOTE`, default `github`)
  on branch `MAILBOX_RELEASE_BRANCH` (default `main`).
- It creates or updates the GitHub release in `MAILBOX_RELEASE_REPO` (default
  `ya-hitho/mailbox`) with the tarball and checksums.

The tarball installs under `/opt/mailbox`. It contains the release binary, the desktop entry,
icons, AppStream metadata and license.

## Manual commands

```sh
bun run ci                 # checks only
bun run deploy             # local-ci ship: checks, build, release, smoke
MAILBOX_VERSION=0.2.0 bun run deploy
bash scripts/package-local.sh   # build artifact only
```
