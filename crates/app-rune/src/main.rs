//! `mailbox-rune`: the Phase 3 Rune mail-reading alpha.
//!
//! Run the shell: `cargo run -p mailbox-rune -- --demo`
//! Capture a scene: `cargo run -p mailbox-rune -- --demo --scene light --snap target/mailbox-rune.png`
//!
//! The installed `mailbox` binary stays Qt/QML until Phase 7 (ADR 0032).

mod accounts;
mod adapter;
mod appearance;
mod attachments;
mod booking_flow;
mod calendar;
mod commands;
mod compose;
mod keyboard;
mod mail;
mod service_adapter;
mod settings;
mod shell;
mod state;
mod theme_editor;

use rune::{App, AppSpec, Titlebar};

const VERSION: &str = match option_env!("MAILBOX_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

fn main() {
    rune::set_app_id(mailbox_core::profile::APP_ID);
    mailbox_core::set_version(VERSION);
    let demo = std::env::args().any(|arg| arg == "--demo") || rune::is_headless();
    let mode = if demo {
        mailbox_app_core::service::Mode::Demo
    } else {
        mailbox_app_core::service::Mode::real(mailbox_core::profile::home())
    };
    mailbox_app_core::service::set_mode(mode);

    let spec = AppSpec {
        fonts: mailbox_ui_rune::typography::FONTS,
        families: mailbox_ui_rune::typography::FAMILIES,
        scenes: state::SCENES,
        min_size: Some((900.0, 520.0)),
        on_key: Some(state::on_key),
        poll: Some(state::poll),
        ..AppSpec::new("Mailbox", (1280.0, 800.0), state::State::init, shell::view)
    };

    App::new(spec)
        .titlebar(
            Titlebar::new(0.0).own_frame(true),
        )
        .run();
}
