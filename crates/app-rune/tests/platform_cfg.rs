//! Platform code lives in platform modules. A `target_os` cfg outside them is easy to leave
//! behind and fails only on another system. This test walks the Rune app and desktop crates and
//! fails on every `target_os` cfg outside the allowed files.

use std::path::{Path, PathBuf};

const APP_ALLOWED: &[&str] = &["platform/"];
const DESKTOP_ALLOWED: &[&str] = &["lib.rs", "notifications.rs"];

#[test]
fn target_os_cfgs_are_in_platform_modules() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut strays = Vec::new();
    strays.extend(stray_cfgs(&crates.join("app-rune/src"), APP_ALLOWED));
    strays.extend(stray_cfgs(&crates.join("desktop/src"), DESKTOP_ALLOWED));
    assert!(
        strays.is_empty(),
        "target_os cfgs outside the platform modules:\n{}",
        strays.join("\n")
    );
}

fn stray_cfgs(src: &Path, allowed: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for file in rust_files(src) {
        let relative = file.strip_prefix(src).unwrap().to_string_lossy().into_owned();
        let is_allowed = |entry: &&str| match entry.strip_suffix('/') {
            Some(folder) => {
                relative.starts_with(folder) && relative[folder.len()..].starts_with('/')
            }
            None => *entry == relative,
        };
        if allowed.iter().any(is_allowed) {
            continue;
        }
        let text = std::fs::read_to_string(&file).unwrap();
        for (index, line) in text.lines().enumerate() {
            let code = line.split("//").next().unwrap_or_default();
            if code.contains("target_os") {
                found.push(format!("{relative}:{}: {}", index + 1, line.trim()));
            }
        }
    }
    found
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}
