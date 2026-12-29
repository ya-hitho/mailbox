//! Toolkit-free theme selection state from `ThemeState.qml` (ADR 0019).
//!
//! The desktop and theme engine supply palette JSON; this module owns the pure choices:
//! which version is on show, which palettes apply, what is remembered for the next start and
//! the legacy setting migration.

use serde_json::{Map, Value, json};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Appearance {
    pub mode: String,
    pub theme: String,
    pub theme_light: String,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            mode: "system".into(),
            theme: "desktop".into(),
            theme_light: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Draft {
    pub dark_palette: Value,
    pub light_palette: Value,
    pub version: String,
}

impl Draft {
    /// Reads the editor's draft JSON `{ dark: { palette }, light: { palette }, version }`.
    pub fn from_json(json: &str) -> Option<Self> {
        let value: Value = serde_json::from_str(json).ok()?;
        if !value.is_object() {
            return None;
        }
        let palette = |version: &str| {
            value
                .pointer(&format!("/{version}/palette"))
                .cloned()
                .unwrap_or(Value::Null)
        };
        let version = value
            .get("version")
            .and_then(Value::as_str)
            .filter(|version| !version.is_empty())
            .unwrap_or("dark");
        Some(Self {
            dark_palette: palette("dark"),
            light_palette: palette("light"),
            version: version.to_owned(),
        })
    }
}

#[derive(Debug, Clone)]
pub struct ThemeState {
    pub appearance: Appearance,
    pub last_dark: bool,
    pub last_palettes_json: String,
    pub themes_list_json: String,
    pub desktop_ready: bool,
    pub desktop_dark: bool,
    pub desktop_origin: String,
    pub desktop_palettes_json: String,
    pub mailbox_dark_palette: Value,
    pub mailbox_light_palette: Value,
    pub draft: Option<Draft>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ThemeApply {
    pub system_palettes_json: Option<String>,
    pub current: String,
}

impl Default for ThemeState {
    fn default() -> Self {
        Self {
            appearance: Appearance::default(),
            last_dark: true,
            last_palettes_json: "{}".into(),
            themes_list_json: String::new(),
            desktop_ready: false,
            desktop_dark: true,
            desktop_origin: String::new(),
            desktop_palettes_json: String::new(),
            mailbox_dark_palette: Value::Null,
            mailbox_light_palette: Value::Null,
            draft: None,
        }
    }
}

impl ThemeState {
    /// The version on show: `dark` or `light`.
    pub fn scheme(&self) -> &'static str {
        match self.appearance.mode.as_str() {
            "dark" => "dark",
            "light" => "light",
            _ => {
                let dark = if self.desktop_ready {
                    self.desktop_dark
                } else {
                    self.last_dark
                };
                if dark { "dark" } else { "light" }
            }
        }
    }

    pub fn id_for(&self, version: &str) -> String {
        if version == "light" && !self.appearance.theme_light.is_empty() {
            self.appearance.theme_light.clone()
        } else {
            self.appearance.theme.clone()
        }
    }

    fn theme_list(&self) -> Vec<Value> {
        if self.themes_list_json.is_empty() {
            return Vec::new();
        }
        serde_json::from_str(&self.themes_list_json).unwrap_or_default()
    }

    fn desktop_palettes(&self) -> Option<Value> {
        if self.desktop_palettes_json.is_empty() {
            return None;
        }
        serde_json::from_str(&self.desktop_palettes_json).ok()
    }

    /// A theme by id as the picker and editor read it.
    pub fn entry(&self, id: &str) -> Option<Value> {
        if id == "mailbox" {
            return Some(json!({
                "id": id,
                "kind": "builtin",
                "name": "Mailbox",
                "origin": "Built-in",
                "dark": { "palette": self.mailbox_dark_palette },
                "light": { "palette": self.mailbox_light_palette },
            }));
        }
        if id == "desktop" {
            let palettes = self.desktop_palettes();
            let dark = palettes
                .as_ref()
                .and_then(|p| p.get("system-dark"))
                .cloned()
                .unwrap_or_else(|| self.mailbox_dark_palette.clone());
            let light = palettes
                .as_ref()
                .and_then(|p| p.get("system-light"))
                .cloned()
                .unwrap_or_else(|| self.mailbox_light_palette.clone());
            return Some(json!({
                "id": id,
                "kind": "desktop",
                "name": "Desktop",
                "origin": self.desktop_origin,
                "dark": { "palette": dark },
                "light": { "palette": light },
            }));
        }
        self.theme_list()
            .into_iter()
            .find(|entry| entry.get("id").and_then(Value::as_str) == Some(id))
    }

    /// The palettes of the theme in use as `Theme.systemPalettes` takes them; null for Mailbox,
    /// and for a theme that is gone or not made yet and that the last run did not show.
    pub fn active_palettes(&self) -> Option<Value> {
        let active_id = self.id_for(self.scheme());
        if active_id == "mailbox" {
            return None;
        }
        let ready = if active_id == "desktop" {
            self.desktop_ready
        } else {
            !self.themes_list_json.is_empty()
        };
        if ready {
            let entry = self.entry(&active_id)?;
            return Some(json!({
                "system-dark": entry.pointer("/dark/palette").cloned().unwrap_or(Value::Null),
                "system-light": entry.pointer("/light/palette").cloned().unwrap_or(Value::Null),
            }));
        }
        let last = self.last_shown_palettes();
        let scheme = self.scheme();
        let last_entry = last.get(scheme)?;
        if last_entry.get("id").and_then(Value::as_str) != Some(active_id.as_str()) {
            return None;
        }
        let mut map = Map::new();
        let palette = last_entry.get("palette").cloned().unwrap_or(Value::Null);
        map.insert(format!("system-{scheme}"), palette);
        Some(Value::Object(map))
    }

    fn last_shown_palettes(&self) -> Map<String, Value> {
        serde_json::from_str::<Value>(&self.last_palettes_json)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .unwrap_or_default()
    }

    /// Keeps what is on show for the next start: both versions, as the desktop can change
    /// between light and dark while Mailbox is closed.
    pub fn remember(&mut self) {
        let mut palettes = self.last_shown_palettes();
        for version in ["dark", "light"] {
            let id = self.id_for(version);
            if id == "mailbox" {
                palettes.remove(version);
            } else {
                let ready = if id == "desktop" {
                    self.desktop_ready
                } else {
                    !self.themes_list_json.is_empty()
                };
                if ready {
                    if let Some(entry) = self.entry(&id) {
                        let palette = entry
                            .pointer(&format!("/{version}/palette"))
                            .cloned()
                            .unwrap_or(Value::Null);
                        palettes.insert(version.into(), json!({ "id": id, "palette": palette }));
                    } else {
                        palettes.remove(version);
                    }
                }
            }
        }
        self.last_palettes_json = Value::Object(palettes).to_string();
        if self.appearance.mode != "system" || self.desktop_ready {
            self.last_dark = self.scheme() == "dark";
        }
    }

    /// Whether the theme in use already has the colors on show: a change needs no fade.
    pub fn on_show(&self, current: &str, current_system_palettes_json: &str) -> bool {
        let Some(palettes) = self.active_palettes() else {
            return current == self.scheme();
        };
        let id = format!("system-{}", self.scheme());
        let current_palettes: Value =
            serde_json::from_str(current_system_palettes_json).unwrap_or(Value::Null);
        current == id && current_palettes.get(&id) == palettes.get(&id)
    }

    /// The theme to apply now (or the editor's draft), and the palette map to set first.
    pub fn apply_now(&mut self) -> ThemeApply {
        if let Some(draft) = &self.draft {
            let palettes = json!({
                "system-dark": draft.dark_palette,
                "system-light": draft.light_palette,
            });
            return ThemeApply {
                system_palettes_json: Some(palettes.to_string()),
                current: format!("system-{}", draft.version),
            };
        }
        let palettes = self.active_palettes();
        let current = if palettes.is_some() {
            format!("system-{}", self.scheme())
        } else {
            self.scheme().to_owned()
        };
        self.remember();
        ThemeApply {
            system_palettes_json: palettes.map(|p| p.to_string()),
            current,
        }
    }

    /// The settings of releases before the theme engine: theme was system | dark | light.
    pub fn migrate(&mut self) -> bool {
        let old = self.appearance.theme.clone();
        if matches!(old.as_str(), "system" | "dark" | "light") {
            self.appearance.mode = old.clone();
            self.appearance.theme = if old == "system" { "desktop" } else { "mailbox" }.into();
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> ThemeState {
        ThemeState {
            appearance: Appearance {
                mode: "dark".into(),
                theme: "mailbox".into(),
                theme_light: String::new(),
            },
            mailbox_dark_palette: json!({"bg": "black"}),
            mailbox_light_palette: json!({"bg": "white"}),
            ..ThemeState::default()
        }
    }

    #[test]
    fn scheme_and_id_follow_mode_and_light_theme() {
        let mut s = state();
        assert_eq!(s.scheme(), "dark");
        assert_eq!(s.id_for("dark"), "mailbox");
        s.appearance.mode = "light".into();
        s.appearance.theme_light = "stock:paper".into();
        assert_eq!(s.scheme(), "light");
        assert_eq!(s.id_for("light"), "stock:paper");
        s.appearance.mode = "system".into();
        s.desktop_ready = true;
        s.desktop_dark = false;
        assert_eq!(s.scheme(), "light");
        s.desktop_ready = false;
        s.last_dark = true;
        assert_eq!(s.scheme(), "dark");
    }

    #[test]
    fn desktop_palettes_apply_and_remember() {
        let mut s = state();
        s.appearance.theme = "desktop".into();
        s.desktop_ready = true;
        s.desktop_palettes_json =
            r#"{"system-dark":{"bg":"d"},"system-light":{"bg":"l"}}"#.into();
        s.remember();
        let saved: Value = serde_json::from_str(&s.last_palettes_json).unwrap();
        assert_eq!(saved["dark"]["palette"]["bg"], "d");
        assert_eq!(saved["light"]["palette"]["bg"], "l");
        assert_eq!(s.active_palettes().unwrap()["system-dark"]["bg"], "d");
        let apply = s.apply_now();
        assert!(apply.system_palettes_json.is_some());
        assert_eq!(apply.current, "system-dark");
    }

    #[test]
    fn legacy_theme_migrates_once() {
        let mut s = state();
        s.appearance.theme = "system".into();
        assert!(s.migrate());
        assert_eq!(s.appearance.mode, "system");
        assert_eq!(s.appearance.theme, "desktop");
        assert!(!s.migrate());
    }

    #[test]
    fn entries_cover_builtin_desktop_and_list() {
        let mut s = state();
        let builtin = s.entry("mailbox").unwrap();
        assert_eq!(builtin["kind"], "builtin");
        assert_eq!(builtin["dark"]["palette"]["bg"], "black");
        s.desktop_origin = "From KDE: Nordic".into();
        s.desktop_palettes_json = r#"{"system-dark":{"bg":"d"},"system-light":{"bg":"l"}}"#.into();
        let desktop = s.entry("desktop").unwrap();
        assert_eq!(desktop["origin"], "From KDE: Nordic");
        assert_eq!(desktop["dark"]["palette"]["bg"], "d");
        s.themes_list_json =
            r#"[{"id":"stock:paper","kind":"stock","name":"Paper","origin":"Stock"}]"#.into();
        assert_eq!(s.entry("stock:paper").unwrap()["name"], "Paper");
        assert!(s.entry("missing").is_none());
    }

    #[test]
    fn active_palettes_and_on_show_use_last_shown_until_ready() {
        let mut s = state();
        s.appearance.mode = "system".into();
        s.appearance.theme = "stock:paper".into();
        s.last_dark = false;
        let palettes: Value =
            serde_json::from_str(r#"{"light":{"id":"stock:paper","palette":{"bg":"snapshot"}}}"#)
                .unwrap();
        s.last_palettes_json = palettes.to_string();
        assert_eq!(s.scheme(), "light");
        assert_eq!(
            s.active_palettes().unwrap()["system-light"]["bg"],
            "snapshot"
        );
        assert!(s.on_show("system-light", r#"{"system-light":{"bg":"snapshot"}}"#));
        assert!(!s.on_show("system-light", r#"{"system-light":{"bg":"other"}}"#));
        assert!(!s.on_show("light", "{}"));
        s.themes_list_json =
            r#"[{"id":"stock:paper","kind":"stock","name":"Paper","origin":"Stock","dark":{"palette":{"bg":"dark-paper"}},"light":{"palette":{"bg":"light-paper"}}}]"#.into();
        assert_eq!(
            s.active_palettes().unwrap()["system-light"]["bg"],
            "light-paper"
        );
    }

    #[test]
    fn draft_applies_without_remembering() {
        let mut s = state();
        s.last_palettes_json = r#"{"dark":{"id":"mailbox","palette":{"bg":"old"}}}"#.into();
        s.draft = Draft::from_json(
            r#"{"dark":{"palette":{"bg":"draft-dark"}},"light":{"palette":{"bg":"draft-light"}},"version":"light"}"#,
        );
        let draft = s.draft.as_ref().unwrap();
        assert_eq!(draft.dark_palette["bg"], "draft-dark");
        assert_eq!(draft.version, "light");
        let apply = s.apply_now();
        assert_eq!(apply.current, "system-light");
        let palettes: Value =
            serde_json::from_str(apply.system_palettes_json.as_deref().unwrap()).unwrap();
        assert_eq!(palettes["system-light"]["bg"], "draft-light");
        assert_eq!(
            s.last_palettes_json,
            r#"{"dark":{"id":"mailbox","palette":{"bg":"old"}}}"#
        );
        assert!(Draft::from_json("").is_none());
        assert!(Draft::from_json("null").is_none());
    }
}
