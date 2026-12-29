//! What a person attaches to a bug report: the log files, the crash reports and the hang
//! reports with their stacks, in the profile's logs folder (`mailbox_core::profile::logs`), without personal data.
//! docs/adr/0018, docs/bug-report.md.

mod crash;
mod hang;
mod logger;
mod qt;
pub mod redact;
mod stacks;

pub use stacks::{native_stack, run_started};

use std::ffi::{CStr, c_char};
use std::path::Path;

use mailbox_core::profile;
use mailbox_desktop::info;

unsafe extern "C" {
    /// Qt's runtime version (`qtversion.h`, `extern "C"` in a Qt without a namespace).
    fn qVersion() -> *const c_char;
}

/// The app's start: the logger (stderr and the log file), the crash report hook, the stack of a
/// fatal signal, and a note of the crash reports since the last start. Call it first in `main`.
pub fn start() {
    let dir = profile::logs();
    logger::init(Some(&dir));
    qt::install();
    let system = system();
    log::info!("{}", system.trim_end().replace('\n', "; "));
    crash::install_hook(dir.clone(), system);
    stacks::start(&dir);
    crash::note_earlier(&dir);
    stacks::note_earlier(&dir);
}

/// A release build made by `scripts/package-local.sh` sets the version; a development build does
/// not.
pub fn is_release_tarball() -> bool {
    option_env!("MAILBOX_VERSION").is_some()
}

/// The clean end of a run.
pub fn ended() {
    stacks::ended(&profile::logs());
}

/// Writes a hang report with the GUI thread's stack when the window stops answering. Call after
/// the QGuiApplication exists, from the GUI thread.
pub fn watch_hangs() {
    if let Err(e) = mailbox_crash::watch_thread() {
        log::warn!("hang reports without a stack: {e}");
    }
    hang::start(profile::logs(), system());
}

/// The logger on stderr only, for the tool binaries (captures, benchmarks).
pub fn start_stderr() {
    logger::init(None);
}

/// The version and the system, one `name: value` line each, for the log and crash reports.
fn system() -> String {
    let profile = if profile::RELEASE {
        "release"
    } else {
        profile::NAME
    };
    let install = if is_release_tarball() {
        "release tarball"
    } else {
        "source build"
    };
    let (desktop, session) = info::desktop_session();
    format!(
        "version: Mailbox {} ({profile} profile, {install})\n\
         os: {}; {}\n\
         qt: {}\n\
         desktop: {desktop} ({session})\n",
        mailbox_core::version(),
        info::os_name(),
        kernel(),
        qt_version(),
    )
}

/// The logs folder as a person types it (`~/.mailbox/logs`).
pub fn logs_folder() -> String {
    typed_path(&profile::logs())
}

/// A path as a person types it: the home folder is `~`.
pub fn typed_path(path: &Path) -> String {
    std::env::home_dir()
        .and_then(|home| {
            path.strip_prefix(home)
                .ok()
                .map(|rest| format!("~/{}", rest.display()))
        })
        .unwrap_or_else(|| path.display().to_string())
}

/// The kernel's name, release and machine, as `uname -srm` prints them.
#[cfg(unix)]
fn kernel() -> String {
    // SAFETY: `uname` fills the zeroed struct; each field is a NUL-terminated string.
    unsafe {
        let mut name: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut name) != 0 {
            return std::env::consts::ARCH.into();
        }
        let field = |f: &[c_char]| CStr::from_ptr(f.as_ptr()).to_string_lossy().into_owned();
        format!(
            "{} {} {}",
            field(&name.sysname),
            field(&name.release),
            field(&name.machine)
        )
    }
}

pub fn qt_version() -> String {
    // SAFETY: Qt returns a static NUL-terminated string.
    unsafe { CStr::from_ptr(qVersion()) }
        .to_string_lossy()
        .into_owned()
}

/// Qt 6.8 to 6.12.1 can destroy the JavaScript wrapper of a live object during an incremental
/// QML garbage collection (QTBUG-152364), which shows as "Cannot find member data" or a live
/// function reading as undefined. Turn the incremental collector off for those Qt versions unless
/// the user already set a numeric `QV4_GC_TIMELIMIT`.
pub fn apply_qml_runtime_fixes() {
    apply_qml_runtime_fixes_for(&qt_version());
}

fn apply_qml_runtime_fixes_for(version: &str) {
    if !qml_gc_needs_full_collection(version) {
        return;
    }
    let user_set = std::env::var("QV4_GC_TIMELIMIT")
        .ok()
        .is_some_and(|value| value.trim().parse::<f64>().is_ok());
    if !user_set {
        // SAFETY: called on the main thread before QGuiApplication or any QML engine starts.
        unsafe { std::env::set_var("QV4_GC_TIMELIMIT", "0") };
    }
}

fn qml_gc_needs_full_collection(version: &str) -> bool {
    let mut parts = version.split(|c: char| !c.is_ascii_digit());
    let major = parts.next().and_then(|p| p.parse::<u32>().ok());
    let minor = parts.next().and_then(|p| p.parse::<u32>().ok());
    let patch = parts.next().and_then(|p| p.parse::<u32>().ok());
    match (major, minor, patch) {
        (Some(major), Some(minor), Some(patch)) => {
            (major, minor) >= (6, 8) && (major, minor, patch) < (6, 12, 2)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::qml_gc_needs_full_collection;

    #[test]
    fn qml_gc_fix_covers_qt_6_8_to_6_12_1_only() {
        for version in ["6.8.0", "6.11.3", "6.12.0", "6.12.1"] {
            assert!(qml_gc_needs_full_collection(version), "{version}");
        }
        for version in ["6.7.9", "6.12.2", "6.13.0", "7.0.0", "unknown"] {
            assert!(!qml_gc_needs_full_collection(version), "{version}");
        }
    }
}
