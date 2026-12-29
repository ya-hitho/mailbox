use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use mailbox_app_core::profile::{LockError, ProfileLock};

/// Child-process body for the cross-process tests. Does nothing when run as a normal test.
#[test]
fn helper_holds_lock() {
    let Some(home) = std::env::var_os("PROFILE_LOCK_HELPER_HOME") else {
        return;
    };
    let home = PathBuf::from(home);
    let _lock = ProfileLock::acquire(&home).unwrap();
    println!("LOCKED");
    std::io::stdout().flush().unwrap();
    let mut line = String::new();
    let _ = std::io::stdin().read_line(&mut line);
}

fn spawn_helper(
    home: &std::path::Path,
) -> (std::process::Child, BufReader<std::process::ChildStdout>) {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "helper_holds_lock", "--nocapture"])
        .env("PROFILE_LOCK_HELPER_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    loop {
        line.clear();
        let read = reader.read_line(&mut line).unwrap();
        assert!(read > 0, "child ended before taking the lock");
        if line.contains("LOCKED") {
            break;
        }
    }
    (child, reader)
}

#[test]
fn cross_process_lock_conflicts_and_releases_on_exit() {
    let dir = tempfile::tempdir().unwrap();
    let (mut child, _stdout) = spawn_helper(dir.path());
    assert!(matches!(
        ProfileLock::acquire(dir.path()),
        Err(LockError::InUse { .. })
    ));
    drop(child.stdin.take());
    assert!(child.wait().unwrap().success());
    ProfileLock::acquire(dir.path()).unwrap();
}

#[test]
fn killed_owner_leaves_lock_recoverable() {
    let dir = tempfile::tempdir().unwrap();
    let (mut child, _stdout) = spawn_helper(dir.path());
    assert!(matches!(
        ProfileLock::acquire(dir.path()),
        Err(LockError::InUse { .. })
    ));
    child.kill().unwrap();
    let _ = child.wait();
    ProfileLock::acquire(dir.path()).unwrap();
    assert!(dir.path().join("profile.lock").exists());
}
