//! The launcher files of a dev profile: the desktop entry, the D-Bus service file and the dev
//! icon. Release installs write their launcher files from `scripts/install-local.sh`.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use mailbox_core::profile;
use mailbox_desktop::notifications::APP_ID;

const DESKTOP_ENTRY: &str = include_str!("../../../../desktop/data/email.mailbox.Mailbox.desktop");

#[derive(Debug, PartialEq, Eq)]
pub enum Integration {
    Done,
    Failed,
}

/// Desktop caches and services to refresh after writing the launcher files.
#[derive(Debug, Default, PartialEq, Eq)]
struct Refresh {
    dbus_service: bool,
    icons: bool,
    desktop_database: bool,
}

impl Refresh {
    fn is_empty(&self) -> bool {
        !self.dbus_service && !self.icons && !self.desktop_database
    }
}

/// Installs the launcher files of the program at `path` in `data_home`: the desktop entry, the
/// D-Bus service file and `icons` (paths relative to `icons/hicolor`).
pub fn install(
    path: &Path,
    icons: impl Iterator<Item = (PathBuf, Vec<u8>)>,
    data_home: &Path,
) -> Integration {
    let Some(path) = path.to_str().filter(|p| quotable(p)) else {
        log::warn!(
            "the program's path has a character that a desktop entry cannot hold \
             (\" ` $ \\ % or a line break); move it to get a launcher entry: {}",
            path.display()
        );
        return Integration::Failed;
    };
    let entry_path = data_home.join(format!("applications/{APP_ID}.desktop"));
    let hicolor = data_home.join("icons/hicolor");
    let service_path = data_home.join(format!("dbus-1/services/{APP_ID}.service"));
    let service = format!("[D-BUS Service]\nName={APP_ID}\nExec=\"{path}\" --background\n");
    let entry = desktop_entry(path);

    let mut outcome = Integration::Done;
    let mut icons_changed = false;
    let mut installed_icons = Vec::new();
    for (rel, bytes) in icons {
        let file = hicolor.join(rel);
        match write_if_changed(&file, &bytes) {
            Ok(wrote) => {
                icons_changed |= wrote;
                installed_icons.push(file);
            }
            Err(e) => {
                log::warn!("cannot write {}: {e}", file.display());
                outcome = Integration::Failed;
            }
        }
    }

    let service_changed = match write_if_changed(&service_path, service.as_bytes()) {
        Ok(wrote) => wrote,
        Err(e) => {
            log::warn!("cannot write {}: {e}", service_path.display());
            outcome = Integration::Failed;
            false
        }
    };
    let entry_changed = match write_if_changed(&entry_path, entry.as_bytes()) {
        Ok(wrote) => wrote,
        Err(e) => {
            log::warn!("cannot write {}: {e}", entry_path.display());
            outcome = Integration::Failed;
            false
        }
    };
    let refresh = Refresh {
        dbus_service: service_changed,
        icons: !installed_icons.is_empty()
            && (icons_changed || icon_cache_is_stale(&hicolor, &installed_icons)),
        desktop_database: entry_changed,
    };
    if !refresh.is_empty() {
        let data_home = data_home.to_owned();
        std::thread::spawn(move || refresh_desktop(&data_home, refresh));
    }
    outcome
}

fn refresh_desktop(data_home: &Path, refresh: Refresh) {
    if refresh.dbus_service {
        if let Err(e) = mailbox_desktop::linux::application::reload_service_files() {
            log::warn!("cannot reload the D-Bus session bus: {e}");
        }
    }
    if refresh.icons {
        refresh_icon_cache(&data_home.join("icons/hicolor"));
    }
    if refresh.desktop_database {
        index_handlers(&data_home.join("applications"));
    }
}

fn icon_cache_is_stale(hicolor: &Path, icons: &[PathBuf]) -> bool {
    let Ok(cache_mtime) = fs::metadata(hicolor.join("icon-theme.cache")).and_then(|m| m.modified())
    else {
        return false;
    };
    let dir_mtime = fs::metadata(hicolor).and_then(|m| m.modified()).ok();
    if dir_mtime.is_some_and(|dir| whole_secs(dir) > whole_secs(cache_mtime)) {
        return false;
    }
    icons.iter().any(|icon| {
        fs::metadata(icon)
            .and_then(|m| m.modified())
            .is_ok_and(|mtime| mtime > cache_mtime)
    })
}

