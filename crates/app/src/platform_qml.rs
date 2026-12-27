//! `Platform`: a QML singleton with the Linux desktop's choices. `Qt.platform.os` stays for the
//! windowing system only (a saved window position on Wayland, the offscreen test platform).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qqmlapplicationengine.h");
        type QQmlApplicationEngine = cxx_qt_lib::QQmlApplicationEngine;
        include!("quit.h");
        /// Qt's own quit: what `Qt.quit()` does.
        pub fn mailbox_app_qt_quit();
        /// Ends the event loop when a component of `engine` fails to load (`quit.cpp`).
        pub fn mailbox_app_exit_on_failed_load(engine: Pin<&mut QQmlApplicationEngine>);
        include!("graphics.h");
        /// Ends the event loop when Qt cannot start the main window's graphics (`graphics.cpp`).
        pub fn mailbox_app_exit_on_failed_graphics(
            engine: Pin<&mut QQmlApplicationEngine>,
            exit_code: i32,
        );
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// The app draws the window's buttons and frame where the desktop floats windows:
        /// Main sets the window's flags and shows WindowEdge.
        #[qproperty(bool, app_window_frame, READ, CONSTANT, cxx_name = "appWindowFrame")]
        type Platform = super::PlatformRust;

        /// Ends the app at the end of the quit flow (Main's `quitApp`).
        #[qinvokable]
        fn quit(self: &Platform);
        /// The main window's flags changed: its content moved under the title bar or out of it.
        #[qinvokable]
        #[cxx_name = "titleBarChanged"]
        fn title_bar_changed(self: &Platform);
        /// Opens the window's system menu at a point in the window (a right click on the top
        /// edge, Wayland).
        #[qinvokable]
        #[cxx_name = "showWindowMenu"]
        fn show_window_menu(self: &Platform, x: f64, y: f64);
    }
}

pub struct PlatformRust {
    app_window_frame: bool,
}

impl qobject::Platform {
    fn quit(&self) {
        crate::platform::quit();
    }

    fn title_bar_changed(&self) {
        crate::platform::title_bar_changed();
    }

    fn show_window_menu(&self, x: f64, y: f64) {
        crate::platform::show_window_menu(x, y);
    }
}

impl Default for PlatformRust {
    fn default() -> Self {
        Self {
            app_window_frame: crate::platform::title_bar() == crate::platform::TitleBar::AppFrame,
        }
    }
}
