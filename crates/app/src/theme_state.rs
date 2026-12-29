//! `ThemeStateCore`: the QML adapter for `mailbox_app_core::theme`.
//!
//! The selection rules and remembered state live in `app-core`. QML binds the settings, the theme
//! engine list and `DesktopTheme` into this object; the bridge answers the derived state and
//! applies a theme change back to `Theme`.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, scheme, READ, NOTIFY)]
        #[qproperty(QString, active_id, READ, NOTIFY, cxx_name = "activeId")]
        #[qproperty(
            QString,
            appearance_mode,
            READ,
            WRITE = set_appearance_mode,
            NOTIFY,
            cxx_name = "appearanceMode"
        )]
        #[qproperty(
            QString,
            appearance_theme,
            READ,
            WRITE = set_appearance_theme,
            NOTIFY,
            cxx_name = "appearanceTheme"
        )]
        #[qproperty(
            QString,
            appearance_theme_light,
            READ,
            WRITE = set_appearance_theme_light,
            NOTIFY,
            cxx_name = "appearanceThemeLight"
        )]
        #[qproperty(
            bool,
            last_shown_dark,
            READ,
            WRITE = set_last_shown_dark,
            NOTIFY,
            cxx_name = "lastShownDark"
        )]
        #[qproperty(
            QString,
            last_shown_palettes_json,
            READ,
            WRITE = set_last_shown_palettes_json,
            NOTIFY,
            cxx_name = "lastShownPalettesJson"
        )]
        #[qproperty(
            bool,
            desktop_ready,
            READ,
            WRITE = set_desktop_ready,
            NOTIFY,
            cxx_name = "desktopReady"
        )]
        #[qproperty(
            bool,
            desktop_dark,
            READ,
            WRITE = set_desktop_dark,
            NOTIFY,
            cxx_name = "desktopDark"
        )]
        #[qproperty(
            QString,
            desktop_origin,
            READ,
            WRITE = set_desktop_origin,
            NOTIFY,
            cxx_name = "desktopOrigin"
        )]
        #[qproperty(
            QString,
            desktop_palettes_json,
            READ,
            WRITE = set_desktop_palettes_json,
            NOTIFY,
            cxx_name = "desktopPalettesJson"
        )]
        #[qproperty(
            QString,
            themes_list_json,
            READ,
            WRITE = set_themes_list_json,
            NOTIFY,
            cxx_name = "themesListJson"
        )]
        #[qproperty(
            QString,
            mailbox_dark_palette_json,
            READ,
            WRITE = set_mailbox_dark_palette_json,
            NOTIFY,
            cxx_name = "mailboxDarkPaletteJson"
        )]
        #[qproperty(
            QString,
            mailbox_light_palette_json,
            READ,
            WRITE = set_mailbox_light_palette_json,
            NOTIFY,
            cxx_name = "mailboxLightPaletteJson"
        )]
        #[qproperty(
            QString,
            draft_json,
            READ,
            WRITE = set_draft_json,
            NOTIFY,
            cxx_name = "draftJson"
        )]
        type ThemeStateCore = super::ThemeStateCoreRust;

        fn set_appearance_mode(self: Pin<&mut ThemeStateCore>, appearance_mode: QString);
        fn set_appearance_theme(self: Pin<&mut ThemeStateCore>, appearance_theme: QString);
        fn set_appearance_theme_light(
            self: Pin<&mut ThemeStateCore>,
            appearance_theme_light: QString,
        );
        fn set_last_shown_dark(self: Pin<&mut ThemeStateCore>, last_shown_dark: bool);
        fn set_last_shown_palettes_json(
            self: Pin<&mut ThemeStateCore>,
            last_shown_palettes_json: QString,
        );
        fn set_desktop_ready(self: Pin<&mut ThemeStateCore>, desktop_ready: bool);
        fn set_desktop_dark(self: Pin<&mut ThemeStateCore>, desktop_dark: bool);
        fn set_desktop_origin(self: Pin<&mut ThemeStateCore>, desktop_origin: QString);
        fn set_desktop_palettes_json(
            self: Pin<&mut ThemeStateCore>,
            desktop_palettes_json: QString,
        );
        fn set_themes_list_json(self: Pin<&mut ThemeStateCore>, themes_list_json: QString);
        fn set_mailbox_dark_palette_json(
            self: Pin<&mut ThemeStateCore>,
            mailbox_dark_palette_json: QString,
        );
        fn set_mailbox_light_palette_json(
            self: Pin<&mut ThemeStateCore>,
            mailbox_light_palette_json: QString,
        );
        fn set_draft_json(self: Pin<&mut ThemeStateCore>, draft_json: QString);

        /// A theme by id as the picker and editor read it, or `null`.
        #[qinvokable]
        #[cxx_name = "entryJson"]
        fn entry_json(self: &ThemeStateCore, id: &QString) -> QString;
        #[qinvokable]
        #[cxx_name = "idFor"]
        fn id_for(self: &ThemeStateCore, version: &QString) -> QString;
        /// The active theme's palettes as JSON, or `null`.
        #[qinvokable]
        #[cxx_name = "activePalettesJson"]
        fn active_palettes_json(self: &ThemeStateCore) -> QString;
        #[qinvokable]
        fn remember(self: Pin<&mut ThemeStateCore>);
        #[qinvokable]
        #[cxx_name = "onShow"]
        fn on_show(
            self: &ThemeStateCore,
            current: &QString,
            system_palettes_json: &QString,
        ) -> bool;
        /// The next `Theme` values as JSON: `{ systemPalettes, current }`.
        #[qinvokable]
        #[cxx_name = "applyNowJson"]
        fn apply_now_json(self: Pin<&mut ThemeStateCore>) -> QString;
        #[qinvokable]
        fn migrate(self: Pin<&mut ThemeStateCore>);
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;
use mailbox_app_core::theme::{Draft, ThemeState};
use serde_json::{Value, json};

