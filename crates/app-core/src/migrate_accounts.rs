//! Pure account-name rules shared by the account migration and Mailbox files, and the
//! toolkit-free scan of other mail apps with a hard time limit.

use std::sync::mpsc;
use std::time::Duration;

use mailbox_migrate::{FoundApp, Roots};

/// The longest a scan of other mail apps may take. A config folder on a hung network disk must
/// not hold the account wizard or app startup.
pub const SCAN_TIMEOUT: Duration = Duration::from_secs(5);

/// What one scan of other mail apps found, or why it gave no result.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanOutcome {
    /// The profiles found. Empty when the scan timed out or the home folder is unknown.
    pub apps: Vec<FoundApp>,
    /// The home folder that was scanned, for showing profile paths from `~`.
    pub home: Option<std::path::PathBuf>,
    /// True when the scan did not finish within its time limit.
    pub timed_out: bool,
}

/// Scans the roots under `roots` on a worker thread and waits at most `timeout` for it.
/// A scan that does not finish leaves its worker behind and answers empty.
pub fn scan_roots(roots: &Roots, timeout: Duration) -> ScanOutcome {
    let home = Some(roots.home.clone());
    let roots = roots.clone();
    let (sender, receiver) = mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("mailbox-scan-other-apps".into())
        .spawn(move || {
            let _ = sender.send(mailbox_migrate::scan(&roots));
        });
    if worker.is_err() {
        return ScanOutcome {
            apps: Vec::new(),
            home,
            timed_out: false,
        };
    }
    match receiver.recv_timeout(timeout) {
        Ok(apps) => ScanOutcome {
            apps,
            home,
            timed_out: false,
        },
        Err(_) => ScanOutcome {
            apps: Vec::new(),
            home,
            timed_out: true,
        },
    }
}

/// Scans the person's home folder for accounts of other mail apps. A home folder that is not
/// set or not absolute gives no apps.
pub fn scan_other_apps(timeout: Duration) -> ScanOutcome {
    match Roots::from_env() {
        Some(roots) => scan_roots(&roots, timeout),
        None => ScanOutcome::default(),
    }
}

/// The other app's label as an account name: cleaned, and not when it is only the address.
pub fn kept_label(address: &str, label: &str) -> Option<String> {
    clean(label).filter(|l| !l.eq_ignore_ascii_case(address.trim()))
}

/// The longest name the import takes, in characters.
const MAX_NAME: usize = 80;

pub fn clean(text: &str) -> Option<String> {
    let text = text
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    (!text.is_empty() && text.chars().count() <= MAX_NAME).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::Duration;

    #[test]
    fn scan_roots_finds_claws_mail_in_a_fake_home() {
        let dir = tempfile::tempdir().unwrap();
        let claws = dir.path().join(".claws-mail");
        fs::create_dir_all(&claws).unwrap();
        fs::write(
            claws.join("accountrc"),
            include_bytes!("../../migrate/tests/fixtures/real/claws/native/.claws-mail/accountrc"),
        )
        .unwrap();
        let roots = Roots::under(dir.path());
        let outcome = scan_roots(&roots, Duration::from_secs(2));
        assert!(!outcome.timed_out);
        assert_eq!(outcome.home.as_deref(), Some(dir.path()));
        let claws = outcome
            .apps
            .iter()
            .find(|app| app.app.id == "claws")
            .expect("Claws Mail profile");
        assert_eq!(claws.app.name, "Claws Mail");
        assert_eq!(claws.accounts.len(), 7);
        assert_eq!(claws.accounts[0].address, "alice@example.net");
        assert_eq!(claws.accounts[0].label, "Work");
    }

    #[test]
    fn scan_roots_with_no_other_apps_answers_empty() {
        let dir = tempfile::tempdir().unwrap();
        let outcome = scan_roots(&Roots::under(dir.path()), Duration::from_secs(2));
        assert!(!outcome.timed_out);
        assert!(outcome.apps.is_empty());
        assert_eq!(outcome.home.as_deref(), Some(dir.path()));
    }
}
