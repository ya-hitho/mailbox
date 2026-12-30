//! Attachment rules shared by the app core and the QML bridge.

use std::sync::OnceLock;
use std::time::Duration;

use mailbox_sync::safe_name;

/// File types that the desktop runs as programs, installs or follows to a program when it opens
/// them. One list for every system: a file saved on one can go to another.
const PROGRAMS: &[&str] = &[
    // Scripts, with an interpreter on any system.
    "sh", "bash", "zsh", "fish", "csh", "tcsh", "ksh",
    "py", "pyw", "pyc", "pyz", "pyzw",
    "pl", "rb", "php", "lua", "js", "mjs", "jar", "jnlp",
    // Linux: launchers, programs and packages.
    "desktop", "appimage", "run", "bin", "deb", "rpm", "snap", "flatpak",
    "flatpakref", "flatpakrepo",
    // Windows: programs and libraries.
    "exe", "com", "scr", "pif", "cpl", "dll", "ocx", "sys", "xll", "gadget",
    // Windows: scripts, and files that carry a command.
    "bat", "cmd", "ps1", "ps1xml", "psm1", "psd1", "vb", "vbs", "vbe", "jse",
    "ws", "wsf", "wsh", "wsc", "sct", "hta", "chm", "msc", "reg", "inf",
    // Windows: shortcuts and files that point the shell at a program or a server.
    "lnk", "url", "website", "scf", "appref-ms", "library-ms", "search-ms",
    "searchconnector-ms", "settingcontent-ms", "rdp",
    // Windows: installers and troubleshooting packages.
    "msi", "msp", "mst", "msix", "msixbundle", "appx", "appxbundle",
    "appinstaller", "application", "diagcab", "diagcfg", "diagpkg",
    // macOS: programs, scripts and automations.
    "app", "command", "tool", "terminal", "scpt", "scptd", "applescript",
    "osax", "action", "workflow", "shortcut", "saver", "prefpane",
    // macOS: installers, profiles and links that can start a local program.
    "pkg", "mpkg", "mobileconfig", "configprofile", "inetloc", "fileloc",
    "webloc",
    // Disk images: what is inside opens outside the checks for downloaded files.
    "dmg", "iso", "img", "vhd", "vhdx",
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
            "invoice.pdf.lnk",
            "Invoice.LNK . ",
            "site.url",
            "form.hta",
            "a.wsf",
            "a.jse",
            "a.vbe",
            "a.pif",
            "a.cpl",
            "a.msc",
            "a.reg",
            "a.inf",
            "a.msix",
            "a.pyw",
            "a.library-ms",
            "notes.command",
            "a.tool",
            "a.terminal",
            "update.pkg",
            "a.dmg",
            "a.inetloc",
            "a.scpt",
            "a.workflow",
        ] {
            assert!(runs_code(name), "{name}");
        }
        for name in [
            "itinerary.pdf",
            "photo.jpeg",
            "contract.docx",
            "invite.ics",
            "photos.zip",
            "page.html",
            "lnk",
            "a.lnk.pdf",
            "README",
            "sh",
            "a.shx",
        ] {
            assert!(!runs_code(name), "{name}");
        }
    }
}
