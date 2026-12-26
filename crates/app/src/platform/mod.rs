//! What differs for the Linux desktop. The crate asks [`current`] instead of writing
//! `target_os` cfgs; the lint test `tests/platform_cfg.rs` keeps every such cfg inside this
//! module. The Linux code is in `linux.rs`, with its modules under it (the AppImage and the
//! dev launcher).

use std::path::Path;

use crate::tray::{NoTray, TrayBackend};

pub mod folder;
pub mod linux;

/// Who draws the top of the main window while the person hides the title bar (Settings ›
/// Appearance). `WindowChrome.qml` does the title bar's work in every case but `System`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBar {
    /// The desktop decorates the window as it likes; the setting does not show.
    System,
    /// The content runs under the title bar, which keeps only its buttons. The top of
    /// the app rail keeps their room.
    SystemButtons,
    /// The app draws the window buttons at the top-right corner (`WindowButtons.qml`); the
    /// system keeps the window's frame: its resize edges, outline, corners and shadow.
    AppButtons,
    /// The app draws the window buttons and the frame too (`WindowEdge.qml`): a window without
    /// a title bar has no frame at all there (Linux).
    AppFrame,
}

/// What a double click on a window's title bar does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBarClick {
    Nothing,
    Zoom,
    Minimize,
}

/// Where Mailbox shows itself while it runs, on a system with a Dock. Kept for the shared QML
/// properties; Linux has no Dock choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    DockAndMenuBar,
    Dock,
    /// In the menu bar, and in the Dock only while one of its windows is open.
    MenuBar,
}

impl Presence {
    /// The choice by its name in the settings file.
    pub fn parse(name: &str) -> Option<Presence> {
        match name {
            "dockAndMenuBar" => Some(Presence::DockAndMenuBar),
            "dock" => Some(Presence::Dock),
            "menuBar" => Some(Presence::MenuBar),
            _ => None,
        }
    }
}

/// What the Linux platform does, and the defaults for the choices Linux does not make.
pub trait Platform: Sync {
    /// The Qt platform theme plugin to load, or `None` for Qt's own choice.
    fn qt_platform_theme(&self) -> Option<&'static str>;

