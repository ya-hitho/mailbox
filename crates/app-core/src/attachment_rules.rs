//! Attachment rules shared by the app core and the QML bridge.

use std::sync::OnceLock;
use std::time::Duration;

use mailbox_sync::safe_name;

/// File types that the desktop runs as programs (or installs) when it opens them.
const PROGRAMS: [&str; 29] = [
    "desktop",
    "sh",
    "bash",
    "zsh",
    "fish",
    "csh",
    "ksh",
    "py",
    "pl",
    "rb",
    "php",
    "lua",
    "js",
    "jar",
    "jnlp",
    "exe",
    "msi",
    "bat",
    "cmd",
    "com",
    "scr",
    "ps1",
    "vbs",
    "appimage",
    "run",
    "bin",
    "deb",
    "rpm",
    "flatpakref",
];

/// Whether a file with this name would run code when the desktop opens it. Trailing dots and
/// spaces do not hide the type ("setup.exe. " is still a program).
pub fn runs_code(name: &str) -> bool {
    let name = safe_name(name).to_ascii_lowercase();
    let name = name.trim_end_matches(|c: char| c == '.' || c.is_whitespace());
    name.rsplit_once('.')
        .is_some_and(|(_, ext)| PROGRAMS.contains(&ext))
}

static QUIET_FOR: OnceLock<fn() -> Duration> = OnceLock::new();

/// Installs the source of the time since the person's last input. The QML bridge sets it to
/// the Qt input watch; tools and tests leave it unset (never quiet).
pub fn set_quiet_source(source: fn() -> Duration) {
    let _ = QUIET_FOR.set(source);
}

/// The time since the person's last input.
pub fn quiet_for() -> Duration {
    QUIET_FOR
        .get()
        .copied()
        .map_or(Duration::ZERO, |source| source())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_not_opened_and_documents_are() {
        for name in [
            "setup.EXE",
            "run.sh",
            "evil.desktop",
            "x.AppImage",
            "a/b/c.jar ",
            "t.py",
            "s.ksh",
            "x.js",
            "app.jnlp",
            "i.php",
            "m.lua",
            "setup.exe.",
            "setup.exe . . ",
            "run.SH...",
        ] {
            assert!(runs_code(name), "{name}");
        }
        for name in [
            "itinerary.pdf",
            "photo.jpeg",
            "contract.docx",
            "README",
            "sh",
            "a.shx",
        ] {
            assert!(!runs_code(name), "{name}");
        }
    }
}
