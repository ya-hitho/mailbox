//! Theme files in the profile's `themes/` folder, without Qt.
//!
//! The editor logic lives in [`crate::theme_editor`] and the engine in `mailbox-tokens`; this
//! module owns the file names, reading, saving, removing and importing theme files.

use std::path::{Path, PathBuf};

use mailbox_tokens::{Error, Tokens, theme, theme::Theme};
use serde_json::{Value, json};

/// The color token names a theme may set.
pub fn color_names(tokens: &Tokens) -> Vec<String> {
    tokens.color.tokens.iter().map(|t| t.name.clone()).collect()
}

/// Where the person's themes live: `themes/` in the profile's home folder.
pub fn dir(home: &Path) -> PathBuf {
    home.join("themes")
}

/// A file name for a new theme: its name in lowercase letters and digits, and a short suffix so
/// two themes with one name do not share a file.
pub fn new_id(name: &str) -> String {
    let slug: String = name
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
        .unwrap_or_default();
    format!(
        "{}-{:06x}",
        if slug.is_empty() { "theme" } else { &slug },
        nonce & 0xff_ffff
    )
}

/// A custom id that names a file inside `dir(home)` and nothing else.
pub fn custom_path(home: &Path, id: &str) -> Result<PathBuf, Error> {
    let id = id.strip_prefix("custom:").unwrap_or(id);
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return Err(Error::new("not a theme id"));
    }
    Ok(dir(home).join(format!("{id}.mailbox-theme")))
}

/// One personal theme file.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomTheme {
    /// `custom:<file stem>`
    pub id: String,
    pub name: String,
    pub origin: String,
    pub theme: Theme,
}

/// The person's theme files, sorted by name. Broken files are skipped.
pub fn list_custom(home: &Path, known: &[String]) -> Vec<CustomTheme> {
    let known = known_refs(known);
    let mut out: Vec<CustomTheme> = std::fs::read_dir(dir(home))
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "mailbox-theme")
        })
        .filter_map(|entry| {
            let text = std::fs::read_to_string(entry.path()).ok()?;
            let id = entry.path().file_stem()?.to_string_lossy().into_owned();
            let (theme, _) = theme::read(&text, &known).ok()?;
            let origin = theme
                .author
                .as_deref()
                .map(|author| format!("By {author}"))
                .unwrap_or_else(|| "Made by you".into());
            Some(CustomTheme {
                id: format!("custom:{id}"),
                name: theme.name.clone(),
                origin,
                theme,
            })
        })
        .collect();
    out.sort_by_key(|entry| entry.name.to_lowercase());
    out
}

fn known_refs(names: &[String]) -> Vec<&str> {
    names.iter().map(String::as_str).collect()
}

/// Reads a theme file's text (unknown color names are left out).
pub fn read_text(text: &str, known: &[String]) -> Result<Theme, Error> {
    let known = known_refs(known);
    theme::read(text, &known).map(|(theme, _)| theme)
}

/// Reads a local theme file, enforcing the size limit and the file kind.
pub fn read_file(path: &Path, known: &[String]) -> Result<Theme, Error> {
    let bytes = std::fs::metadata(path).map_err(|_| Error::new("The file does not open."))?;
    if bytes.len() as usize > theme::MAX_FILE_BYTES {
        return Err(Error::new("The file is larger than 64 KB."));
    }
    if path.extension().is_none_or(|extension| extension != "mailbox-theme") {
        return Err(Error::new("The file is not a Mailbox theme."));
    }
    let text = std::fs::read_to_string(path).map_err(|_| Error::new("The file is not a theme."))?;
    read_text(&text, known)
}

/// Parses theme text as an import: a Mailbox theme file or an app theme converted by the engine.
pub fn import_text(
    text: &str,
    name: &str,
    known: &[String],
) -> Result<mailbox_tokens::import::Imported, Error> {
    let known = known_refs(known);
    mailbox_tokens::import::import(text, name, &known)
}

/// Writes a personal theme: to `id`'s file, or a new file. Returns its id (`custom:…`).
pub fn save_custom(home: &Path, id: Option<&str>, theme: &Theme) -> Result<String, Error> {
    let id = match id {
        Some(id) => id.strip_prefix("custom:").unwrap_or(id).to_string(),
        None => new_id(&theme.name),
    };
    let path = custom_path(home, &id)?;
    std::fs::create_dir_all(dir(home)).map_err(|error| Error::new(error.to_string()))?;
    write(&path, &theme.to_json()).map_err(|error| Error::new(error.to_string()))?;
    Ok(format!("custom:{id}"))
}

