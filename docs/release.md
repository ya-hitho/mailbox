# Release and local CI

This is my personal home fork of Mailbox for my Arch Linux + Hyprland machine, built, installed
and released on this machine with `local-ci`. There are no GitHub Actions workflows, no remote
runners and no AppImage or other release forms.

## One-time setup

```sh
git config core.hooksPath .githooks
```

The pre-push hook runs `local-ci check` from the committed tree. A red check stops the push.

## What runs

`.ci.jsonc` defines these checks:

| Stage | Kind | Command | Purpose |
| --- | --- | --- | --- |
| `rust:fmt` | format | `cargo fmt --all -- --check` | Formatting (optional, reports warnings) |
| `docs:check` | test | `python3 scripts/check-docs.py` | Active docs and UI metadata stay free of upstream community and website redirects |
| `rust:test` | test | `cargo test --locked -p mailbox-core -p mailbox-auth -p mailbox-crash -p mailbox-mcp -p mailbox-app-core -p mailbox-rune -p mailbox-ui-rune --lib --bins` | Core and app tests |
| `rune:integration` | test | `cargo test --locked -p mailbox-app-core --tests` | App-core integration tests |
| `rust:build` | build | `bash scripts/package-local.sh` | Release build and single-binary tarball |
| `rust:install` | pipeline | `bash scripts/install-local.sh` | Install the build on this machine under `~/.local` |

`local-ci check` runs those stages without deploying. `bun run ci` is an alias. The stages run
one at a time with two Cargo jobs, two test threads and Cargo's target and incremental caches, so
a check does not occupy all CPU cores.

## Push and release

1. Commit the change on `main`.
2. Push. The pre-push hook runs `local-ci check`, which builds and installs Mailbox locally.
3. `.lazygit.post-push.sh` pushes `main` to the public `github` remote, then runs `local-ci ship`.
4. `ship` repeats the checks (including the local install), runs `scripts/release.sh` as the raw
   deploy step, then finishes.

`scripts/package-local.sh` builds the Rune app (`mailbox-rune`) with the workspace Rust toolchain and
packs `dist/mailbox-<version>-x86_64.tar.gz` with only the `mailbox` binary, plus
`dist/SHA256SUMS`. The version starts at `0.4.0` for the Rune cutover series. The patch number counts commits after
that base commit (`git rev-list --count f1d734ef..HEAD~1`), unless `MAILBOX_VERSION` is set. The
tag is `v<version>`.

`scripts/install-local.sh` installs the built binary as `~/.local/bin/mailbox`, with the desktop
entry, icons, D-Bus service and metadata under `~/.local/share`.

`scripts/release.sh` does these steps:

- It runs `scripts/package-local.sh` if the tarball does not match the current commit and version.
- It pushes the current commit to the release remote (`MAILBOX_RELEASE_REMOTE`, default `github`)
  on branch `MAILBOX_RELEASE_BRANCH` (default `main`).
- It creates or updates the GitHub release in `MAILBOX_RELEASE_REPO` (default
  `ya-hitho/mailbox`) with the tarball and checksums.

The tarball contains the single `mailbox` binary. Extract it into a directory on `PATH`, or use
`scripts/install-local.sh` on the build machine for the full local desktop install.

## Manual commands

```sh
bun run ci                       # checks only (includes build and local install)
bun run deploy                   # local-ci ship: checks, build, install, release, smoke
MAILBOX_VERSION=0.4.0 bun run deploy
bash scripts/package-local.sh    # build artifact only
bash scripts/install-local.sh    # install the artifact under ~/.local
```
