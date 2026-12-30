//! Icons from `crates/tokens/data/icons.js` (the Mailbox UI icon table).
//!
//! Icons are parsed once and cached as owned Rune SVG icons, so views do not parse or allocate
//! an SVG per frame. Missing names draw a neutral placeholder dot instead of panicking.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use rune::{el, Color, El, OwnedIcon};

static ICONS: OnceLock<HashMap<String, OwnedIcon>> = OnceLock::new();

fn table() -> &'static HashMap<String, OwnedIcon> {
    ICONS.get_or_init(|| {
        let source = include_str!("../../tokens/data/icons.js");
        let parsed = mailbox_tokens::icons::parse(source).unwrap_or_default();
        parsed
            .into_iter()
            .map(|item| {
                let stroke_width = match item.name.as_str() {
                    "more" => 3.0,
                    "grip-vertical" => 2.6,
                    _ => 1.75,
                };
                let filled = item.name == "star-fill"
                    || item.name == "play"
                    || item.name == "pause"
                    || item.name.ends_with("-fill");
                let paths = item
                    .paths
                    .iter()
                    .map(|d| format!("<path d=\"{d}\"/>"))
                    .collect::<String>();
                let body = if filled {
                    format!(
                        "<svg viewBox=\"0 0 24 24\" fill=\"currentColor\">{paths}</svg>"
                    )
                } else {
                    format!(
                        "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"{stroke_width}\" stroke-linecap=\"round\" stroke-linejoin=\"round\">{paths}</svg>"
                    )
                };
                let owned = OwnedIcon::svg(format!("mailbox-{}", item.name), body);
                (item.name, owned)
            })
            .collect()
    })
}

/// A cached icon handle by its `icons.js` name (for example `"inbox"`, `"star-fill"`).
pub fn owned(name: &str) -> Option<OwnedIcon> {
    table().get(name).cloned()
}

/// Returns true when `icons.js` contains `name`.
pub fn exists(name: &str) -> bool {
    table().contains_key(name)
}

/// Draws an icon at `size` points with `color`. Unknown names draw a muted dot placeholder.
pub fn icon(name: &str, size: f32, color: Color) -> El {
    match owned(name) {
        Some(owned) => rune::icon(owned, size).color(color),
        None => rune::el()
            .size(size, size)
            .radius(size * 0.5)
            .fill(color.alpha(0.35)),
    }
}


/// An arbitrary Lucide path from Mailbox's bundled icon library, cached by name.
/// Used for account icons, where each account can choose any icon in the library.
pub fn lucide_path(name: &str, path: &str, size: f32, color: Color) -> El {
    if path.trim().is_empty() {
        return el().size(size, size).radius(size * 0.5).fill(color.alpha(0.35));
    }
    static LUCIDE: OnceLock<Mutex<HashMap<String, OwnedIcon>>> = OnceLock::new();
    let cache = LUCIDE.get_or_init(|| Mutex::new(HashMap::new()));
    let key = format!("lucide-{name}");
    let owned = {
        let mut guard = cache.lock().expect("lucide icon cache");
        guard
            .entry(key.clone())
            .or_insert_with(|| {
                let body = format!(
                    "<svg viewBox=\"0 0 24 24\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"2\" stroke-linecap=\"round\" stroke-linejoin=\"round\"><path d=\"{path}\"/></svg>"
                );
                OwnedIcon::svg(format!("mailbox-{key}"), body)
            })
            .clone()
    };
    rune::icon(owned, size).color(color)
}
