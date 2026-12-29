//! Toolkit-free theme editing, importing and selection rules from `ThemeEditor.qml`,
//! `ThemeImport.qml` and `ThemeSection.qml`.
//!
//! QML keeps the visual tree, layouts, dialogs, timers, clipboard and file dialogs, focus calls,
//! localized sentences, QML item identity and the imperative calls to the theme engine. This
//! module owns the draft/source model, palette edits, fix and save plans, import naming,
//! preference and light-theme selection, delete and undo plans, and rendered theme JSON.

use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

const DEFAULT_ACCENT_L: f64 = 0.6653;
const DEFAULT_ACCENT_C: f64 = 0.1809;
const DEFAULT_ACCENT_H: f64 = 280.0;

fn parse_json(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn to_json(value: impl Serialize) -> String {
    serde_json::to_string(&value).unwrap_or_else(|_| "null".into())
}

fn has_error(answer: &Value) -> bool {
    match answer.get("error") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(false)) => false,
        Some(Value::String(text)) => !text.is_empty(),
        Some(Value::Number(number)) => number.as_f64().is_some_and(|n| n != 0.0),
        Some(_) => true,
    }
}

fn take_name_chars(text: &str) -> String {
    text.chars().take(60).collect()
}

fn fails_len(version: &Value, scheme: &str) -> usize {
    version
        .get(scheme)
        .and_then(|v| v.get("fails"))
        .and_then(Value::as_array)
        .map_or(0, Vec::len)
}

fn has_fails(theme: &Value) -> bool {
    fails_len(theme, "dark") + fails_len(theme, "light") > 0
}

/// An opaque OKLCH accent or neutral color, as the editor's draft stores it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Color {
    pub l: f64,
    pub c: f64,
    pub h: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ParsedOklch {
    l: f64,
    c: f64,
    h: f64,
    alpha: f64,
}

fn parse_qml_number(text: &str) -> Option<f64> {
    if text.is_empty()
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || b == b'.')
    {
        return None;
    }
    text.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// Parses the `oklch(L C H)` or `oklch(L C H / A)` form `Oklch.parse` accepts in QML.
fn parse_oklch(text: &str) -> Option<ParsedOklch> {
    let trimmed = text.trim();
    let inner = trimmed.strip_prefix("oklch(")?.strip_suffix(')')?;
    let (lch, alpha) = match inner.split_once('/') {
        Some((lch, alpha)) => (lch, parse_qml_number(alpha.trim())?),
        None => (inner, 1.0),
    };
    let nums: Vec<f64> = lch
        .split_whitespace()
        .map(parse_qml_number)
        .collect::<Option<Vec<_>>>()?;
    let [l, c, h]: [f64; 3] = nums.try_into().ok()?;
    Some(ParsedOklch { l, c, h, alpha })
}

fn format_oklch(l: f64, c: f64, h: f64) -> String {
    format!("oklch({l:.4} {c:.4} {h:.1})")
}

fn format_token_color(l: f64, c: f64, h: f64, alpha: f64) -> String {
    let base = format_oklch(l, c, h);
    if alpha < 1.0 {
        format!("{} / {:.2})", &base[..base.len() - 1], alpha)
    } else {
        base
    }
}

/// Converts gamma-encoded sRGB channels in 0..=1 to OKLCH, as `ThemeEditor.fromRgb` did.
pub fn from_rgb(r: f64, g: f64, b: f64) -> Color {
    let lin = |x: f64| {
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    let l_out = 0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s;
    let a = 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s;
    let bb = 0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s;
    Color {
        l: l_out,
        c: a.hypot(bb),
        h: (bb.atan2(a) * 180.0 / PI + 360.0) % 360.0,
    }
}

fn parse_hex_rgb(text: &str) -> Option<(f64, f64, f64)> {
    let hex = text.strip_prefix('#').unwrap_or(text);
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |i: usize| {
        u8::from_str_radix(&hex[i..i + 2], 16)
            .ok()
            .map(|v| f64::from(v) / 255.0)
    };
    Some((channel(0)?, channel(2)?, channel(4)?))
}

/// One version's editor seed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seed {
    pub accent: Color,
    pub tint: f64,
    pub hue: f64,
    pub same_hue: bool,
    pub ground: Option<f64>,
    #[serde(default)]
    pub tokens: Map<String, Value>,
}

/// The editor's draft: `{ name, dark: seed, light: seed }`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub name: String,
    pub dark: Seed,
    pub light: Seed,
}

fn color_from_value(value: Option<&Value>) -> Option<ParsedOklch> {
    value.and_then(Value::as_str).and_then(parse_oklch)
}

/// The editor's seed from one version of a theme file, or an empty default.
pub fn seed_from(file: &Value) -> Seed {
    let accent = color_from_value(file.get("accent"))
        .map(|c| Color {
            l: c.l,
            c: c.c,
            h: c.h,
        })
        .unwrap_or(Color {
            l: DEFAULT_ACCENT_L,
            c: DEFAULT_ACCENT_C,
            h: DEFAULT_ACCENT_H,
        });
    let neutral = color_from_value(file.get("neutral"));
    let tint = neutral.map_or(0.0, |n| n.c);
    let has_tint_hue = neutral.is_some_and(|n| n.c > 0.003);
    let hue = if has_tint_hue {
        neutral.map_or(accent.h, |n| n.h)
    } else {
        accent.h
    };
    let same_hue = match neutral {
        None => true,
        Some(n) => {
            n.c <= 0.003 || ((n.h - accent.h + 540.0) % 360.0 - 180.0).abs() < 1.0
        }
    };
    let ground = neutral.map(|n| n.l);
    let tokens = file
        .get("tokens")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    Seed {
        accent,
        tint,
        hue,
        same_hue,
        ground,
        tokens,
    }
}

fn non_null<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.get(key).filter(|item| !item.is_null())
}