pub struct ThemeStateCoreRust {
    state: ThemeState,
    scheme: QString,
    active_id: QString,
    appearance_mode: QString,
    appearance_theme: QString,
    appearance_theme_light: QString,
    last_shown_dark: bool,
    last_shown_palettes_json: QString,
    desktop_ready: bool,
    desktop_dark: bool,
    desktop_origin: QString,
    desktop_palettes_json: QString,
    themes_list_json: QString,
    mailbox_dark_palette_json: QString,
    mailbox_light_palette_json: QString,
    draft_json: QString,
}

impl Default for ThemeStateCoreRust {
    fn default() -> Self {
        let state = ThemeState::default();
        let scheme = state.scheme().to_owned();
        let active_id = state.id_for(&scheme);
        Self {
            appearance_mode: QString::from(state.appearance.mode.as_str()),
            appearance_theme: QString::from(state.appearance.theme.as_str()),
            appearance_theme_light: QString::from(state.appearance.theme_light.as_str()),
            last_shown_dark: state.last_dark,
            last_shown_palettes_json: QString::from(state.last_palettes_json.as_str()),
            desktop_ready: state.desktop_ready,
            desktop_dark: state.desktop_dark,
            desktop_origin: QString::from(state.desktop_origin.as_str()),
            desktop_palettes_json: QString::from(state.desktop_palettes_json.as_str()),
            themes_list_json: QString::from(state.themes_list_json.as_str()),
            mailbox_dark_palette_json: QString::from("null"),
            mailbox_light_palette_json: QString::from("null"),
            draft_json: QString::default(),
            state,
            scheme: QString::from(scheme.as_str()),
            active_id: QString::from(active_id.as_str()),
        }
    }
}

