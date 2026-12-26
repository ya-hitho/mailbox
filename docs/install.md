# Install on Arch Linux

Mailbox builds and runs on Arch Linux with the distribution's Qt 6 packages. This fork does not
ship macOS, Windows, AppImage, Nix, Homebrew or scoop packages.

## Packages

```sh
sudo pacman -S --needed base-devel git rust clang \
    qt6-base qt6-declarative qt6-shadertools qt6-svg qt6-multimedia qt6-webengine
```

## Build and run

```sh
cargo build --release --locked -p mailbox
./target/release/mailbox --demo
```

To build the release tarball and checksums locally:

```sh
bash scripts/package-local.sh
```

The archive is `dist/mailbox-<version>-x86_64.tar.gz` and extracts into `/opt/mailbox`.

## Release tarball

Each push posts `mailbox-<version>-x86_64.tar.gz` and `SHA256SUMS` to the repository's GitHub
releases from the local CI machine. Extract it as root and run `/usr/bin/mailbox`:

```sh
sudo tar -xzf mailbox-<version>-x86_64.tar.gz -C /
```

## Secrets

Account passwords and tokens use the freedesktop Secret Service. Start a provider such as
`gnome-keyring` or `KWallet` before the first sign-in.
