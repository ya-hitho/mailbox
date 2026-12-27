//! Linux desktops (KDE Plasma, GNOME, Hyprland, …): the dev launcher's files, D-Bus activation,
//! the tray, nice and the idle I/O class.

use std::path::Path;

use crate::platform::TitleBar;

pub mod dev_launcher;
mod launcher;
pub mod tray;
// The bridge file sits in `src/`: the cxx-qt build wants every bridge file in one folder.
#[path = "../linux_ffi.rs"]
mod linux_ffi;

use linux_ffi::ffi;

/// The portal theme: file dialogs come from xdg-desktop-portal, so they match the desktop.
/// The `kde` theme loads about 30 KDE Frameworks libraries before the first frame (about
/// 75 ms on the dev machine, 2026-11-12), and the app uses none of its styling: Theme and
/// DesktopTheme (docs/adr/0005) give every color.
pub fn qt_platform_theme() -> Option<&'static str> {
    Some("xdgdesktopportal")
}

pub fn quick_controls_style() -> Option<&'static str> {
    None
}

pub fn capture_rhi_backend() -> Option<&'static str> {
    Some("opengl")
}

/// Linux names a process after the file that started it.
pub fn name_process() {
    // SAFETY: the name is a C string, and the kernel copies it.
    unsafe {
        libc::prctl(libc::PR_SET_NAME, c"mailbox".as_ptr());
    }
}

/// A dev profile installs its launcher files, with its dev icon. The release install writes
/// its files from `scripts/install-local.sh`.
pub fn integrate(data_home: &Path) {
    dev_launcher::integrate(data_home);
}

/// `org.freedesktop.Application` on the session bus, for the `DBusActivatable` desktop entry
/// (docs/adr/0009). It starts when the mail store is open; until then, a launch reaches this
/// process through its socket.
pub fn serve_launches() {
    use mailbox_desktop::linux::application::serve;

    use crate::instance::launch;
    crate::service::when_started(|service| {
        service.spawn(async {
            match serve(|request| launch(&request.token, &request.launch)).await {
                Ok(Some(_connection)) => std::future::pending::<()>().await,
                Ok(None) => log::info!("another Mailbox receives the desktop's launches"),
                Err(e) => log::warn!("no launches from the desktop over D-Bus: {e}"),
            }
        });
    });
}

/// On a desktop with floating windows the app draws the window's frame and its buttons.
pub fn title_bar() -> TitleBar {
    let floats = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|names| floats_windows(&names));
    if floats && ffi::mailbox_app_window_on_desktop() {
        TitleBar::AppFrame
    } else {
        TitleBar::System
    }
}

pub fn show_window_menu(x: f64, y: f64) {
    ffi::mailbox_app_window_chrome_menu(x, y);
}

pub fn prepare_main_window(engine: std::pin::Pin<&mut cxx_qt_lib::QQmlApplicationEngine>) {
    if title_bar() == TitleBar::AppFrame {
        ffi::mailbox_app_window_chrome_follow(engine);
    }
}

pub fn title_bar_changed() {
    ffi::mailbox_app_window_chrome_apply();
}

/// The path that starts this binary from outside (the agents' command in Settings › AI).
pub fn executable() -> String {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| "mailbox".into())
}

/// glibc keeps freed memory inside its heaps; `malloc_trim` gives the free pages back.
pub fn trim_heap() -> bool {
    #[cfg(target_env = "gnu")]
    // SAFETY: a plain call; glibc locks each heap while it trims it.
    unsafe {
        libc::malloc_trim(0);
    }
    cfg!(target_env = "gnu")
}

/// The proportional set (PSS) from `/proc`: shared pages count once over the processes
/// that share them.
pub fn memory_mb() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    let kb: u64 = text
        .lines()
        .find_map(|l| l.strip_prefix("Pss:"))?
        .trim()
        .trim_end_matches("kB")
        .trim()
        .parse()
        .ok()?;
    Some(kb / 1024)
}

/// Nice 19 and the idle I/O class, for the calling thread only.
pub fn lower_priority() {
    // SAFETY: plain syscalls on this thread's own id.
    unsafe {
        let tid = libc::gettid() as libc::id_t;
        libc::setpriority(libc::PRIO_PROCESS, tid, 19);
        const IOPRIO_WHO_PROCESS: libc::c_long = 1;
        const IOPRIO_CLASS_IDLE: libc::c_long = 3;
        libc::syscall(
            libc::SYS_ioprio_set,
            IOPRIO_WHO_PROCESS,
            tid as libc::c_long,
            IOPRIO_CLASS_IDLE << 13,
        );
    }
}

/// Whether a desktop floats its windows and gives each a title bar, by its names in
/// `XDG_CURRENT_DESKTOP` (`ubuntu:GNOME`).
fn floats_windows(names: &str) -> bool {
    const FLOATING: [&str; 16] = [
        "gnome",
        "gnome-classic",
        "kde",
        "x-cinnamon",
        "cinnamon",
        "xfce",
        "mate",
        "budgie",
        "pantheon",
        "unity",
        "cosmic",
        "lxqt",
        "lxde",
        "deepin",
        "dde",
        "enlightenment",
    ];
    names
        .split(':')
        .any(|name| FLOATING.contains(&name.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_monitors_show_mailbox() {
        name_process();
        let name = std::fs::read_to_string("/proc/thread-self/comm").unwrap();
        assert_eq!(name.trim_end(), "mailbox");
    }

    #[test]
    fn the_app_draws_the_frame_only_where_windows_float() {
        for names in [
            "GNOME",
            "ubuntu:GNOME",
            "KDE",
            "X-Cinnamon",
            "Budgie:GNOME",
            "XFCE",
        ] {
            assert!(floats_windows(names), "{names}");
        }
        for names in ["Hyprland", "sway", "niri", "i3", "sway:wlroots", ""] {
            assert!(!floats_windows(names), "{names}");
        }
    }
}