/// Writes a theme file in one step: a crash or a full disk leaves the old file. A link, as dotfiles
/// tools make them, stays and its file gets the text; a file that exists keeps its mode.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    use std::io::Write;
    let path = &link_target(path);
    let folder = path.parent().unwrap_or(Path::new("."));
    std::fs::create_dir_all(folder)?;
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() ^ d.as_secs() as u32)
        .unwrap_or_default();
    let mut attempt = 0u32;
    let (mut file, temp) = loop {
        let name = format!(
            ".{}.{}.{}.{}.tmp",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("theme"),
            std::process::id(),
            nonce,
            attempt
        );
        let temp = folder.join(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (file, temp),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && attempt < 100 => {
                attempt += 1;
                continue;
            }
            Err(e) => return Err(e),
        }
    };
    let result = (|| -> std::io::Result<()> {
        file.write_all(text.as_bytes())?;
        if let Ok(old) = std::fs::metadata(path) {
            file.set_permissions(old.permissions())?;
        }
        file.sync_all()?;
        drop(file);
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

/// The file that a link, or a link to a link, names, also when that file is not there yet.
fn link_target(path: &Path) -> PathBuf {
    let mut path = path.to_path_buf();
    for _ in 0..40 {
        let Ok(target) = std::fs::read_link(&path) else {
            break;
        };
        path = path.parent().unwrap_or(Path::new(".")).join(target);
    }
    path
}

/// Removes a personal theme file.
pub fn remove_custom(home: &Path, id: &str) -> Result<(), Error> {
    std::fs::remove_file(custom_path(home, id)?).map_err(|error| Error::new(error.to_string()))
}

/// The file text of a stock or personal theme.
pub fn theme_text(home: &Path, id: &str) -> Result<String, Error> {
    match id.strip_prefix("stock:") {
        Some(stock_id) => mailbox_tokens::stock::ALL
            .iter()
            .find(|stock| stock.id == stock_id)
            .ok_or_else(|| Error::new("no such theme"))?
            .theme()
            .map(|theme| theme.to_json()),
        None => std::fs::read_to_string(custom_path(home, id)?)
            .map_err(|_| Error::new("The theme is gone.")),
    }
}

/// The picker list JSON: the stock themes, then the person's themes by name.
pub fn list_json(tokens: &Tokens, home: &Path) -> Value {
    let names = color_names(tokens);
    let known = known_refs(&names);
    let entry = |id: &str, kind: &str, origin: &str, theme: &Theme| -> Result<Value, Error> {
        let made = theme::theme_json(tokens, theme)?;
        Ok(json!({
            "id": id, "kind": kind, "name": theme.name, "origin": origin,
            "theme": theme.to_json(), "dark": made["dark"], "light": made["light"],
        }))
    };
    let mut out = Vec::new();
    for stock in mailbox_tokens::stock::ALL {
        let Ok(theme) = stock.theme() else { continue };
        match entry(&format!("stock:{}", stock.id), "stock", stock.flavors, &theme) {
            Ok(value) => out.push(value),
            Err(error) => log::warn!("stock theme {}: {error}", stock.id),
        }
    }
    for custom in list_custom(home, &names) {
        match entry(&custom.id, "custom", &custom.origin, &custom.theme) {
            Ok(value) => out.push(value),
            Err(error) => log::warn!("theme {}: {error}", custom.id),
        }
    }
    let _ = known;
    Value::Array(out)
}

/// The audit failures of both versions of `theme`, prefixed with the scheme.
pub fn audit_fails(theme: &Theme, tokens: &Tokens) -> Result<Vec<String>, Error> {
    let mut out = Vec::new();
    for scheme in mailbox_tokens::system::Scheme::ALL {
        let made = theme::make(tokens, scheme, &theme.seed(scheme))?;
        out.extend(
            made.fails
                .into_iter()
                .map(|failure| format!("{}: {failure}", theme::scheme_key(scheme))),
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_name_only_files_in_the_themes_folder() {
        let home = Path::new("/tmp/home");
        assert!(custom_path(home, "moss-1a2b3c").is_ok());
        assert!(custom_path(home, "custom:moss-1a2b3c").is_ok());
        for bad in ["", "../x", "a/b", "x.y", "custom:", "a b"] {
            assert!(custom_path(home, bad).is_err(), "{bad}");
        }
        let id = new_id("Ros\u{e9} Pine / Dawn!");
        assert!(id.starts_with("ros-pine-dawn-"), "{id}");
        assert!(custom_path(home, &id).is_ok());
        assert!(new_id("!!!").starts_with("theme-"));
    }

    #[cfg(unix)]
    #[test]
    fn a_linked_theme_file_keeps_its_link_and_its_mode() {
        use std::os::unix::fs::{PermissionsExt, symlink};
        let folder = tempfile::tempdir().unwrap();
        let (dotfiles, themes) = (folder.path().join("dotfiles"), folder.path().join("themes"));
        for f in [&dotfiles, &themes] {
            std::fs::create_dir(f).unwrap();
        }
        let file = dotfiles.join("moss.json");
        std::fs::write(&file, "old").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o640)).unwrap();
        symlink("../dotfiles/moss.json", themes.join("real.json")).unwrap();
        symlink("real.json", themes.join("moss.json")).unwrap();
        symlink("../dotfiles/new.json", themes.join("new.json")).unwrap();
        for name in ["moss.json", "new.json"] {
            write(&themes.join(name), "new").unwrap();
            assert!(themes.join(name).is_symlink(), "{name}");
            assert_eq!(std::fs::read_to_string(dotfiles.join(name)).unwrap(), "new");
        }
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o640);
    }

    #[test]
    fn saves_and_reads_a_personal_theme() {
        let home = tempfile::tempdir().expect("tempdir");
        let tokens = mailbox_tokens::bundled();
        let stock = mailbox_tokens::stock::ALL
            .iter()
            .find_map(|stock| stock.theme().ok())
            .expect("a stock theme");
        let id = save_custom(home.path(), None, &stock).expect("save");
        assert!(id.starts_with("custom:"));
        let text = theme_text(home.path(), &id).expect("read");
        let parsed = read_text(&text, &color_names(&tokens)).expect("parse");
        assert_eq!(parsed.name, stock.name);
        let listed = list_custom(home.path(), &color_names(&tokens));
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, id);
        remove_custom(home.path(), &id).expect("remove");
        assert!(list_custom(home.path(), &color_names(&tokens)).is_empty());
    }
}
