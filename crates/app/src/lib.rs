//! The Mailbox app library: the QML module `Mailbox` and the bridge objects it uses.
//! It imports `Mailbox.Ui` (Theme and the components) from the mailbox-ui crate.
//! Binaries call [`init`] before they create a QML engine.

pub use mailbox_app_core::account_avatar;
pub use mailbox_app_core::account_icons;
pub mod account_order;
mod account_page;
pub mod account_setup;
mod add_account;
mod agent_access;
mod agent_settings;
pub mod agents;
mod ai_backends;
mod ai_run;
pub mod app_info;
mod app_shell;
pub mod attachment_files;
pub use mailbox_app_core::attachment_kind;
mod booking;
mod calendar_editors;
mod calendar_month;
mod calendar_week;
mod calendar_week_page;
pub mod clock;
pub use mailbox_app_core::commands;
pub use mailbox_app_core::compose;
pub mod composer;
mod compose_flow;
pub mod desktop_theme;
pub mod diagnostics;
use mailbox_app_core::file_url;
pub mod fold_rule;
pub mod graphics;
pub use mailbox_app_core::html;
pub mod instance;
mod invitation_card;
mod keyboard_settings;
pub use mailbox_app_core::keyring;
pub mod mail_service;
pub use mailbox_app_core::mail_theme;
pub use mailbox_app_core::mailbox;
pub mod mailbox_file;
pub mod mailboxes;
pub mod memory;
use mailbox_app_core::menu_actions;
mod message_attachments;
mod message_stack;
pub mod migrate;
mod notifications;
mod original_message;
use mailbox_app_core::outbox;
pub mod page_heights;
pub mod pdf_export;

pub use notifications::{notify_once, send_test_notification};
pub use mailbox_app_core::plain;
pub mod platform;
pub mod platform_qml;
use mailbox_app_core::public_host;
pub mod qml_dev;
mod reader_actions;
mod reader_windows;
mod search_assistant;
mod send_pill_motion;
mod send_stage;
mod send_tracker;
pub mod sender_photo;
pub use mailbox_app_core::service;
pub mod settings_store;
mod settings_misc;
mod settings_pages;
mod signature_editor;
mod signature_view;
mod source_lines;
mod spelling;
pub mod startup;
pub mod system_setup;
pub mod text_editor;
mod text_editor_flow;
pub mod theme_editor;
pub mod theme_state;
pub mod themes;
pub mod thread_list_model;
pub mod thread_reader;
pub mod tray;
pub use mailbox_app_core::view;
pub mod wheel;

/// Names the app for Qt. The settings do not depend on it: every QtCore `Settings` uses the
/// profile's settings file (`AppInfo.settingsFile`).
pub fn set_identity(app: std::pin::Pin<&mut cxx_qt_lib::QGuiApplication>) {
    use cxx_qt_lib::QString;
    let mut app = app;
    app.as_mut()
        .set_organization_name(&QString::from(mailbox_core::profile::FOLDER));
    app.as_mut()
        .set_application_name(&QString::from(mailbox_core::profile::FOLDER));
}

/// Names the app for the desktop: the Wayland app ID and X11 class, so the desktop matches the
/// window to the desktop entry and its icon; D-Bus activation uses the same name. Call before the
/// QGuiApplication exists: Qt registers the name with the portal while it starts.
pub fn set_desktop_identity() {
    cxx_qt_lib::QGuiApplication::set_desktop_file_name(&cxx_qt_lib::QString::from(
        mailbox_desktop::notifications::APP_ID,
    ));
}

/// Asks Qt for the threaded render loop (docs/adr/0004): animations then advance once per display
/// refresh, on any refresh rate. Qt picks the basic loop for some drivers (the Wayland EGL plugin
/// does for NVIDIA), and the basic loop advances animations at a fixed 60 Hz. A loop the user sets
/// with `QSG_RENDER_LOOP` wins. The software backend keeps Qt's own choice, the basic loop: on a
/// render thread it draws a `Shape` whose item already left the window, and that crashed.
///
/// # Safety
/// Sets an environment variable: call it before any other thread starts.
pub unsafe fn configure_rendering() {
    if std::env::var_os("QSG_RENDER_LOOP").is_none() && !software_rendering() {
        // SAFETY: the caller promises that no other thread runs yet.
        unsafe { platform::set_qt_env("QSG_RENDER_LOOP", "threaded") };
    }
}

/// Whether this run draws with the processor (`QT_QUICK_BACKEND=software`): the person's choice, or
/// a start after the graphics failed (`graphics`).
fn software_rendering() -> bool {
    std::env::var_os("QT_QUICK_BACKEND").is_some_and(|backend| backend == "software")
}

/// Logs wheel events when MAILBOX_DEBUG_WHEEL is set (docs/adr/0008). Call after the
/// QGuiApplication exists.
pub fn install_wheel_debug() {
    wheel::ffi::mailbox_app_install_wheel_debug();
}

/// Runs the event loop and returns its exit code. The QML engine and the app
/// object go first, so the windows' render threads and the web views stop before the process
/// ends: ending with them running crashed in the GPU driver (seen with web views).
pub fn exec(
    mut app: cxx::UniquePtr<cxx_qt_lib::QGuiApplication>,
    engine: cxx::UniquePtr<cxx_qt_lib::QQmlApplicationEngine>,
) -> i32 {
    let code = app.as_mut().map_or(1, |app| app.exec());
    let quit = std::time::Instant::now();
    if let Some(service) = service::started() {
        service.finish_changes(std::time::Duration::from_millis(500));
    }
    let changes = quit.elapsed();
    drop(engine);
    crate::settings_store::flush();
    let engine_done = quit.elapsed();
    notifications::finish();
    let notifications_done = quit.elapsed();
    drop(app);
    let app_done = quit.elapsed();
    log::debug!(
        "quit after the event loop: changes {:.1} ms, engine {:.1} ms, notifications {:.1} ms, app {:.1} ms, total {:.1} ms",
        changes.as_secs_f64() * 1000.0,
        (engine_done - changes).as_secs_f64() * 1000.0,
        (notifications_done - engine_done).as_secs_f64() * 1000.0,
        (app_done - notifications_done).as_secs_f64() * 1000.0,
        app_done.as_secs_f64() * 1000.0,
    );
    code
}

/// Registers this crate's QML module with Qt. Call once, before a QML engine loads anything.
pub fn init() {
    mailbox_ui::init();
    mailbox_render::init();
    cxx_qt::init_crate!(mailbox);
    cxx_qt::init_qml_module!("Mailbox");
    settings_store::register_qml_type();
}
