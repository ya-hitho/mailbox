# 0031: Linux-only Arch fork

Date: 2026-12-27. Status: accepted. Supersedes 0017 (distribution and updates), the non-Linux parts of 0027 (accounts from other mail apps), and the multi-platform parts of 0009, 0010, 0018 and 0029.

## Context
This is my personal home fork for my Arch Linux + Hyprland machine. It runs on Arch Linux and releases only the single `mailbox` binary in a tarball. The upstream tree still carried macOS and Windows backends, AppImage registration, the Velopack updater and its screens, cross-platform keymap and wheel branches, and non-Linux migration clients.

## Decision
- **Distribution.** `scripts/package-local.sh` builds `dist/mailbox-<version>-<arch>.tar.gz` with the single binary. `scripts/install-local.sh` installs the binary under `~/.local/bin` with the desktop entry, icons, D-Bus service, metainfo and license under `~/.local/share`. Local CI runs install after the release build. There is no AppImage, AUR, macOS or Windows package and no update feature or update UI.
- **Platform.** `crates/app/src/platform/` keeps the boundary and the `platform_cfg` test, but has no trait and no `Platform::current()`. Linux code is called directly. QML reads `Platform.appWindowFrame`, `Platform.quit` and the other Linux-only properties. The native window frame is `cpp/window_chrome_linux.cpp`.
- **Migration.** `mailbox-migrate` keeps the Linux clients (Thunderbird, Betterbird, SeaMonkey, Claws Mail, Evolution, Geary, KMail) and archive compatibility. The Windows Outlook and eM Client clients, registry reader, Windows/macOS enums, dependencies, fixtures and tests are removed.
- **Input.** The keymap keeps the Linux system keys, the Linux wheel step and 2.5 touchpad factor. macOS and Windows system-key tables, menu bar actions, Dock/menu-bar settings, foreign key labels and elastic overscroll are removed.
- **About.** About shows the version and the system, links to the GitHub releases for release notes, and copies `Mailbox <version> (Arch Linux, <arch>)`. It has no community, chat or bug report link. The install type in logs and bug reports is `Release tarball` or `Source build`.
- **Identity and docs.** The fork is my home workspace for my Arch Linux + Hyprland machine. Upstream links, community channels, discussion templates and website redirects are removed. The upstream domain and verification docs stay as attributed historical records. `scripts/check-docs.py` keeps active docs and UI metadata clean.
- **Startup and quit.** The last desktop theme cache loads from `desktop-theme.json` before the fresh read. New profiles enable Start at login; existing profiles keep their saved choice. The startup theme fallback is 100 ms. Quit waits at most 500 ms for local changes and 100 ms for notification withdrawal, and does not wait when nothing is pending.
- **Build.** Release builds disable debug information for generated QML/C++ sources and keep Rust line tables. Local CI and the package script use 4 Cargo jobs on the 8-core, 7 GiB build machine. Dependencies left unused by the removed code are gone from the workspace lockfile and manifests.

## Consequences
Active docs describe the Linux-only behavior. The upstream ADRs named above stay as historical records with their status notes. `bench` rows from macOS remain only as historical measurements.