fn parse_palette(text: &str) -> Value {
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn option_json(value: Option<Value>) -> QString {
    let json = serde_json::to_string(&value).unwrap_or_else(|_| "null".into());
    QString::from(json.as_str())
}

impl qobject::ThemeStateCore {
    /// Copies the fields the core can change back to the QML properties.
    fn sync_fields(mut self: Pin<&mut Self>) {
        let (scheme, active_id, mode, theme, theme_light, last_dark, last_palettes) = {
            let rust = self.rust();
            let scheme = rust.state.scheme().to_owned();
            let active_id = rust.state.id_for(&scheme);
            (
                scheme,
                active_id,
                rust.state.appearance.mode.clone(),
                rust.state.appearance.theme.clone(),
                rust.state.appearance.theme_light.clone(),
                rust.state.last_dark,
                rust.state.last_palettes_json.clone(),
            )
        };
        if self.scheme.to_string() != scheme {
            self.as_mut().rust_mut().scheme = QString::from(scheme.as_str());
            self.as_mut().scheme_changed();
        }
        if self.active_id.to_string() != active_id {
            self.as_mut().rust_mut().active_id = QString::from(active_id.as_str());
            self.as_mut().active_id_changed();
        }
        if self.appearance_mode.to_string() != mode {
            self.as_mut().rust_mut().appearance_mode = QString::from(mode.as_str());
            self.as_mut().appearance_mode_changed();
        }
        if self.appearance_theme.to_string() != theme {
            self.as_mut().rust_mut().appearance_theme = QString::from(theme.as_str());
            self.as_mut().appearance_theme_changed();
        }
        if self.appearance_theme_light.to_string() != theme_light {
            self.as_mut().rust_mut().appearance_theme_light = QString::from(theme_light.as_str());
            self.as_mut().appearance_theme_light_changed();
        }
        if self.last_shown_dark != last_dark {
            self.as_mut().rust_mut().last_shown_dark = last_dark;
            self.as_mut().last_shown_dark_changed();
        }
        if self.last_shown_palettes_json.to_string() != last_palettes {
            self.as_mut().rust_mut().last_shown_palettes_json =
                QString::from(last_palettes.as_str());
            self.as_mut().last_shown_palettes_json_changed();
        }
    }

    fn set_appearance_mode(mut self: Pin<&mut Self>, appearance_mode: QString) {
        if self.appearance_mode == appearance_mode {
            return;
        }
        let value = appearance_mode.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.appearance_mode = appearance_mode;
            rust.state.appearance.mode = value;
        }
        self.as_mut().appearance_mode_changed();
        self.sync_fields();
    }

    fn set_appearance_theme(mut self: Pin<&mut Self>, appearance_theme: QString) {
        if self.appearance_theme == appearance_theme {
            return;
        }
        let value = appearance_theme.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.appearance_theme = appearance_theme;
            rust.state.appearance.theme = value;
        }
        self.as_mut().appearance_theme_changed();
        self.sync_fields();
    }

    fn set_appearance_theme_light(mut self: Pin<&mut Self>, appearance_theme_light: QString) {
        if self.appearance_theme_light == appearance_theme_light {
            return;
        }
        let value = appearance_theme_light.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.appearance_theme_light = appearance_theme_light;
            rust.state.appearance.theme_light = value;
        }
        self.as_mut().appearance_theme_light_changed();
        self.sync_fields();
    }

    fn set_last_shown_dark(mut self: Pin<&mut Self>, last_shown_dark: bool) {
        if self.last_shown_dark == last_shown_dark {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.last_shown_dark = last_shown_dark;
            rust.state.last_dark = last_shown_dark;
        }
        self.as_mut().last_shown_dark_changed();
        self.sync_fields();
    }

    fn set_last_shown_palettes_json(mut self: Pin<&mut Self>, last_shown_palettes_json: QString) {
        if self.last_shown_palettes_json == last_shown_palettes_json {
            return;
        }
        let value = last_shown_palettes_json.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.last_shown_palettes_json = last_shown_palettes_json;
            rust.state.last_palettes_json = value;
        }
        self.as_mut().last_shown_palettes_json_changed();
        self.sync_fields();
    }

    fn set_desktop_ready(mut self: Pin<&mut Self>, desktop_ready: bool) {
        if self.desktop_ready == desktop_ready {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.desktop_ready = desktop_ready;
            rust.state.desktop_ready = desktop_ready;
        }
        self.as_mut().desktop_ready_changed();
        self.sync_fields();
    }

    fn set_desktop_dark(mut self: Pin<&mut Self>, desktop_dark: bool) {
        if self.desktop_dark == desktop_dark {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.desktop_dark = desktop_dark;
            rust.state.desktop_dark = desktop_dark;
        }
        self.as_mut().desktop_dark_changed();
        self.sync_fields();
    }

    fn set_desktop_origin(mut self: Pin<&mut Self>, desktop_origin: QString) {
        if self.desktop_origin == desktop_origin {
            return;
        }
        let value = desktop_origin.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.desktop_origin = desktop_origin;
            rust.state.desktop_origin = value;
        }
        self.as_mut().desktop_origin_changed();
    }

    fn set_desktop_palettes_json(mut self: Pin<&mut Self>, desktop_palettes_json: QString) {
        if self.desktop_palettes_json == desktop_palettes_json {
            return;
        }
        let value = desktop_palettes_json.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.desktop_palettes_json = desktop_palettes_json;
            rust.state.desktop_palettes_json = value;
        }
        self.as_mut().desktop_palettes_json_changed();
    }

    fn set_themes_list_json(mut self: Pin<&mut Self>, themes_list_json: QString) {
        if self.themes_list_json == themes_list_json {
            return;
        }
        let value = themes_list_json.to_string();
        {
            let mut rust = self.as_mut().rust_mut();
            rust.themes_list_json = themes_list_json;
            rust.state.themes_list_json = value;
        }
        self.as_mut().themes_list_json_changed();
    }

    fn set_mailbox_dark_palette_json(mut self: Pin<&mut Self>, mailbox_dark_palette_json: QString) {
        if self.mailbox_dark_palette_json == mailbox_dark_palette_json {
            return;
        }
        let value = parse_palette(&mailbox_dark_palette_json.to_string());
        {
            let mut rust = self.as_mut().rust_mut();
            rust.mailbox_dark_palette_json = mailbox_dark_palette_json;
            rust.state.mailbox_dark_palette = value;
        }
        self.as_mut().mailbox_dark_palette_json_changed();
    }

    fn set_mailbox_light_palette_json(
        mut self: Pin<&mut Self>,
        mailbox_light_palette_json: QString,
    ) {
        if self.mailbox_light_palette_json == mailbox_light_palette_json {
            return;
        }
        let value = parse_palette(&mailbox_light_palette_json.to_string());
        {
            let mut rust = self.as_mut().rust_mut();
            rust.mailbox_light_palette_json = mailbox_light_palette_json;
            rust.state.mailbox_light_palette = value;
        }
        self.as_mut().mailbox_light_palette_json_changed();
    }

    fn set_draft_json(mut self: Pin<&mut Self>, draft_json: QString) {
        if self.draft_json == draft_json {
            return;
        }
        let value = draft_json.to_string();
        let trimmed = value.trim();
        let draft = if trimmed.is_empty() || trimmed == "null" {
            None
        } else {
            Draft::from_json(trimmed)
        };
        {
            let mut rust = self.as_mut().rust_mut();
            rust.draft_json = draft_json;
            rust.state.draft = draft;
        }
        self.as_mut().draft_json_changed();
    }

    fn entry_json(&self, id: &QString) -> QString {
        option_json(self.rust().state.entry(&id.to_string()))
    }

    fn id_for(&self, version: &QString) -> QString {
        let id = self.rust().state.id_for(&version.to_string());
        QString::from(id.as_str())
    }

    fn active_palettes_json(&self) -> QString {
        option_json(self.rust().state.active_palettes())
    }

    fn remember(mut self: Pin<&mut Self>) {
        self.as_mut().rust_mut().state.remember();
        self.sync_fields();
    }

    fn on_show(&self, current: &QString, system_palettes_json: &QString) -> bool {
        self.rust()
            .state
            .on_show(&current.to_string(), &system_palettes_json.to_string())
    }

    fn apply_now_json(mut self: Pin<&mut Self>) -> QString {
        let apply = self.as_mut().rust_mut().state.apply_now();
        self.as_mut().sync_fields();
        let palettes = apply
            .system_palettes_json
            .as_deref()
            .and_then(|text| serde_json::from_str::<Value>(text).ok())
            .unwrap_or(Value::Null);
        let out = json!({ "systemPalettes": palettes, "current": apply.current });
        QString::from(out.to_string().as_str())
    }

    fn migrate(mut self: Pin<&mut Self>) {
        if self.as_mut().rust_mut().state.migrate() {
            self.sync_fields();
        }
    }
}