fn whole_secs(time: SystemTime) -> u64 {
    time.duration_since(SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn refresh_icon_cache(hicolor: &Path) {
    let cache = hicolor.join("icon-theme.cache");
    if let Ok(cache_mtime) = fs::metadata(&cache).and_then(|m| m.modified()) {
        let args = [
            OsStr::new("-f"),
            OsStr::new("-t"),
            OsStr::new("-q"),
            hicolor.as_os_str(),
        ];
        let rebuilt = ["gtk-update-icon-cache", "gtk4-update-icon-cache"]
            .into_iter()
            .any(|tool| run_tool(tool, &args));
        if !rebuilt {
            let target = SystemTime::now().max(cache_mtime + Duration::from_secs(1));
            touch_dir(hicolor, target);
        }
    } else if hicolor.is_dir() {
        touch_dir(hicolor, SystemTime::now());
    }
}

fn index_handlers(applications: &Path) {
    let _ = run_tool("update-desktop-database", &[applications.as_os_str()]);
}

fn run_tool(program: &str, args: &[&OsStr]) -> bool {
    std::process::Command::new(program)
        .args(args)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn touch_dir(dir: &Path, time: SystemTime) {
    let result = fs::File::open(dir).and_then(|f| f.set_modified(time));
    if let Err(e) = result {
        log::warn!("cannot update timestamp of {}: {e}", dir.display());
    }
}

/// The installed desktop entry, with each `Exec=mailbox` naming the program, and the profile's
/// icon. A dev profile's name says which profile it is ("Mailbox (Devel)").
fn desktop_entry(path: &str) -> String {
    let mut out = String::new();
    for line in DESKTOP_ENTRY.lines() {
        match line.strip_prefix("Exec=mailbox") {
            Some(args) => {
                let (args, link) = match args.strip_suffix(" %u") {
                    Some(args) => (args, " %u"),
                    None => (args, ""),
                };
                let links = if link.is_empty() {
                    ""
                } else {
                    " \\\\\"\\\\$@\\\\\""
                };
                let bus = match args {
                    "" => Some(format!("launch {APP_ID}{links}")),
                    " --compose" => Some(format!("action {APP_ID} compose")),
                    _ => None,
                };
                out.push_str(&match bus {
                    Some(bus) => format!(
                        "Exec=sh -c \"gapplication {bus} 2>/dev/null || exec \\\\\"\\\\$0\\\\\"{args}{links}\" \"{path}\"{link}"
                    ),
                    None => format!("Exec=\"{path}\"{args}{link}"),
                });
            }
            None if line == "Name=Mailbox" && !profile::RELEASE => {
                out.push_str(&format!("Name=Mailbox ({})", profile::NAME));
            }
            None if line.starts_with("Icon=") => out.push_str(&format!("Icon={APP_ID}")),
            None if line.starts_with("MimeType=") => out.push_str(&line.replace(
                "x-scheme-handler/mailbox;",
                &format!("x-scheme-handler/{};", profile::URL_SCHEME),
            )),
            None => out.push_str(line),
        }
        out.push('\n');
        if line == "[Desktop Entry]" {
            out.push_str(&format!("TryExec={path}\n"));
        }
    }
    out
}

/// A path that fits in double quotes in a desktop entry and a D-Bus service file without escapes.
fn quotable(path: &str) -> bool {
    !path.contains(['"', '`', '$', '\\', '%', '\n', '\r'])
}

/// Writes through a temporary file and a rename, so a cut leaves the old file or the new one.
/// `true` when it wrote.
fn write_if_changed(file: &Path, bytes: &[u8]) -> io::Result<bool> {
    if fs::read(file).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    fs::create_dir_all(file.parent().expect("a file in a folder"))?;
    let tmp = file.with_extension("mailbox-tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, file)?;
    Ok(true)
}
