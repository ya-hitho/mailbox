//! What differs for the Linux desktop. The crate asks these functions instead of writing
//! `target_os` cfgs; the lint test `tests/platform_cfg.rs` keeps every such cfg inside this
//! module. The Linux code is in `linux.rs`, with its modules under it.

use std::path::Path;

pub mod folder;
pub mod linux;

/// Who draws the top of the main window while the person hides the title bar (Settings ›
/// Appearance). `WindowChrome.qml` does the title bar's work in every case but `System`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleBar {
    /// The desktop decorates the window as it likes; the setting does not show.
    System,
    /// The app draws the window buttons and the frame too (`WindowEdge.qml`): a window without
    /// a title bar has no frame at all there.
    AppFrame,
}

pub fn qt_platform_theme() -> Option<&'static str> {
    linux::qt_platform_theme()
}

pub fn capture_rhi_backend() -> Option<&'static str> {
    linux::capture_rhi_backend()
}

pub fn name_process() {
    linux::name_process();
}

pub fn integrate(data_home: &Path) {
    linux::integrate(data_home);
}

pub fn serve_launches() {
    linux::serve_launches();
}

pub fn executable() -> String {
    linux::executable()
}

pub fn title_bar() -> TitleBar {
    linux::title_bar()
}

pub fn show_window_menu(x: f64, y: f64) {
    linux::show_window_menu(x, y);
}

pub fn prepare_main_window(engine: std::pin::Pin<&mut cxx_qt_lib::QQmlApplicationEngine>) {
    linux::prepare_main_window(engine);
}

pub fn title_bar_changed() {
    linux::title_bar_changed();
}

pub fn lower_priority() {
    linux::lower_priority();
}

pub fn trim_heap() -> bool {
    linux::trim_heap()
}

pub fn memory_mb() -> Option<u64> {
    linux::memory_mb()
}

/// Ends the app at the end of the quit flow (Main's `quitApp`, `Platform.quit` in QML):
/// the windows close, the event loop ends and `main` does its last steps.
pub fn quit() {
    crate::platform_qml::qobject::mailbox_app_qt_quit();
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
pub unsafe fn configure_qt() {
    let theme = std::env::var_os("MAILBOX_PLATFORM_THEME")
        .or_else(|| qt_platform_theme().map(Into::into));
    if let Some(theme) = theme {
        // SAFETY: the caller promises that no other thread runs yet.
        unsafe { set_qt_env("QT_QPA_PLATFORMTHEME", theme) };
    }
}

/// Applies the platform's Qt Quick Controls style only (`mailbox-bench`, which keeps Qt's own
/// platform theme). `QT_QUICK_CONTROLS_STYLE` wins.
///
/// # Safety
/// Sets environment variables: call it before any other thread starts.
pub unsafe fn configure_controls_style() {
    if let Some(style) = linux::quick_controls_style()
        && std::env::var_os("QT_QUICK_CONTROLS_STYLE").is_none()
    {
        // SAFETY: the caller promises that no other thread runs yet.
        unsafe { set_qt_env("QT_QUICK_CONTROLS_STYLE", style) };
    }
}