/// The draft `ThemeEditor.start` makes. `copy_name` and `untitled_name` are localized by QML.
pub fn start_draft(
    entry: &Value,
    copy: bool,
    desktop_theme: &str,
    copy_name: &str,
    untitled_name: &str,
) -> Draft {
    let entry = if entry.is_object() { entry } else { &Value::Null };
    let kind = entry.get("kind").and_then(Value::as_str);
    let fallback = if kind == Some("desktop") {
        desktop_theme
    } else {
        ""
    };
    let text = match entry.get("theme") {
        Some(Value::String(text)) => text.as_str(),
        _ => fallback,
    };
    let file = if text.is_empty() {
        Value::Null
    } else {
        parse_json(text)
    };
    let base = entry
        .get("name")
        .and_then(Value::as_str)
        .filter(|_| entry.is_object())
        .unwrap_or("Mailbox");
    let name = if copy {
        if kind == Some("custom") {
            copy_name.to_owned()
        } else {
            untitled_name.to_owned()
        }
    } else {
        file.get("name")
            .and_then(Value::as_str)
            .map(str::to_owned)
            .unwrap_or_else(|| base.to_owned())
    };
    let dark = non_null(&file, "dark").or_else(|| non_null(&file, "light"));
    let light = non_null(&file, "light").or_else(|| non_null(&file, "dark"));
    Draft {
        name,
        dark: seed_from(dark.unwrap_or(&Value::Null)),
        light: seed_from(light.unwrap_or(&Value::Null)),
    }
}

/// The full reset `ThemeEditor.start` applies to its state.
pub fn start_state(
    entry: &Value,
    copy: bool,
    scheme: &str,
    desktop_theme: &str,
    copy_name: &str,
    untitled_name: &str,
) -> Value {
    json!({
        "draft": start_draft(entry, copy, desktop_theme, copy_name, untitled_name),
        "version": scheme,
        "dirty": false,
        "singleColors": false,
        "openToken": "",
    })
}

/// The saved theme id the editor writes to: an own theme being edited keeps its id.
pub fn saved_id(copy: bool, entry: &Value) -> String {
    if !copy && entry.get("kind").and_then(Value::as_str) == Some("custom") {
        entry
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    } else {
        String::new()
    }
}

#[derive(Serialize)]
struct SeedOut {
    accent: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    neutral: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tokens: Option<Map<String, Value>>,
}

fn seed_out(seed: &Seed) -> SeedOut {
    let neutral = if seed.tint > 0.0 || seed.ground.is_some() {
        let ground = seed.ground.unwrap_or(0.5);
        let hue = if seed.same_hue {
            seed.accent.h
        } else {
            seed.hue
        };
        Some(format_oklch(ground, seed.tint, hue))
    } else {
        None
    };
    SeedOut {
        accent: format_oklch(seed.accent.l, seed.accent.c, seed.accent.h),
        neutral,
        tokens: if seed.tokens.is_empty() {
            None
        } else {
            Some(seed.tokens.clone())
        },
    }
}

#[derive(Serialize)]
struct ThemeOut<'a> {
    format: &'static str,
    version: u32,
    name: &'a str,
    dark: SeedOut,
    light: SeedOut,
}

/// The mailbox theme file text for `draft`, as the editor's `themeText` built it.
pub fn theme_text(draft: &Draft) -> String {
    let out = ThemeOut {
        format: "mailbox-theme",
        version: 1,
        name: &draft.name,
        dark: seed_out(&draft.dark),
        light: seed_out(&draft.light),
    };
    to_json(out)
}

fn seed_mut<'a>(draft: &'a mut Draft, version: &str) -> Option<&'a mut Seed> {
    match version {
        "dark" => Some(&mut draft.dark),
        "light" => Some(&mut draft.light),
        _ => None,
    }
}

fn number_field(edit: &Value, key: &str) -> Option<f64> {
    edit.get(key).and_then(Value::as_f64)
}

fn string_field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}

/// Applies one structured editor change to `draft`.
///
/// Ops: `name` { text, fallback }, `quickHue` { hue }, `accentHue` { value }, `accentChroma`
/// { value }, `accentColor` { color }, `sameHue` { value }, `tint` { value }, `hue` { value },
/// `resetToken` { token }, `setToken` { token, value }, `tokenLightness` { token, value, current }.
pub fn edit_draft(draft: &Draft, version: &str, edit: &Value) -> Draft {
    let mut out = draft.clone();
    let op = string_field(edit, "op");
    match op {
        "name" => {
            let text = string_field(edit, "text");
            out.name = if text.is_empty() {
                string_field(edit, "fallback").to_owned()
            } else {
                take_name_chars(text)
            };
        }
        "quickHue" => {
            if let (Some(seed), Some(hue)) = (seed_mut(&mut out, version), number_field(edit, "hue"))
            {
                seed.accent.h = hue;
                seed.accent.c = seed.accent.c.max(0.08);
            }
        }
        "accentHue" => {
            if let (Some(seed), Some(value)) =
                (seed_mut(&mut out, version), number_field(edit, "value"))
            {
                seed.accent.h = value;
            }
        }
        "accentChroma" => {
            if let (Some(seed), Some(value)) =
                (seed_mut(&mut out, version), number_field(edit, "value"))
            {
                seed.accent.c = value;
            }
        }
        "accentColor" => {
            let color = edit
                .get("color")
                .and_then(|value| serde_json::from_value::<Color>(value.clone()).ok());
            if let (Some(seed), Some(color)) = (seed_mut(&mut out, version), color) {
                seed.accent = color;
            }
        }
        "sameHue" => {
            if let Some(seed) = seed_mut(&mut out, version) {
                let value = edit
                    .get("value")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
                seed.same_hue = value;
                if !value {
                    seed.hue = seed.accent.h;
                }
            }
        }
        "tint" => {
            if let (Some(seed), Some(value)) =
                (seed_mut(&mut out, version), number_field(edit, "value"))
            {
                seed.tint = value;
            }
        }
        "hue" => {
            if let (Some(seed), Some(value)) =
                (seed_mut(&mut out, version), number_field(edit, "value"))
            {
                seed.hue = value;
            }
        }
        "resetToken" => {
            if let Some(seed) = seed_mut(&mut out, version) {
                seed.tokens.remove(string_field(edit, "token"));
            }
        }
        "setToken" => {
            if let Some(seed) = seed_mut(&mut out, version) {
                let token = string_field(edit, "token");
                if let Some(value) = edit.get("value") {
                    seed.tokens.insert(token.to_owned(), value.clone());
                }
            }
        }
        "tokenLightness" => {
            if let (Some(seed), Some(value)) =
                (seed_mut(&mut out, version), number_field(edit, "value"))
            {
                let current = parse_oklch(string_field(edit, "current")).unwrap_or(ParsedOklch {
                    l: 0.5,
                    c: 0.0,
                    h: 0.0,
                    alpha: 1.0,
                });
                let token = string_field(edit, "token").to_owned();
                let color = format_token_color(value, current.c, current.h, current.alpha);
                seed.tokens.insert(token, Value::String(color));
            }
        }
        _ => {}
    }
    out
}

