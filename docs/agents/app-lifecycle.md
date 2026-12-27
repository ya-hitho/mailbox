# Start, quit and the window

## Start
- Every app binary calls `mailbox::configure_rendering()` first: Qt picks the basic render loop on NVIDIA + Wayland (60 Hz animations), and this asks for the threaded loop.
- Call `mailbox::set_desktop_identity()` before the QGuiApplication exists: it is the Wayland app ID that matches the window to its icon, and Qt registers it with the portal only at start.
- The binary loads 266 libraries (about 75 ms) before `main()`. Launching a running Mailbox goes through D-Bus activation (`DBusActivatable=true`, `org.freedesktop.Application`). Never add a second launcher binary (docs/adr/0009).
- A new profile enables Start at login by default; existing profiles keep their saved choice (Settings › General). The desktop theme is cached in the profile's `desktop-theme.json`, applied before the window shows, and refreshed on the background thread. `showAnyway` opens the window 100 ms after start when the desktop has not answered.
- The mail store opens on a worker (`Startup`, `service::start_in_background`), the demo too (`tst_StartupOffGui`). In `Main.qml`, touch a singleton that uses the mail service (MailService, AccountSetup, Booking, DesktopNotifications, `Tray.start`) only behind `window.mailOpen`: a reference at load waits for the store on the GUI thread. A store that does not open is a `Startup.problem`, never the demo: Main shows `StartupProblem.qml` in place of the mail (`tst_StartupProblemMain` starts Main on a damaged store).
- When Qt cannot start the graphics (the main window's `sceneGraphError`), Mailbox starts again once in the same process with `QT_QUICK_BACKEND=software` (`crates/app/src/graphics.rs`). Without a connection to that signal Qt aborts. To see it: preload an `eglCreateContext` that returns null, with `QT_QPA_PLATFORM=xcb QT_XCB_GL_INTEGRATION=xcb_egl` (`crates/app/tests/graphics_fallback.rs`). Vulkan without a driver crashes inside Qt before the signal.
- The software backend needs the basic render loop: with `QSG_RENDER_LOOP=threaded`, Qt Quick Shapes crashes on the render thread.
- A frozen app writes `hang-*.txt` in the logs folder. For a crash of the installed app, read `coredumpctl list` and `journalctl --user` first.
- A release core has no symbols: load the core in gdb with the system Qt libraries as sysroot, and map the frame to the nearest exported Qt symbol. The release build keeps Rust line tables, and the tarball binary is stripped only of debug symbols.

## Quit
- Closing a hidden window does not end a Qt app: it quits only when the last visible window closes.
- `Qt.quit()` first closes every window, and a window that refuses its close cancels the quit. Main refuses while it runs in the background or while a compose window is open; a compose window refuses unless the quit flow runs.
- A reader window (a thread in a window of its own) keeps the app open as a compose window does: `AppShell.secondaryWindows` counts both kinds, and Main asks it. Both refuse their close, hide, and unload in a later turn, because Qt crashes when a window goes with a popup still in its exit transition.
- **Every explicit quit goes through `Main.requestQuit()`** (Ctrl Q, the tray menu, the More menu). It runs the quit flow, which sets `compose.quitting`. The flow ends the app with `Platform.quit()` (Main's `quitApp`), never `Qt.quit()`.
- Pending local changes get a bounded 500 ms wait at quit. Notification withdrawal gets a bounded 100 ms wait. With no pending work, quit has no extra wait. `lib.rs` logs the phase times at debug level.
- `QCoreApplication::exit()` emits `aboutToQuit` at once (Qt 6.7 and later), so a quit from C++ is queued, as `Qt.quit()` is.

## Window chrome
- Linux only. `platform::TitleBar` says who draws the top of the main window: the desktop (`System`) or the app's buttons and frame (`AppFrame`). The QML is `WindowChrome.qml` (move, double click, right click), `WindowButtons.qml`, `WindowFrame.buttonsRoom` and `WindowEdge.qml` (`AppFrame` only). The native half is `cpp/window_chrome_linux.cpp` with `window_chrome.h`.
- Only desktops that float windows (a list of `XDG_CURRENT_DESKTOP` names in `platform/linux.rs`) get the app's frame. A tiling desktop keeps its own. `Qt.ExpandedClientAreaHint` does nothing on Wayland or X11, so the window is frameless, and a frameless window gets no shadow, corners or resize edges from the desktop. On Wayland Mailbox draws the shadow in eight subsurfaces around the window (`window_chrome_linux.cpp`), which also sets Main's `cornerRadius` (0 while maximized or tiled). On X11 the corners are square and there is no shadow.
- Qt emits a window's `visibleChanged` before it makes the native window: code that needs the native one connects queued.
- Mutter fades the ends of a stretched part of a larger buffer (seams in the shadow): give each stretched subsurface its own buffer.
- Mutter keeps a subsurface on the screen when it is destroyed while it shows: attach no buffer to hide it.
- `wl_surface.set_opaque_region` counts from the surface, and Qt's own title bar and its shadow are in the surface: move the region by `clientSideMargins()`, or the area around the window shows white.
- KWin without a display: `kwin_wayland --virtual` on a private D-Bus, screenshots through `org.kde.KWin.ScreenShot2` (`KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1`), windows driven by `/Scripting`; `--xwayland <program>` starts one with a `DISPLAY` for the X11 check.
- To see the frame on GNOME without a GNOME session: a private D-Bus with no services, `DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS`, a scratch `XDG_RUNTIME_DIR` and home, `gnome-shell --headless --unsafe-mode --virtual-monitor 1500x1000`, then the app with `--demo` and `XDG_CURRENT_DESKTOP=GNOME`. `org.gnome.Shell.Eval` moves windows, makes virtual pointers and takes screenshots.