    /// The Qt Quick Controls style of the few stock controls (scroll bars, popups), or `None`
    /// for Qt's choice for the system.
    fn quick_controls_style(&self) -> Option<&'static str> {
        None
    }

    /// The scene graph backend that `mailbox-capture` forces, or `None` for Qt's own choice.
    /// Linux names OpenGL: the offscreen platform there falls back to the software renderer,
    /// which cannot draw shaders.
    fn capture_rhi_backend(&self) -> Option<&'static str> {
        None
    }

    /// The tray icon's form here (`crate::tray`): a StatusNotifierItem or none.
    fn tray(&self) -> Box<dyn TrayBackend> {
        Box::new(NoTray)
    }

    /// Whether the person can hide the tray item. Elsewhere the desktop's panel decides.
    fn tray_optional(&self) -> bool {
        false
    }

    /// Whether Mailbox can leave a Dock and live in a menu bar item. Linux has no Dock.
    fn dock_optional(&self) -> bool {
        false
    }

    /// Shows Mailbox where the person chose. Linux has no Dock; does nothing.
    fn set_presence(&self, _presence: Presence) {}

    /// Whether the person chooses what closing the main window does (Settings › General): keep
    /// Mailbox running in the background, or quit as the explicit quit does.
    fn close_can_quit(&self) -> bool {
        true
    }

    /// Gives the process its name in system monitors, where the system would show another one.
    /// Call it on the main thread, before any other thread exists: threads inherit the name.
    fn name_process(&self) {}

    /// A command in `args` (the command line without the program) that runs before Qt and then
    /// ends the process: `Some(code)` is its exit code.
    fn before_qt(&self, _args: &[String]) -> Option<i32> {
        None
    }

    /// Installs the launcher files of this install in `data_home` (the desktop entry, the D-Bus
    /// service file, the icons), as a start that is not from a package needs.
    fn integrate(&self, _data_home: &Path) {}

    /// Removes what [`Platform::integrate`] registered with the system, before the app's
    /// uninstall.
    fn uninstall(&self) {}

    /// Receives launches from the desktop into this running process. Call once, after the
    /// window loaded.
    fn serve_launches(&self) {}

    /// What About and a report call a release install that updates itself.
    fn install_label(&self) -> &'static str;

    /// The path that starts Mailbox from outside (the agents' command in Settings › AI). This
    /// binary unless the install has a better entry point; neither is on PATH for sure.
    fn executable(&self) -> String {
        std::env::current_exe()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|_| "mailbox".into())
    }

    /// Whether the system draws the app's menu bar. Always false on Linux.
    fn native_menu_bar(&self) -> bool {
        false
    }

    /// Who draws the top of the main window while the title bar is hidden.
    fn title_bar(&self) -> TitleBar {
        TitleBar::System
    }

    /// What a double click on the window's top edge does (`WindowChrome.qml`), where the app
    /// draws the title bar's place.
    fn title_bar_double_click(&self) -> TitleBarClick {
        TitleBarClick::Zoom
    }

    /// Where the app's maximize button is, in the window's logical pixels. Linux does not use
    /// system snap layouts.
    fn place_maximize_button(&self, _x: f64, _y: f64, _width: f64, _height: f64) {}

    /// Opens the window's system menu at a point in its logical pixels, where a right click on a
    /// title bar opens it (Wayland, where the app draws the title bar's place).
    fn show_window_menu(&self, _x: f64, _y: f64) {}

    /// Native changes to the main window after QML made it and before it shows.
    fn prepare_main_window(&self, _engine: std::pin::Pin<&mut cxx_qt_lib::QQmlApplicationEngine>) {}

    /// The main window's content moved under the title bar or out of it (its flags changed).
    fn title_bar_changed(&self) {}

    /// The menu word for a new message.
    fn compose_word(&self) -> &'static str {
        "Compose"
    }

    /// Where an editor that needs a terminal (Vim, Nano) opens: a terminal program here.
    fn editor_terminal(&self) -> crate::text_editor::TerminalKind {
        crate::text_editor::TerminalKind::Emulator
    }

    /// Gives the calling thread the lowest priority for CPU and I/O: the mail and the window
    /// come first.
    fn lower_priority(&self) {}

    /// Gives the heap's free memory back to the system (`crate::memory`: at idle moments and
    /// after a burst, on the GUI thread), and says whether it did.
    fn trim_heap(&self) -> bool {
        false
    }

    /// Gives back all the heap can when the system is short of memory.
    fn relieve_heap(&self) {
        self.trim_heap();
    }

    /// This process's memory in MB: the proportional set (PSS) on Linux. `None` where the
    /// system does not tell it.
    fn memory_mb(&self) -> Option<u64> {
        None
    }

    /// Calls `relieve` on the GUI thread when the system is short of memory. Linux does not
    /// push memory pressure events. Call once, after the QGuiApplication exists.
    fn watch_memory_pressure(&self, _relieve: extern "C" fn()) {}

    /// Makes the process one the system shows notifications for, in a run that has no Qt
    /// application (`--test-notification`). Call on the main thread.
    fn prepare_process(&self) {}

    /// How long the test notification command stays after it sent.
    fn notification_linger(&self) -> std::time::Duration {
        std::time::Duration::ZERO
    }

    /// Ends the app at the end of the quit flow (Main's `quitApp`, `Platform.quit` in QML):
    /// the windows close, the event loop ends and `main` does its last steps.
    fn quit(&self) {
        crate::platform_qml::qobject::mailbox_app_qt_quit();
    }

    /// The person kept working at the quit flow's question (or a draft could not be saved).
    fn cancel_quit(&self) {}

    /// The event loop ended and the app's last steps ran; the process ends next.
    fn ended(&self) {}

    /// The system whose mail apps Mailbox looks for accounts in (`mailbox_migrate::scan`), or
    /// `None` where Mailbox knows of none.
    fn mail_apps_platform(&self) -> Option<mailbox_migrate::Platform> {
        Some(mailbox_migrate::Platform::Linux)
    }
}

/// The platform this build runs on.
pub fn current() -> &'static dyn Platform {
    &linux::Linux
}

/// Sets an environment variable that Qt reads (`QT_*`, `QSG_*`, `TZ`).
///
/// # Safety
/// Sets an environment variable: call it before any other thread starts.
pub unsafe fn set_qt_env(name: &str, value: impl AsRef<std::ffi::OsStr>) {
    let value = value.as_ref();
    // SAFETY: the caller promises that no other thread runs yet.
    unsafe { std::env::set_var(name, value) };
}

/// Applies the platform's Qt choices. `MAILBOX_PLATFORM_THEME=<plugin>` loads that theme plugin
/// in place of the platform's choice (for example `kde`). It wins over `QT_QPA_PLATFORMTHEME`,
/// which desktop setups often set for every Qt app.
///
/// # Safety
/// Sets environment variables: call it before any other thread starts.
pub unsafe fn configure_qt(platform: &dyn Platform) {
    let theme = std::env::var_os("MAILBOX_PLATFORM_THEME")
        .or_else(|| platform.qt_platform_theme().map(Into::into));
    if let Some(theme) = theme {
        // SAFETY: the caller promises that no other thread runs yet.
        unsafe { set_qt_env("QT_QPA_PLATFORMTHEME", theme) };
    }
    // SAFETY: the caller promises that no other thread runs yet.
    unsafe { configure_controls_style(platform) };
}

/// Applies the platform's Qt Quick Controls style only (`mailbox-bench`, which keeps Qt's own
/// platform theme). `QT_QUICK_CONTROLS_STYLE` wins.
///
/// # Safety
/// Sets an environment variable: call it before any other thread starts.
pub unsafe fn configure_controls_style(platform: &dyn Platform) {
    if let Some(style) = platform.quick_controls_style()
        && std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none()
    {
        // SAFETY: the caller promises that no other thread runs yet.
        unsafe { set_qt_env("QT_QUICK_CONTROLS_STYLE", style) };
    }
}