/// Parses the exact accent field: empty, `oklch()`, or six hex digits with an optional `#`.
pub fn parse_accent_input(text: &str) -> Value {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return json!({ "status": "empty" });
    }
    if let Some(color) = parse_oklch(trimmed) {
        return json!({
            "status": "ok",
            "color": Color { l: color.l, c: color.c, h: color.h },
        });
    }
    if let Some((r, g, b)) = parse_hex_rgb(trimmed) {
        return json!({ "status": "ok", "color": from_rgb(r, g, b) });
    }
    json!({ "status": "invalid" })
}

/// The preview state the theme engine's draft answer yields, or a refusal for stale or failed
/// answers.
pub fn draft_plan(request_id: i32, current_request: i32, answer: &Value, version: &str) -> Value {
    if request_id != current_request || has_error(answer) {
        return json!({ "ok": false });
    }
    json!({ "ok": true, "preview": draft_preview(answer, version) })
}

/// The preview object `ThemeState.draft` takes from one made version pair.
pub fn draft_preview(answer: &Value, version: &str) -> Value {
    json!({
        "dark": answer.get("dark").cloned().unwrap_or(Value::Null),
        "light": answer.get("light").cloned().unwrap_or(Value::Null),
        "version": version,
    })
}

/// Applies the engine's Fix answer to the draft's single-color edits.
pub fn fix_plan(draft: &Draft, answer: &Value) -> Value {
    if has_error(answer) {
        return json!({ "ok": false });
    }
    let Some(theme) = answer.get("theme").and_then(Value::as_str) else {
        return json!({ "ok": false });
    };
    let Ok(file) = serde_json::from_str::<Value>(theme) else {
        return json!({ "ok": false });
    };
    let tokens = |scheme: &str| -> Map<String, Value> {
        file.get(scheme)
            .and_then(|s| s.get("tokens"))
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default()
    };
    let mut next = draft.clone();
    next.dark.tokens = tokens("dark");
    next.light.tokens = tokens("light");
    json!({
        "ok": true,
        "draft": next,
        "dirty": true,
        "fixedNote": true,
    })
}

/// The editor's Cancel decision: ask before discarding, or finish without change.
pub fn cancel_action(dirty: bool) -> &'static str {
    if dirty { "discard" } else { "finish" }
}

/// Completes the editor's Save answer. QML calls `finish(id, use)` on `ok`.
pub fn editor_save_plan(answer: &Value, use_theme: bool) -> Value {
    if has_error(answer) {
        return json!({ "ok": false });
    }
    json!({
        "ok": true,
        "id": answer.get("id").cloned().unwrap_or(Value::Null),
        "use": use_theme,
    })
}

/// Versions whose palette failed the AAA audit.
pub fn fail_versions(made: &Value) -> Vec<&'static str> {
    if made.is_null() || !made.is_object() {
        return Vec::new();
    }
    ["dark", "light"]
        .into_iter()
        .filter(|scheme| fails_len(made, scheme) > 0)
        .collect()
}

/// A contrast ratio for the editor's rows, or an empty string for a token not checked.
pub fn ratio_text(ratio: &Value) -> String {
    match ratio.as_f64() {
        Some(number) => format!("{number:.1}:1"),
        None => String::new(),
    }
}

fn token_group(token: &str) -> &'static str {
    match token {
        "fg" | "fg-muted" | "fg-subtle" | "fg-disabled" => "text",
        "accent" | "accent-solid" | "highlight" => "accent",
        "canvas" | "surface" => "surfaces",
        _ => "",
    }
}

