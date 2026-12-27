//! `SystemSetup`: what the Linux desktop allows Mailbox, for Settings: the default email app,
//! the login item and notifications. Each check has one state:
//! - `ok`: the system does what the person chose.
//! - `needsYou`: the person must act (choose Mailbox, turn notifications on); the row says how.
//! - `unknown`: the system did not answer.
//! - `unsupported`: the check is not available.
//!
//! A QML singleton. Settings calls `refresh` when it opens and each time the window comes to the
//! front, so a row changes as soon as the person comes back from the system's settings.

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
        // Mailbox opens `mailto:` links.
        #[qproperty(QString, default_mail, READ, NOTIFY, cxx_name = "defaultMail")]
        // The app that opens them now; empty when none does or the system does not say.
        #[qproperty(QString, mail_handler, READ, NOTIFY, cxx_name = "mailHandler")]
        // Mailbox is in the autostart entry.
        #[qproperty(bool, login_item, READ, NOTIFY, cxx_name = "loginItem")]
        #[qproperty(QString, notifications, READ, NOTIFY)]
        // The system has a notification settings page that Mailbox can open (`openSettings`);
        // a desktop without one gets no button.
        #[qproperty(bool, opens_settings, READ, CONSTANT, cxx_name = "opensSettings")]
        // Every state above was read once: before that, they hold their defaults.
        #[qproperty(bool, read, READ, NOTIFY)]
        type SystemSetup = super::SystemSetupRust;

        /// Reads every state again, off the GUI thread.
        #[qinvokable]
        fn refresh(self: Pin<&mut SystemSetup>);
        /// Makes Mailbox open email links (the system may ask the person), then reads again.
        #[qinvokable]
        #[cxx_name = "makeDefaultMail"]
        fn make_default_mail(self: Pin<&mut SystemSetup>);
        /// Opens the system's settings page for a check: `notifications`.
        #[qinvokable]
        #[cxx_name = "openSettings"]
        fn open_settings(self: &SystemSetup, check: &QString);
    }
    impl cxx_qt::Threading for SystemSetup {}
}

use std::pin::Pin;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use mailbox_desktop::system::{self, Login, MailHandler, Notifications, Page, State};

const UNSUPPORTED: &str = "unsupported";

pub struct SystemSetupRust {
    default_mail: QString,
    mail_handler: QString,
    login_item: bool,
    notifications: QString,
    opens_settings: bool,
    read: bool,
}

impl Default for SystemSetupRust {
    fn default() -> Self {
        let unsupported = QString::from(UNSUPPORTED);
        Self {
            default_mail: unsupported.clone(),
            mail_handler: QString::default(),
            login_item: false,
            notifications: unsupported,
            opens_settings: system::has_settings_page(Page::Notifications),
            read: false,
        }
    }
}

/// One read of every check, in Settings' words, made off the GUI thread.
pub struct Reading {
    pub default_mail: &'static str,
    pub mail_handler: String,
    pub login_item: bool,
    pub notifications: &'static str,
}

impl From<State> for Reading {
    fn from(state: State) -> Self {
        Self {
            default_mail: match state.mail {
                None => UNSUPPORTED,
                Some(MailHandler::Mailbox) => "ok",
                Some(MailHandler::Other(_)) => "needsYou",
            },
            mail_handler: match state.mail {
                Some(MailHandler::Other(name)) => name,
                _ => String::new(),
            },
            login_item: matches!(state.login, Some(Login::On)),
            notifications: match state.notifications {
                None => UNSUPPORTED,
                Some(Notifications::Unknown) => "unknown",
                Some(Notifications::On) => "ok",
                Some(Notifications::Off) => "needsYou",
            },
        }
    }
}

impl qobject::SystemSetup {
    fn refresh(self: Pin<&mut Self>) {
        self.read_after(|| {});
    }

    fn make_default_mail(self: Pin<&mut Self>) {
        self.read_after(|| {
            if let Err(reason) = system::make_mail_handler() {
                log::warn!("Mailbox is not the default email app: {reason}");
            }
        });
    }

    fn open_settings(&self, check: &QString) {
        if check.to_string() == "notifications" {
            system::open_settings(Page::Notifications);
        }
    }

    /// Runs `first` (a prompt that waits for the person, or nothing), then reads and applies.
    fn read_after(self: Pin<&mut Self>, first: impl FnOnce() + Send + 'static) {
        let qt_thread = self.qt_thread();
        std::thread::spawn(move || {
            first();
            let reading = Reading::from(system::read());
            let _ = qt_thread.queue(move |object| object.apply(reading));
        });
    }

    fn apply(mut self: Pin<&mut Self>, reading: Reading) {
        macro_rules! set {
            ($field:ident, $changed:ident, $value:expr) => {
                let value = $value;
                if self.$field != value {
                    self.as_mut().rust_mut().$field = value;
                    self.as_mut().$changed();
                }
            };
        }
        set!(
            default_mail,
            default_mail_changed,
            QString::from(reading.default_mail)
        );
        set!(
            mail_handler,
            mail_handler_changed,
            QString::from(reading.mail_handler.as_str())
        );
        set!(login_item, login_item_changed, reading.login_item);
        set!(
            notifications,
            notifications_changed,
            QString::from(reading.notifications)
        );
        set!(read, read_changed, true);
    }
}
