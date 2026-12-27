# Install on Arch Linux on Hyprland

Mailbox builds and runs on Arch Linux with the distribution's Qt 6 packages. This is my personal
home fork for my Arch Linux + Hyprland machine, and it releases only the Arch Linux tarball with
the single `mailbox` binary. There are no macOS, Windows, AppImage, Nix, Homebrew, scoop or AUR
packages, and I do not support other desktops, distributions or workflows.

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

The archive is `dist/mailbox-<version>-x86_64.tar.gz` and contains only the `mailbox` binary.

## Install locally

Install the built binary and its desktop entry, icons and D-Bus service under `~/.local`
without root:

```sh
bash scripts/package-local.sh
bash scripts/install-local.sh
```

This puts `mailbox` at `~/.local/bin/mailbox`. `local-ci check` runs both steps on every push.

## Start hidden on Hyprland

Add this to the `hl.on("hyprland.start", function() ... end)` handler in `~/.config/hypr/conf/autostart.lua`:

```lua
hl.exec_cmd("~/.local/bin/mailbox --silent")
```

Bind `SUPER + 2` to toggle the window in `~/.config/hypr/conf/keybinding.lua`:

```lua
hl.bind("SUPER + 2", hl.dsp.exec_cmd("~/.local/bin/mailbox --toggle"))
```

`--silent` loads Mailbox without showing the window. `--toggle` hides an active window or shows the hidden window. A bind that closes the visible window first also works while another window has the focus:

```lua
hl.bind("SUPER + 2", function()
    local window = hl.get_window("class:email.mailbox.Mailbox")
    if window then
        hl.dispatch(hl.dsp.window.close({ window = window }))
    else
        hl.dispatch(hl.dsp.exec_cmd("~/.local/bin/mailbox --toggle"))
    end
end)
```

## Release tarball

The release step posts `mailbox-<version>-x86_64.tar.gz` and `SHA256SUMS` to the repository's
GitHub releases from the local CI machine. Extract the binary into a directory on `PATH`:

```sh
mkdir -p ~/.local/bin
tar -xzf mailbox-<version>-x86_64.tar.gz -C ~/.local/bin
mailbox --demo
```

Or install it system-wide under `/usr/local/bin`:

```sh
sudo tar -xzf mailbox-<version>-x86_64.tar.gz -C /usr/local/bin
```

## Secrets

Account passwords and tokens use the freedesktop Secret Service. Start a provider such as
`gnome-keyring` or `KWallet` before the first sign-in.