fn palette_key(token: &str) -> String {
    let mut out = String::with_capacity(token.len());
    let mut chars = token.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '-'
            && let Some(&next) = chars.peek()
            && (next.is_ascii_alphanumeric() || next == '_')
        {
            chars.next();
            out.push(next.to_ascii_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The Single colors groups: below-AAA rows first, then Text, Accent and Surfaces.
///
/// QML supplies the localized row labels and words the group titles; the result has group
/// keys and the merged ratio rows.
pub fn groups_shown(listed: &Value, made_version: &Value) -> Value {
    let ratios = made_version
        .get("ratios")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    let listed = listed.as_array().cloned().unwrap_or_default();
    let mut rows: Vec<Value> = Vec::with_capacity(listed.len());
    for item in listed {
        let Some(mut map) = item.as_object().cloned() else {
            continue;
        };
        if let Some(token) = map.get("token").and_then(Value::as_str).map(str::to_owned) {
            if let Some(ratio) = ratios.get(&token).and_then(Value::as_object) {
                for (key, value) in ratio {
                    map.insert(key.clone(), value.clone());
                }
            }
            map.insert("paletteKey".into(), Value::String(palette_key(&token)));
        }
        rows.push(Value::Object(map));
    }
    let below: Vec<Value> = rows
        .iter()
        .filter(|row| row.get("below").and_then(Value::as_bool) == Some(true))
        .cloned()
        .collect();
    let mut out = Vec::new();
    if !below.is_empty() {
        out.push(json!({ "key": "below", "count": below.len(), "rows": below }));
    }
    for group in ["text", "accent", "surfaces"] {
        let group_rows: Vec<Value> = rows
            .iter()
            .filter(|row| {
                let key = row
                    .get("token")
                    .and_then(Value::as_str)
                    .map(token_group)
                    .unwrap_or("");
                row.get("below").and_then(Value::as_bool) != Some(true) && key == group
            })
            .cloned()
            .collect();
        out.push(json!({ "key": group, "rows": group_rows }));
    }
    Value::Array(out)
}

/// How many single-color edits the draft holds over both versions.
pub fn token_count(draft: &Value) -> i32 {
    let count = |scheme: &str| {
        draft
            .get(scheme)
            .and_then(|s| s.get("tokens"))
            .and_then(Value::as_object)
            .map_or(0, |tokens| tokens.len())
    };
    (count("dark") + count("light")) as i32
}

/// ThemeImport's `below`: either made version has a failing color.
pub fn import_below(preview: &Value) -> bool {
    preview.is_object() && has_fails(preview)
}

/// The existing custom theme with the imported theme's name, or null.
pub fn existing_theme(preview: &Value, list: &Value) -> Value {
    if !preview.is_object() {
        return Value::Null;
    }
    let Some(name) = preview.get("name").and_then(Value::as_str) else {
        return Value::Null;
    };
    list.as_array()
        .into_iter()
        .flatten()
        .find(|entry| {
            entry.get("kind").and_then(Value::as_str) == Some("custom")
                && entry.get("name").and_then(Value::as_str) == Some(name)
        })
        .cloned()
        .unwrap_or(Value::Null)
}

/// The first free `"<name> 2"`, `"<name> 3"`, … among the custom themes.
pub fn free_name(name: &str, list: &Value) -> String {
    let entries = list.as_array().map(Vec::as_slice).unwrap_or(&[]);
    for n in 2u64.. {
        let candidate = format!("{name} {n}");
        let taken = entries.iter().any(|entry| {
            entry.get("kind").and_then(Value::as_str) == Some("custom")
                && entry.get("name").and_then(Value::as_str) == Some(candidate.as_str())
        });
        if !taken {
            return candidate;
        }
    }
    unreachable!("a finite theme list always has a free name")
}

/// ThemeImport's Start: opens the file dialog or reads the clipboard.
pub fn import_start(source: &str) -> Value {
    let action = if source == "file" {
        "openFile"
    } else {
        "readClipboard"
    };
    json!({
        "source": source,
        "error": "",
        "preview": null,
        "action": action,
    })
}

/// ThemeImport's Read answer: the preview, or the error, and the initial name.
pub fn import_result(answer: &Value, list: &Value) -> Value {
    if has_error(answer) {
        return json!({
            "ok": false,
            "error": answer.get("error").cloned().unwrap_or(Value::Null),
        });
    }
    let existing = existing_theme(answer, list);
    let name = if existing.is_null() {
        answer
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned()
    } else {
        let base = answer.get("name").and_then(Value::as_str).unwrap_or("");
        free_name(base, list)
    };
    json!({
        "ok": true,
        "preview": answer,
        "name": name,
    })
}

/// The imported theme file text with the chosen name.
pub fn import_theme_text(theme_json: &str, name_text: &str, preview_name: &str) -> String {
    let parsed = parse_json(theme_json);
    let mut file = parsed.as_object().cloned().unwrap_or_default();
    let trimmed = name_text.trim();
    let name = if trimmed.is_empty() {
        preview_name.to_owned()
    } else {
        take_name_chars(trimmed)
    };
    file.insert("name".into(), Value::String(name));
    Value::Object(file).to_string()
}

/// ThemeImport's Save answer: whether to make the new theme current and which result word QML
/// shows.
#[allow(clippy::too_many_arguments)]
pub fn import_save_plan(
    answer: &Value,
    replaced: bool,
    use_theme: bool,
    edit: bool,
    replaced_label: &str,
    imported_label: &str,
) -> Value {
    if has_error(answer) {
        return json!({ "ok": false });
    }
    json!({
        "ok": true,
        "id": answer.get("id").cloned().unwrap_or(Value::Null),
        "setTheme": use_theme,
        "text": if replaced { replaced_label } else { imported_label },
        "edit": edit,
    })
}

/// ThemeSection's cards: Mailbox and Desktop, then custom themes (with the deleted one held for
/// Undo), then stock themes.
pub fn cards(mailbox: &Value, desktop: &Value, list: &Value, deleted: &Value) -> Value {
    let entries = list.as_array().cloned().unwrap_or_default();
    let mut custom: Vec<Value> = entries
        .iter()
        .filter(|entry| entry.get("kind").and_then(Value::as_str) == Some("custom"))
        .cloned()
        .collect();
    let stock: Vec<Value> = entries
        .iter()
        .filter(|entry| entry.get("kind").and_then(Value::as_str) == Some("stock"))
        .cloned()
        .collect();
    if let Some(deleted) = deleted.as_object() {
        let deleted_id = deleted.get("id").and_then(Value::as_str);
        let present = custom.iter().any(|entry| {
            entry.get("id").and_then(Value::as_str) == deleted_id && deleted_id.is_some()
        });
        if !present {
            custom.push(deleted.get("entry").cloned().unwrap_or(Value::Null));
        }
    }
    let mut out = vec![mailbox.clone(), desktop.clone()];
    out.extend(custom);
    out.extend(stock);
    Value::Array(out)
}

/// The light-mode theme picker's choices besides "Same theme".
pub fn light_options(cards: &Value, desktop_found: bool, deleted: &Value) -> Value {
    let deleted_id = deleted.get("id").and_then(Value::as_str);
    let mut out = Vec::new();
    for entry in cards.as_array().into_iter().flatten() {
        let kind = entry.get("kind").and_then(Value::as_str);
        if kind == Some("desktop") && !desktop_found {
            continue;
        }
        let id = entry.get("id").and_then(Value::as_str);
        if let (Some(deleted_id), Some(id)) = (deleted_id, id)
            && deleted_id == id
        {
            continue;
        }
        out.push(json!({
            "value": entry.get("id").cloned().unwrap_or(Value::Null),
            "label": entry.get("name").cloned().unwrap_or(Value::Null),
        }));
    }
    Value::Array(out)
}

/// Which appearance field a picker click writes: the light theme in a light-only light scheme,
/// else the main theme.
pub fn use_target(scheme: &str, theme_light: &str) -> &'static str {
    if scheme == "light" && !theme_light.is_empty() {
        "themeLight"
    } else {
        "theme"
    }
}

/// The values a Delete needs before its asynchronous engine call.
pub fn remove_request(
    entry: &Value,
    active_id: &str,
    theme_light: &str,
    scheme: &str,
) -> Value {
    let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
    let was_active = active_id == id;
    // Deleting the active theme switches to Mailbox through `use("mailbox")` before the light
    // override is cleared; `use` writes themeLight when the light scheme has an override.
    let theme_light_after = if was_active && scheme == "light" && !theme_light.is_empty() {
        "mailbox"
    } else {
        theme_light
    };
    json!({
        "id": id,
        "wasActive": was_active,
        "clearThemeLight": theme_light_after == id,
    })
}

/// ThemeSection's Remove answer: the deleted card held for Undo and the follow-up writes.
pub fn remove_plan(
    entry: &Value,
    answer: &Value,
    was_active: bool,
    clear_theme_light: bool,
) -> Value {
    if has_error(answer) {
        return json!({ "ok": false });
    }
    let id = entry.get("id").and_then(Value::as_str).unwrap_or("");
    let deleted = json!({
        "id": id,
        "entry": entry,
        "theme": entry.get("theme").cloned().unwrap_or(Value::Null),
        "wasActive": was_active,
    });
    json!({
        "ok": true,
        "deleted": deleted,
        "useMailbox": was_active,
        "clearThemeLight": clear_theme_light,
    })
}

/// The save request Undo needs, or null when nothing is held for Undo.
pub fn undo_request(deleted: &Value) -> Value {
    let Some(deleted) = deleted.as_object() else {
        return Value::Null;
    };
    json!({
        "id": deleted.get("id").cloned().unwrap_or(Value::Null),
        "theme": deleted.get("theme").cloned().unwrap_or(Value::Null),
        "wasActive": deleted.get("wasActive").and_then(Value::as_bool).unwrap_or(false),
    })
}

/// ThemeSection's Undo answer: clear the deleted card and put the theme back in use if it was.
pub fn undo_plan(answer: &Value, was_active: bool, id: &str) -> Value {
    if has_error(answer) {
        return json!({ "ok": false });
    }
    json!({
        "ok": true,
        "use": was_active,
        "id": id,
    })
}

/// The default export file name for a theme.
pub fn export_file_name(name: &str) -> String {
    let mut stem = String::with_capacity(name.len());
    let mut in_run = false;
    for c in name.chars() {
        if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
            stem.push(c);
            in_run = false;
        } else if !in_run {
            stem.push('-');
            in_run = true;
        }
    }
    format!("{stem}.mailbox-theme")
}

/// A custom theme's card shows below-AAA only while it is not deleted.
pub fn card_below(entry: &Value, is_deleted: bool) -> bool {
    !is_deleted
        && entry.get("kind").and_then(Value::as_str) == Some("custom")
        && has_fails(entry)
}

/// Stock and custom themes can be exported; Mailbox and Desktop cannot.
pub fn can_export(entry: &Value) -> bool {
    let kind = entry.get("kind").and_then(Value::as_str);
    kind != Some("builtin") && kind != Some("desktop")
}

/// A Desktop card is unavailable until the desktop theme read found colors.
pub fn card_unavailable(entry: &Value, desktop_found: bool) -> bool {
    entry.get("kind").and_then(Value::as_str) == Some("desktop") && !desktop_found
}

/// A custom theme's menu offers Edit and Delete.
pub fn own_theme(entry: &Value) -> bool {
    entry.get("kind").and_then(Value::as_str) == Some("custom")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() < 1e-6, "{a} != {b}");
    }

    #[test]
    fn accent_and_neutral_seeds_follow_the_theme_file() {
        let seed = seed_from(&json!({
            "accent": "oklch(0.80 0.12 150)",
            "neutral": "oklch(0.20 0.02 150)",
            "tokens": { "fg": "oklch(0.5 0.01 150)" },
        }));
        close(seed.accent.l, 0.80);
        close(seed.accent.c, 0.12);
        close(seed.accent.h, 150.0);
        close(seed.tint, 0.02);
        close(seed.hue, 150.0);
        assert!(seed.same_hue);
        close(seed.ground.unwrap(), 0.20);
        assert!(seed.tokens.contains_key("fg"));

        let own_hue = seed_from(&json!({
            "accent": "oklch(0.80 0.12 150)",
            "neutral": "oklch(0.20 0.02 300)",
        }));
        close(own_hue.hue, 300.0);
        assert!(!own_hue.same_hue);

        let faint = seed_from(&json!({
            "accent": "oklch(0.80 0.12 150)",
            "neutral": "oklch(0.20 0.001 300)",
        }));
        assert!(faint.same_hue);
        close(faint.hue, 150.0);

        let default = seed_from(&json!({}));
        close(default.accent.l, DEFAULT_ACCENT_L);
        close(default.accent.c, DEFAULT_ACCENT_C);
        close(default.accent.h, DEFAULT_ACCENT_H);
        assert_eq!(default.ground, None);
        assert_eq!(default.tint, 0.0);
        assert!(default.same_hue);
        assert!(default.tokens.is_empty());
    }

    #[test]
    fn start_builds_copy_file_and_desktop_names_and_seeds() {
        let entry = json!({
            "id": "custom:moss-1",
            "kind": "custom",
            "name": "Moss",
            "theme": r#"{"name":"Moss file","dark":{"accent":"oklch(0.80 0.12 150)"}}"#,
        });
        let copy = start_draft(&entry, true, "", "Moss copy", "Untitled theme");
        assert_eq!(copy.name, "Moss copy");
        // Dark is from the file; light falls back to dark.
        close(copy.dark.accent.h, 150.0);
        close(copy.light.accent.h, 150.0);

        let edit = start_draft(&entry, false, "", "Moss copy", "Untitled theme");
        assert_eq!(edit.name, "Moss file");

        let untitled = start_draft(&entry, true, "", "Moss copy", "Untitled theme");
        assert_eq!(untitled.name, "Moss copy");
        let new_theme = start_draft(&Value::Null, true, "", "x copy", "Untitled theme");
        assert_eq!(new_theme.name, "Untitled theme");

        let no_name = json!({"kind": "stock", "name": "Paper"});
        assert_eq!(
            start_draft(&no_name, false, "", "", "Untitled theme").name,
            "Paper"
        );

        let desktop = json!({"id": "desktop", "kind": "desktop", "name": "Desktop"});
        let from_desktop = start_draft(
            &desktop,
            false,
            r#"{"name":"Desktop","dark":{"accent":"oklch(0.5 0.1 20)"}}"#,
            "",
            "Untitled theme",
        );
        assert_eq!(from_desktop.name, "Desktop");
        close(from_desktop.dark.accent.h, 20.0);
    }

    #[test]
    fn start_state_resets_editor_fields() {
        let state = start_state(
            &json!({"kind": "stock", "name": "Paper"}),
            false,
            "light",
            "",
            "",
            "Untitled theme",
        );
        assert_eq!(state["version"], "light");
        assert_eq!(state["dirty"], false);
        assert_eq!(state["singleColors"], false);
        assert_eq!(state["openToken"], "");
        assert_eq!(state["draft"]["name"], "Paper");
    }

    #[test]
    fn theme_text_writes_neutral_only_when_needed() {
        let draft = start_draft(
            &json!({
                "kind": "custom",
                "name": "Moss",
                "theme": r#"{"name":"Moss","dark":{"accent":"oklch(0.78 0.13 152)","neutral":"oklch(0.2 0.02 152)","tokens":{"fg":"oklch(0.5 0.01 152)"}},"light":{"accent":"oklch(0.48 0.12 152)"}}"#,
            }),
            false,
            "",
            "",
            "Untitled theme",
        );
        let text = theme_text(&draft);
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["format"], "mailbox-theme");
        assert_eq!(file["version"], 1);
        assert_eq!(file["name"], "Moss");
        assert_eq!(file["dark"]["accent"], "oklch(0.7800 0.1300 152.0)");
        assert_eq!(file["dark"]["neutral"], "oklch(0.2000 0.0200 152.0)");
        assert_eq!(file["dark"]["tokens"]["fg"], "oklch(0.5 0.01 152)");
        assert_eq!(file["light"]["accent"], "oklch(0.4800 0.1200 152.0)");
        assert!(file["light"].get("neutral").is_none());
        assert!(file["light"].get("tokens").is_none());

        let mut tinted = draft.clone();
        tinted.light.tint = 0.02;
        tinted.light.hue = 300.0;
        tinted.light.same_hue = false;
        let file: Value = serde_json::from_str(&theme_text(&tinted)).unwrap();
        assert_eq!(file["light"]["neutral"], "oklch(0.5000 0.0200 300.0)");
    }

    #[test]
    fn edits_apply_to_the_chosen_version_and_set_rules() {
        let mut draft = start_draft(&json!({}), false, "", "", "Untitled theme");
        draft.name = "Test".into();
        let edit = |draft: &Draft, version: &str, op: Value| edit_draft(draft, version, &op);

        let next = edit(&draft, "dark", json!({"op": "name", "text": "x".repeat(70), "fallback": "Untitled theme"}));
        assert_eq!(next.name.chars().count(), 60);
        let next = edit(&draft, "dark", json!({"op": "name", "text": "", "fallback": "Untitled theme"}));
        assert_eq!(next.name, "Untitled theme");

        let next = edit(&draft, "light", json!({"op": "quickHue", "hue": 152.0}));
        close(next.light.accent.h, 152.0);
        close(next.light.accent.c, 0.1809);
        close(next.dark.accent.h, 280.0);
        let mut low = draft.clone();
        low.light.accent.c = 0.02;
        let next = edit(&low, "light", json!({"op": "quickHue", "hue": 152.0}));
        close(next.light.accent.c, 0.08);

        let next = edit(&draft, "dark", json!({"op": "accentHue", "value": 20.0}));
        close(next.dark.accent.h, 20.0);
        let next = edit(&draft, "dark", json!({"op": "accentChroma", "value": 0.1}));
        close(next.dark.accent.c, 0.1);
        let next = edit(&draft, "dark", json!({"op": "accentColor", "color": {"l": 0.4, "c": 0.1, "h": 90.0}}));
        assert_eq!(next.dark.accent, Color { l: 0.4, c: 0.1, h: 90.0 });

        let mut seed = draft.clone();
        seed.dark.accent.h = 100.0;
        let next = edit(&seed, "dark", json!({"op": "sameHue", "value": true}));
        assert!(next.dark.same_hue);
        let next = edit(&seed, "dark", json!({"op": "sameHue", "value": false}));
        assert!(!next.dark.same_hue);
        close(next.dark.hue, 100.0);

        let next = edit(&draft, "light", json!({"op": "tint", "value": 0.02}));
        close(next.light.tint, 0.02);
        let next = edit(&draft, "light", json!({"op": "hue", "value": 300.0}));
        close(next.light.hue, 300.0);

        let next = edit(&draft, "dark", json!({"op": "setToken", "token": "fg", "value": "oklch(0.5 0.01 20)"}));
        assert_eq!(next.dark.tokens["fg"], "oklch(0.5 0.01 20)");
        let next = edit(&next, "dark", json!({"op": "resetToken", "token": "fg"}));
        assert!(next.dark.tokens.is_empty());

        let next = edit(
            &draft,
            "dark",
            json!({"op": "tokenLightness", "token": "highlight", "value": 0.7, "current": "oklch(0.6 0.12 280 / 0.3)"}),
        );
        assert_eq!(next.dark.tokens["highlight"], "oklch(0.7000 0.1200 280.0 / 0.30)");
        let next = edit(
            &draft,
            "dark",
            json!({"op": "tokenLightness", "token": "fg", "value": 0.7, "current": ""}),
        );
        assert_eq!(next.dark.tokens["fg"], "oklch(0.7000 0.0000 0.0)");
    }

    #[test]
    fn accent_input_parses_oklch_hex_and_empty() {
        let ok = parse_accent_input(" oklch(0.5 0.1 200) ");
        assert_eq!(ok["status"], "ok");
        close(ok["color"]["l"].as_f64().unwrap(), 0.5);
        close(ok["color"]["h"].as_f64().unwrap(), 200.0);

        for text in ["#8182ff", "8182ff"] {
            let parsed = parse_accent_input(text);
            assert_eq!(parsed["status"], "ok");
            let rgb = from_rgb(0x81 as f64 / 255.0, 0x82 as f64 / 255.0, 1.0);
            close(parsed["color"]["l"].as_f64().unwrap(), rgb.l);
            close(parsed["color"]["h"].as_f64().unwrap(), rgb.h);
        }
        assert_eq!(parse_accent_input("  ")["status"], "empty");
        assert_eq!(parse_accent_input("red")["status"], "invalid");
        assert_eq!(parse_accent_input("#fff")["status"], "invalid");
    }

    #[test]
    fn draft_plan_refuses_stale_and_failed_answers() {
        let answer = json!({"dark": {"palette": {"canvas": "#000"}}, "light": {"palette": {"canvas": "#fff"}}});
        let plan = draft_plan(1, 1, &answer, "light");
        assert_eq!(plan["ok"], true);
        assert_eq!(plan["preview"]["version"], "light");
        assert_eq!(plan["preview"]["dark"]["palette"]["canvas"], "#000");
        assert_eq!(draft_plan(1, 2, &answer, "light")["ok"], false);
        assert_eq!(draft_plan(1, 1, &json!({"error": "bad"}), "light")["ok"], false);
        assert_eq!(draft_plan(1, 1, &json!({"error": ""}), "dark")["ok"], true);
    }

    #[test]
    fn fix_plan_copies_back_only_the_single_color_tokens() {
        let mut draft = start_draft(&json!({}), false, "", "", "Untitled theme");
        draft.dark.tokens.insert("fg".into(), Value::String("bad".into()));
        draft.light.tokens.insert("accent".into(), Value::String("bad".into()));
        let answer = json!({"theme": r#"{"dark":{"tokens":{"fg":"oklch(0.8 0.01 20)"}},"light":{"tokens":{"accent":"oklch(0.5 0.1 20)"}}}"#});
        let plan = fix_plan(&draft, &answer);
        assert_eq!(plan["ok"], true);
        assert_eq!(plan["dirty"], true);
        assert_eq!(plan["fixedNote"], true);
        assert_eq!(plan["draft"]["dark"]["tokens"]["fg"], "oklch(0.8 0.01 20)");
        assert_eq!(plan["draft"]["light"]["tokens"]["accent"], "oklch(0.5 0.1 20)");
        assert_eq!(fix_plan(&draft, &json!({"error": "no"}))["ok"], false);
        assert_eq!(fix_plan(&draft, &json!({"theme": "not json"}))["ok"], false);
    }

    #[test]
    fn cancel_and_save_plans_follow_dirty_and_errors() {
        assert_eq!(cancel_action(true), "discard");
        assert_eq!(cancel_action(false), "finish");
        let ok = editor_save_plan(&json!({"id": "custom:x"}), true);
        assert_eq!(ok["ok"], true);
        assert_eq!(ok["id"], "custom:x");
        assert_eq!(ok["use"], true);
        assert_eq!(editor_save_plan(&json!({"error": "bad"}), true)["ok"], false);
    }

    #[test]
    fn failures_ratios_groups_and_token_counts_are_derived() {
        let made = json!({
            "dark": {"fails": ["fg on surface"], "ratios": {
                "fg": {"ratio": 6.123, "need": 7, "ground": "surface", "below": true},
                "accent": {"ratio": 8.24, "need": 7, "ground": "", "below": false},
            }},
            "light": {"fails": []},
        });
        assert_eq!(fail_versions(&made), vec!["dark"]);
        assert!(fail_versions(&Value::Null).is_empty());
        assert_eq!(ratio_text(&json!(6.123)), "6.1:1");
        assert_eq!(ratio_text(&json!(7)), "7.0:1");
        assert_eq!(ratio_text(&Value::Null), "");

        let listed = json!([
            {"token": "fg", "name": "Text", "group": "Text"},
            {"token": "fg-subtle", "name": "Subtle", "group": "Text"},
            {"token": "accent", "name": "Accent text", "group": "Accent"},
            {"token": "canvas", "name": "Window", "group": "Surfaces"},
        ]);
        let groups = groups_shown(&listed, &made["dark"]);
        let groups = groups.as_array().unwrap();
        assert_eq!(groups[0]["key"], "below");
        assert_eq!(groups[0]["count"], 1);
        assert_eq!(groups[0]["rows"][0]["token"], "fg");
        assert_eq!(groups[0]["rows"][0]["paletteKey"], "fg");
        assert_eq!(groups[1]["key"], "text");
        assert_eq!(groups[1]["rows"][0]["token"], "fg-subtle");
        assert_eq!(groups[1]["rows"][0]["ratio"], Value::Null);
        assert_eq!(groups[2]["key"], "accent");
        assert_eq!(groups[2]["rows"][0]["token"], "accent");
        assert_eq!(groups[2]["rows"][0]["below"], false);
        assert_eq!(groups[3]["key"], "surfaces");
        assert_eq!(groups[3]["rows"][0]["token"], "canvas");

        let draft = json!({"dark": {"tokens": {"fg": "x", "accent": "y"}}, "light": {"tokens": {"fg": "z"}}});
        assert_eq!(token_count(&draft), 3);
        assert_eq!(token_count(&Value::Null), 0);
        assert_eq!(saved_id(false, &json!({"kind": "custom", "id": "custom:x"})), "custom:x");
        assert_eq!(saved_id(true, &json!({"kind": "custom", "id": "custom:x"})), "");
        assert_eq!(saved_id(false, &json!({"kind": "stock", "id": "stock:x"})), "");
    }

    #[test]
    fn import_rules_handle_names_conflicts_and_below_aaa() {
        let existing = json!({"id": "custom:moss", "kind": "custom", "name": "Moss"});
        let list = json!([
            {"id": "custom:moss", "kind": "custom", "name": "Moss"},
            {"id": "custom:moss-2", "kind": "custom", "name": "Moss 2"},
            {"id": "stock:nord", "kind": "stock", "name": "Nord"},
        ]);
        let preview = json!({
            "name": "Moss",
            "theme": r#"{"format":"mailbox-theme","version":1,"name":"Moss","dark":{}}"#,
            "dark": {"fails": ["a"]},
            "light": {"fails": []},
        });
        assert!(import_below(&preview));
        assert!(!import_below(&json!({"dark": {"fails": []}, "light": {"fails": []}})));
        assert!(!import_below(&Value::Null));
        assert_eq!(existing_theme(&preview, &list), existing);
        assert_eq!(existing_theme(&json!({"name": "Moss 2"}), &list)["id"], "custom:moss-2");
        assert_eq!(existing_theme(&json!({"name": "Other"}), &list), Value::Null);
        assert_eq!(free_name("Moss", &list), "Moss 3");
        assert_eq!(free_name("Other", &list), "Other 2");

        let start_file = import_start("file");
        assert_eq!(start_file["action"], "openFile");
        assert_eq!(start_file["error"], "");
        assert_eq!(start_file["preview"], Value::Null);
        assert_eq!(import_start("clipboard")["action"], "readClipboard");

        let result = import_result(&preview, &list);
        assert_eq!(result["ok"], true);
        assert_eq!(result["name"], "Moss 3");
        assert_eq!(result["preview"]["name"], "Moss");
        let fresh = import_result(&json!({"name": "New", "dark": {"fails": []}}), &list);
        assert_eq!(fresh["name"], "New");
        let error = import_result(&json!({"error": "It is not a theme."}), &list);
        assert_eq!(error["ok"], false);
        assert_eq!(error["error"], "It is not a theme.");

        let text = import_theme_text(preview["theme"].as_str().unwrap(), "  Moss 3  ", "Moss");
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["name"], "Moss 3");
        assert_eq!(file["format"], "mailbox-theme");
        let text = import_theme_text(preview["theme"].as_str().unwrap(), "   ", "Moss");
        let file: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(file["name"], "Moss");
        let long = import_theme_text("{}", &"x".repeat(70), "Moss");
        let file: Value = serde_json::from_str(&long).unwrap();
        assert_eq!(file["name"].as_str().unwrap().chars().count(), 60);

        let saved = import_save_plan(&json!({"id": "custom:new"}), false, true, true, "Replaced", "Imported");
        assert_eq!(saved["ok"], true);
        assert_eq!(saved["id"], "custom:new");
        assert_eq!(saved["setTheme"], true);
        assert_eq!(saved["text"], "Imported");
        assert_eq!(saved["edit"], true);
        let replaced = import_save_plan(&json!({"id": "custom:moss"}), true, false, false, "Replaced", "Imported");
        assert_eq!(replaced["text"], "Replaced");
        assert_eq!(replaced["setTheme"], false);
        assert_eq!(import_save_plan(&json!({"error": "bad"}), false, true, false, "Replaced", "Imported")["ok"], false);
    }

    #[test]
    fn section_cards_and_light_options_keep_the_order_and_hold_deleted() {
        let mailbox = json!({"id": "mailbox", "kind": "builtin", "name": "Mailbox"});
        let desktop = json!({"id": "desktop", "kind": "desktop", "name": "Desktop"});
        let list = json!([
            {"id": "stock:nord", "kind": "stock", "name": "Nord"},
            {"id": "custom:moss", "kind": "custom", "name": "Moss"},
            {"id": "custom:rose", "kind": "custom", "name": "Rose"},
        ]);
        let all = cards(&mailbox, &desktop, &list, &Value::Null);
        let ids: Vec<&str> = all.as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["mailbox", "desktop", "custom:moss", "custom:rose", "stock:nord"]);

        let deleted = json!({"id": "custom:moss", "entry": {"id": "custom:moss", "kind": "custom", "name": "Moss"}});
        let held = cards(&mailbox, &desktop, &list, &deleted);
        let ids: Vec<&str> = held.as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["mailbox", "desktop", "custom:moss", "custom:rose", "stock:nord"]);

        let gone_list = json!([
            {"id": "stock:nord", "kind": "stock", "name": "Nord"},
            {"id": "custom:rose", "kind": "custom", "name": "Rose"},
        ]);
        let with_deleted = cards(&mailbox, &desktop, &gone_list, &deleted);
        let ids: Vec<&str> = with_deleted.as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["mailbox", "desktop", "custom:rose", "custom:moss", "stock:nord"]);

        let options = light_options(&all, false, &Value::Null);
        let values: Vec<&str> = options.as_array().unwrap().iter().map(|o| o["value"].as_str().unwrap()).collect();
        assert_eq!(values, ["mailbox", "custom:moss", "custom:rose", "stock:nord"]);
        let options = light_options(&all, true, &deleted);
        let values: Vec<&str> = options.as_array().unwrap().iter().map(|o| o["value"].as_str().unwrap()).collect();
        assert_eq!(values, ["mailbox", "desktop", "custom:rose", "stock:nord"]);
    }

    #[test]
    fn section_use_target_and_remove_undo_plans() {
        assert_eq!(use_target("light", "stock:nord"), "themeLight");
        assert_eq!(use_target("light", ""), "theme");
        assert_eq!(use_target("dark", "stock:nord"), "theme");

        let entry = json!({"id": "custom:moss", "kind": "custom", "name": "Moss", "theme": "{}"});
        let light_active = remove_request(&entry, "custom:moss", "custom:moss", "light");
        assert_eq!(light_active["id"], "custom:moss");
        assert_eq!(light_active["wasActive"], true);
        assert_eq!(light_active["clearThemeLight"], false);
        let light_no_override = remove_request(&entry, "custom:moss", "", "light");
        assert_eq!(light_no_override["clearThemeLight"], false);
        let dark_active = remove_request(&entry, "custom:moss", "custom:moss", "dark");
        assert_eq!(dark_active["clearThemeLight"], true);
        let dark_other = remove_request(&entry, "mailbox", "custom:moss", "dark");
        assert_eq!(dark_other["wasActive"], false);
        assert_eq!(dark_other["clearThemeLight"], true);

        let plan = remove_plan(&entry, &json!({"ok": true}), true, false);
        assert_eq!(plan["ok"], true);
        assert_eq!(plan["deleted"]["id"], "custom:moss");
        assert_eq!(plan["deleted"]["theme"], "{}");
        assert_eq!(plan["deleted"]["entry"]["name"], "Moss");
        assert_eq!(plan["deleted"]["wasActive"], true);
        assert_eq!(plan["useMailbox"], true);
        assert_eq!(plan["clearThemeLight"], false);
        assert_eq!(remove_plan(&entry, &json!({"error": "bad"}), true, true)["ok"], false);

        assert_eq!(undo_request(&Value::Null), Value::Null);
        let request = undo_request(&plan["deleted"]);
        assert_eq!(request["id"], "custom:moss");
        assert_eq!(request["theme"], "{}");
        assert_eq!(request["wasActive"], true);
        let undone = undo_plan(&json!({"ok": true}), true, "custom:moss");
        assert_eq!(undone["ok"], true);
        assert_eq!(undone["use"], true);
        assert_eq!(undone["id"], "custom:moss");
        assert_eq!(undo_plan(&json!({"error": "bad"}), true, "custom:moss")["ok"], false);
    }

    #[test]
    fn section_card_rules_and_export_names() {
        assert_eq!(export_file_name("My / Theme: 1"), "My-Theme-1.mailbox-theme");
        assert_eq!(export_file_name("Moss"), "Moss.mailbox-theme");
        assert_eq!(export_file_name("a__b..c--d"), "a__b..c--d.mailbox-theme");
        assert_eq!(export_file_name("é"), "-.mailbox-theme");

        let below = json!({"kind": "custom", "dark": {"fails": ["x"]}, "light": {"fails": []}});
        assert!(card_below(&below, false));
        assert!(!card_below(&below, true));
        assert!(!card_below(&json!({"kind": "stock", "dark": {"fails": ["x"]}}), false));
        assert!(can_export(&json!({"kind": "custom"})));
        assert!(can_export(&json!({"kind": "stock"})));
        assert!(!can_export(&json!({"kind": "builtin"})));
        assert!(!can_export(&json!({"kind": "desktop"})));
        assert!(card_unavailable(&json!({"kind": "desktop"}), false));
        assert!(!card_unavailable(&json!({"kind": "desktop"}), true));
        assert!(!card_unavailable(&json!({"kind": "custom"}), false));
        assert!(own_theme(&json!({"kind": "custom"})));
        assert!(!own_theme(&json!({"kind": "stock"})));
        assert!(!own_theme(&Value::Null));
    }
}
