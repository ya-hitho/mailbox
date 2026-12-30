//! Startup appearance from `mailbox-app-core` settings, with the profile writer lock.
//!
//! Headless runs, snapshots and `--demo` never open the profile store. A windowed run tries
//! the same INI store as the old app and falls back to in-memory Dark/Classic defaults when
//! another process holds the profile lock.

use mailbox_app_core::profile::ProfileLock;
use mailbox_app_core::settings::{AppearanceSettings, SettingsStore, ThemeMode};
use mailbox_ui_rune::Layout;

use crate::state::Density;

pub struct ProfileSession {
    _lock: ProfileLock,
    appearance: AppearanceSettings,
}

impl ProfileSession {
    pub fn set_dark(&self, dark: bool) {
        let mode = if dark { ThemeMode::Dark } else { ThemeMode::Light };
        let _ = self.appearance.set_mode(mode);
    }

    pub fn set_layout(&self, layout: Layout) {
        let _ = self.appearance.set_layout(layout.as_str());
    }

    pub fn store(&self) -> SettingsStore {
        self.appearance.store().clone()
    }

    pub fn theme(&self) -> String {
        self.appearance.theme()
    }

    pub fn theme_light(&self) -> String {
        self.appearance.theme_light()
    }

    pub fn set_theme(&self, id: &str) {
        let _ = self.appearance.set_theme(id);
    }

    pub fn set_theme_light(&self, id: &str) {
        let _ = self.appearance.set_theme_light(id);
    }
}

pub struct StartupAppearance {
    pub dark: bool,
    pub layout: Layout,
    pub density: Density,
    pub text_scale: f32,
    pub motion_scale: f32,
    pub profile: Option<ProfileSession>,
}

pub fn system_dark() -> bool {
    !matches!(
        mailbox_desktop::read().scheme,
        Some(mailbox_tokens::system::Scheme::Light)
    )
}

impl Default for StartupAppearance {
    fn default() -> Self {
        Self {
            dark: true,
            layout: Layout::Classic,
            density: Density::Compact,
            text_scale: 1.0,
            motion_scale: 1.0,
            profile: None,
        }
    }
}

pub fn load(demo: bool) -> StartupAppearance {
    load_with(demo, None)
}

pub fn load_with(demo: bool, lock: Option<ProfileLock>) -> StartupAppearance {
    crate::diagnostics::startup_trace("appearance.begin");
    if demo || rune::is_headless() {
        return StartupAppearance::default();
    }
    let home = mailbox_core::profile::home();
    let lock = match lock {
        Some(lock) => lock,
        None => match ProfileLock::acquire_with_legacy_dir(&home) {
            Ok(lock) => lock,
            Err(_) => return StartupAppearance::default(),
        },
    };
    crate::diagnostics::startup_trace("appearance.lock");
    let path = mailbox_core::profile::settings_file();
    let store = match SettingsStore::open(&path, &lock) {
        Ok(store) => store,
        Err(_) => return StartupAppearance::default(),
    };
    crate::diagnostics::startup_trace("appearance.store_open");
    let appearance = AppearanceSettings::new(store);
    let mode = appearance.mode();
    let desktop = mailbox_desktop::read();
    crate::diagnostics::startup_trace("appearance.desktop_read");
    let dark = match mode {
        ThemeMode::Dark => true,
        ThemeMode::Light => false,
        ThemeMode::System => !matches!(desktop.scheme, Some(mailbox_tokens::system::Scheme::Light)),
    };
    let motion_scale = desktop.motion_scale.unwrap_or(1.0) as f32;
    let layout = Layout::parse(&appearance.layout());
    let density = match appearance.density().as_str() {
        "comfortable" => Density::Comfortable,
        _ => Density::Compact,
    };
    let _ = &home;
    crate::diagnostics::startup_trace("appearance.done");
    StartupAppearance {
        dark,
        layout,
        density,
        text_scale: 1.0,
        motion_scale,
        profile: Some(ProfileSession {
            _lock: lock,
            appearance,
        }),
    }
}
