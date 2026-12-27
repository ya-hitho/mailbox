//! The folders that every path of another app starts from. Tests give a fake home.

use std::path::{Path, PathBuf};

/// Where to look for other apps: the person's own folders, outside any sandbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub home: PathBuf,
    /// `$XDG_CONFIG_HOME`, else `~/.config`.
    pub config_home: PathBuf,
}

impl Roots {
    /// The roots of this user: `$HOME` and `$XDG_CONFIG_HOME`. `None` when the home is not set
    /// or not absolute.
    pub fn from_env() -> Option<Roots> {
        let var = |name| absolute(std::env::var_os(name).map(PathBuf::from));
        let home = var("HOME")?;
        let mut roots = Roots::under(&home);
        if let Some(config) = var("XDG_CONFIG_HOME") {
            roots.config_home = config;
        }
        Some(roots)
    }

    /// Roots under one home with the defaults, as a test sees them.
    pub fn under(home: &Path) -> Roots {
        Roots {
            home: home.to_path_buf(),
            config_home: home.join(".config"),
        }
    }
}

/// The XDG spec says a relative value is invalid and must be ignored.
fn absolute(path: Option<PathBuf>) -> Option<PathBuf> {
    path.filter(|p| p.is_absolute())
}
