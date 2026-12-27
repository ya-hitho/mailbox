//! `Tray`: the tray icon, a QML singleton. Main.qml starts it with the translated words
//! and handles its signals: a click shows or hides the window, and the menu opens the window,
//! starts a new message or quits. `available` is true while the desktop shows the icon; the
//! window then hides on close, because the tray can always bring it back. `setIcon` sets the
//! glyph: mail waits or inbox clear, white or black for a bar that takes pixmaps only.
//!
//! The icon is a StatusNotifierItem on Linux (`platform::linux::tray`).

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        #[qproperty(bool, available, READ, NOTIFY)]
        type Tray = super::TrayRust;

        #[qinvokable]
        fn start(
            self: Pin<&mut Tray>,
            title: &QString,
            open: &QString,
            compose: &QString,
            quit: &QString,
        );
        #[qinvokable]
        #[cxx_name = "setIcon"]
        fn set_icon(self: Pin<&mut Tray>, mail_waits: bool, dark: bool);

        /// A click on the icon.
        #[qsignal]
        fn clicked(self: Pin<&mut Tray>);
        #[qsignal]
        #[cxx_name = "openRequested"]
        fn open_requested(self: Pin<&mut Tray>);
        #[qsignal]
        #[cxx_name = "composeRequested"]
        fn compose_requested(self: Pin<&mut Tray>);
        /// The person asked Mailbox to quit from the tray menu. An explicit quit: Main ends the
        /// app while it runs in the background.
        #[qsignal]
        #[cxx_name = "quitRequested"]
        fn quit_requested(self: Pin<&mut Tray>);
    }
    impl cxx_qt::Threading for Tray {}
}

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;

/// What the icon shows. The glyph is the status: paper inside the box while mail waits, an empty
/// opening when the inbox is clear (Mailbox Brand hand-off, "Glyphs for top bars, trays and
/// panels").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Icon {
    pub mail_waits: bool,
    /// The desktop prefers dark: a bar that takes pixmaps only gets the white glyph then, and the
    /// black one on a light desktop.
    pub dark: bool,
}

/// The words in the item, in the person's language (QML translates them).
#[derive(Clone, Debug)]
pub struct Words {
    pub title: String,
    pub open: String,
    pub compose: String,
    pub quit: String,
}

/// What the person chose in the item; the Tray signals it to QML.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A click on the icon: show the window, or hide it when it shows.
    Toggle,
    Open,
    Compose,
    Quit,
}

pub struct TrayRust {
    available: bool,
    started: bool,
    icon: Icon,
    backend: crate::platform::linux::tray::StatusNotifier,
}

impl Default for TrayRust {
    fn default() -> Self {
        Self {
            available: false,
            started: false,
            icon: Icon::default(),
            backend: crate::platform::linux::tray::StatusNotifier::default(),
        }
    }
}

impl qobject::Tray {
    fn start(
        mut self: Pin<&mut Self>,
        title: &QString,
        open: &QString,
        compose: &QString,
        quit: &QString,
    ) {
        if self.started {
            return;
        }
        self.as_mut().rust_mut().started = true;
        let words = Words {
            title: title.to_string(),
            open: open.to_string(),
            compose: compose.to_string(),
            quit: quit.to_string(),
        };
        let (thread, icon) = (self.qt_thread(), self.icon);
        if self.as_mut().rust_mut().backend.start(thread, words, icon) {
            self.set_available(true);
        }
    }

    fn set_icon(mut self: Pin<&mut Self>, mail_waits: bool, dark: bool) {
        let icon = Icon { mail_waits, dark };
        if self.icon == icon {
            return;
        }
        self.as_mut().rust_mut().icon = icon;
        self.as_mut().rust_mut().backend.set_icon(icon);
    }

    /// Whether the desktop shows the item now. It can change during the session (a bar that
    /// starts after Mailbox, or restarts).
    pub fn set_available(mut self: Pin<&mut Self>, available: bool) {
        if self.available == available {
            return;
        }
        self.as_mut().rust_mut().available = available;
        self.as_mut().available_changed();
    }

    /// A choice in the item, as the signal Main.qml handles.
    pub fn chose(self: Pin<&mut Self>, action: Action) {
        match action {
            Action::Toggle => self.clicked(),
            Action::Open => self.open_requested(),
            Action::Compose => self.compose_requested(),
            Action::Quit => self.quit_requested(),
        }
    }
}
