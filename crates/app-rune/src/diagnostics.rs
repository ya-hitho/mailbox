//! Logs, crash reports and native stacks for the Rune app, without personal data.
//! docs/adr/0018, docs/bug-report.md.

mod crash;
mod logger;
pub mod redact;
mod stacks;

pub use stacks::{native_stack, run_started};

use std::path::Path;

use mailbox_core::profile;
use mailbox_desktop::info;

/// Starts the logger (stderr and the profile log file), the panic report hook, the fatal
/// signal stack writer and notes the crash reports since the last start.
pub fn start() {
    let dir = profile::logs();
    logger::init(Some(&dir));
    let system = system();
    log::info!("{}", system.trim_end().replace('\n', "; "));
    crash::install_hook(dir.clone(), system);
    stacks::start(&dir);
    crash::note_earlier(&dir);
    stacks::note_earlier(&dir);
}

/// Prints one line with the process age when `MAILBOX_LAUNCH_TRACE` is set.
pub fn startup_trace(stage: &str) {
    if std::env::var_os("MAILBOX_LAUNCH_TRACE").is_none() {
        return;
    }
    let ms = rune::process_age().map_or(0.0, |d| d.as_secs_f64() * 1000.0);
    eprintln!("mailbox startup {ms:8.2} ms: {stage}");
}

/// The clean end of a run.
pub fn ended() {
    stacks::ended(&profile::logs());
}

/// The logger on stderr only, for tools.
pub fn start_stderr() {
    logger::init(None);
}

/// The version and the system, one `name: value` line each.
fn system() -> String {
    let profile = if profile::RELEASE {
        "release"
    } else {
        profile::NAME
    };
    let install = if option_env!("MAILBOX_VERSION").is_some() {
        "release tarball"
    } else {
        "source build"
    };
    let (desktop, session) = info::desktop_session();
    let os = info::os_name();
    let kernel = info::os_version().unwrap_or_else(|| "unknown".into());
    format!(
        "version: Mailbox {} ({profile} profile, {install})\n\
         os: {os}; {kernel}\n\
         ui: Rune\n\
         desktop: {desktop}; {session}\n\
         logs: {}",
        mailbox_core::version(),
        profile::logs().display()
    )
}

/// Writes a hang report when the UI thread's heartbeat stops, from a watch thread.
pub fn watch_hangs() {
    if let Err(error) = mailbox_crash::watch_thread() {
        log::warn!("hang reports without a stack: {error}");
    }
}

/// Keeps the watchdog import visible for callers that only need the thread watch.
pub fn _heartbeat(_: &Path) {}
