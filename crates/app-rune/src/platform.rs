//! Desktop integration for the Rune app: notifications, tray, autostart and process setup.
//!
//! The toolkit-free work lives in `mailbox-desktop`; this module only keeps the handles the app
//! holds and gives the synchronous UI a small blocking bridge where needed.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use mailbox_desktop::linux::tray::{self, Tray, TrayAction, TrayIcon, TrayText};
use mailbox_desktop::notifications::{Category, Notice, Notifier as DesktopNotifier, System, connect, read_background as desktop_background};

/// A desktop notifier shared by the UI and a worker.
pub type Notifier = Arc<Mutex<System>>;

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Mailbox could not start its notification worker: {error}"))
}

/// Connects to the desktop's notification service.
pub fn connect_notifier() -> Result<Notifier, String> {
    let mut runtime = runtime()?;
    let system = runtime
        .block_on(connect())
        .map_err(|error| format!("Mailbox could not reach the notification service: {error}"))?;
    Ok(Arc::new(Mutex::new(system)))
}

/// Shows one notification and returns when the service accepted it.
pub fn notify(notifier: &Notifier, summary: &str, body: &str) -> Result<(), String> {
    let mut runtime = runtime()?;
    let mut service = notifier
        .lock()
        .map_err(|_| "Mailbox notification state was lost.".to_owned())?;
    runtime
        .block_on(service.show(
            None,
            &Notice {
                summary,
                body,
                category: Category::Mail,
                buttons: &[],
            },
        ))
        .map(|_| ())
        .map_err(|error| format!("Mailbox could not show a notification: {error}"))
}

/// Withdraws a process's notifications when the app quits.
pub fn close_notifications(notifier: Notifier) {
    if let Ok(mut runtime) = runtime() {
        if let Ok(mut service) = notifier.lock() {
            let _ = runtime.block_on(service.close_all());
        }
    }
}

/// `--test-notification`: one notification, and a failure when the desktop forbids it.
pub fn send_test_notification() -> Result<(), String> {
    let notifier = connect_notifier()?;
    notify(&notifier, "Mailbox", "Notifications work")
}

/// Asks the desktop whether Mailbox may run in the background and start at login.
pub fn read_background(autostart: bool) -> Option<mailbox_desktop::notifications::BackgroundPermission> {
    let mut runtime = runtime().ok()?;
    runtime.block_on(desktop_background(autostart)).ok()
}



/// What Rune's App needs to start hidden and keep running in the background.
pub fn keep_in_background(close_to_background: bool) -> bool {
    close_to_background
}

#[cfg(test)]
mod tests {
    #[test]
    fn test_notification_helper_is_exposed() {
        let _ = super::read_background;
    }
}

/// Controls the tray glyph while the app runs; the tray itself lives on its own thread.
#[derive(Clone)]
pub struct TrayControl {
    icons: tokio::sync::mpsc::UnboundedSender<TrayIcon>,
}

impl TrayControl {
    pub fn set_icon(&self, mail_waits: bool, dark: bool) {
        let _ = self.icons.send(TrayIcon { mail_waits, dark });
    }
}

/// Starts the StatusNotifierItem tray icon on a background thread.
pub fn start_tray(
    actions: Sender<TrayAction>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> Result<TrayControl, String> {
    let text = TrayText {
        title: "Mailbox".into(),
        open: "Open Mailbox".into(),
        compose: "New message".into(),
        quit: "Quit Mailbox".into(),
    };
    let (ready, answer) = std::sync::mpsc::channel::<Result<TrayControl, String>>();
    std::thread::Builder::new()
        .name("mailbox-tray".into())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                let _ = ready.send(Err("Mailbox could not start its tray thread.".into()));
                return;
            };
            runtime.block_on(async move {
                let on_action = move |action: TrayAction| {
                    let _ = actions.send(action);
                    wake();
                };
                let started = tray::start(text, TrayIcon::default(), on_action, |_| {}).await;
                match started {
                    Ok(tray) => {
                        let (icons, mut incoming) = tokio::sync::mpsc::unbounded_channel();
                        let _ = ready.send(Ok(TrayControl { icons }));
                        while let Some(icon) = incoming.recv().await {
                            tray.show(icon).await;
                        }
                        drop(tray);
                    }
                    Err(error) => {
                        let _ = ready.send(Err(format!("no tray icon: {error}")));
                    }
                }
            });
        })
        .map_err(|error| error.to_string())?;
    answer
        .recv()
        .map_err(|_| "Mailbox could not start its tray.".to_owned())?
}

/// Keeps the tray type visible to the compiler in this module.
#[allow(dead_code)]
fn _tray_type(_: &Tray) {}
