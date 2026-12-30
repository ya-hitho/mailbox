# Start, quit and the window

## Start
- The app uses `mailbox_core::profile` for the app ID, per-profile home, logs and secret store.
  Never hard-code a profile name or folder.
- `--silent` starts Mailbox hidden after its window, state and GPU initialize. `--background`
  maps to the same hidden start. `--toggle` sends `toggle\n` through the profile launcher socket
  and hides or shows the running window.
- The profile launcher socket and `org.freedesktop.Application` D-Bus activation keep the existing
  desktop entry and `mailbox --toggle` contract. Do not replace them with a framework
  single-instance path.
- The mail store opens off the UI thread behind `Service`. A store failure shows a startup error
  state, never the demo data.
- The desktop theme preference is read in the background and applied to the palette.

## Quit
- Explicit quit (the quit menu, tray, shortcuts) stops pending work and flushes local changes with
  a bounded wait before exit.
- Closing the last window keeps Mailbox running in the background when the close action is
  configured that way. `--silent` and the portal background request keep the same behavior.
- Shared windows (compose, reader, signature editor) close cleanly through their own window
  handles and clear their state. They do not keep a hidden app alive.

## Window and desktop integration
- Rune owns the Wayland window, titlebar and client-side decorations. Hyprland controls tiling
  and global focus.
- Tray, notifications, stock icons, autostart and secret storage are in `mailbox-desktop` and the
  app's `platform.rs`. Platform-specific `target_os` code stays inside `platform/` or the named
  desktop files. The test `crates/app-rune/tests/platform_cfg.rs` enforces that boundary.
- Notifications and the tray icon work while the main window is hidden.
