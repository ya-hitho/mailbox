//! `mailbox`: the Mailbox desktop app on Rune.
//!
//! Run the shell: `cargo run -p mailbox-rune -- --demo`
//! Capture a scene: `cargo run -p mailbox-rune -- --demo --scene light --snap target/mailbox-rune.png`

mod accounts;
mod adapter;
mod appearance;
mod attachments;
mod booking_flow;
mod calendar;
mod commands;
mod compose;
mod diagnostics;
mod keyboard;
mod keys;
mod launch;
mod mail;
mod platform;
mod service_adapter;
mod settings;
mod shell;
mod state;
mod theme_editor;

use std::path::PathBuf;
use std::sync::Arc;

use rune::{App, AppSpec, Titlebar};

const VERSION: &str = match option_env!("MAILBOX_VERSION") {
    Some(version) => version,
    None => env!("CARGO_PKG_VERSION"),
};

fn relay_mcp(args: &[String]) -> i32 {
    let Some(key) = mailbox_mcp::relay::key_argument(args) else {
        eprintln!("mailbox mcp: give the key: mailbox mcp --key <key> (Settings > AI makes it)");
        return 2;
    };
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("mailbox"));
    let mut start = std::process::Command::new(exe);
    start.arg(mailbox_desktop::notifications::BACKGROUND_FLAG);
    mailbox_mcp::relay::run(&mailbox_core::profile::home(), &key, start)
}

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.first().map(String::as_str) == Some("mcp") {
        std::process::exit(relay_mcp(&raw_args[1..]));
    }
    rune::set_app_id(mailbox_core::profile::APP_ID);
    mailbox_core::set_version(VERSION);
    let cli = launch::Cli::parse(&raw_args);
    if cli.test_notification {
        match platform::send_test_notification() {
            Ok(()) => std::process::exit(0),
            Err(message) => {
                eprintln!("mailbox: {message}");
                std::process::exit(1);
            }
        }
    }

    diagnostics::start();
    let headless = rune::is_headless();
    let demo = cli.demo || headless;
    let mode = if demo {
        mailbox_app_core::service::Mode::Demo
    } else {
        mailbox_app_core::service::Mode::real(mailbox_core::profile::home())
    };
    mailbox_app_core::service::set_mode(mode);

    let mut instance = None;
    let mut sender = None;
    let mut receiver = None;
    if !demo {
        let (tx, rx) = std::sync::mpsc::channel();
        match launch::Instance::acquire(
            &launch::data_dir(),
            &cli.requested(),
            cli.silent,
            tx.clone(),
        ) {
            Ok(Some(owner)) => {
                instance = Some(owner);
                sender = Some(tx);
                receiver = Some(rx);
            }
            Ok(None) => return,
            Err(error) => {
                eprintln!("mailbox: could not open this profile: {error}");
                std::process::exit(1);
            }
        }
    }

    let profile_lock = instance.as_mut().and_then(|owner| owner.take_lock());
    let options = state::RuntimeOptions {
        handle: None,
        incoming: receiver,
        start_hidden: cli.silent,
        initial: match cli.requested() {
            mailbox_desktop::launch::Launch::Open => None,
            launch => Some(launch::Incoming {
                launch,
                token: std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default(),
            }),
        },
        test_notification: false,
        tray: None,
        tray_actions: None,
        profile_lock,
    };
    let spec = AppSpec {
        fonts: mailbox_ui_rune::typography::FONTS,
        families: mailbox_ui_rune::typography::FAMILIES,
        scenes: state::SCENES,
        min_size: Some((900.0, 520.0)),
        on_key: Some(state::on_key),
        poll: Some(state::poll),
        ..AppSpec::new("Mailbox", (1280.0, 800.0), state::State::init, shell::view)
    };

    let mut app = App::new(spec)
        .titlebar(Titlebar::new(0.0).own_frame(true))
        .keep_running();
    let handle = app.handle();
    if cli.silent && !headless {
        app = app.on_ready(|window| window.hide());
    }
    if let Some(owner) = instance.as_ref() {
        let wake = handle.clone();
        owner.set_wake(move || wake.wake());
    }
    let mut tray = None;
    let mut tray_actions = None;
    if !headless {
        let (actions, received) = std::sync::mpsc::channel();
        let wake = handle.clone();
        match platform::start_tray(actions, Arc::new(move || wake.wake())) {
            Ok(control) => {
                tray = Some(control);
                tray_actions = Some(received);
            }
            Err(message) => {
                log::warn!("{message}");
            }
        }
    }
    let options = state::RuntimeOptions {
        tray,
        tray_actions,
        ..options
    };
    // D-Bus activation (`org.freedesktop.Application`) feeds the same launch queue.
    if !demo && !headless {
        if let Some(sender) = sender.clone() {
            let wake = handle.clone();
            std::thread::Builder::new()
                .name("mailbox-dbus".into())
                .spawn(move || {
                    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                    else {
                        return;
                    };
                    runtime.block_on(async move {
                        match mailbox_desktop::linux::application::serve(move |request| {
                            let _ = sender.send(launch::from_request(request));
                            wake.wake();
                        })
                        .await
                        {
                            Ok(Some(_connection)) => std::future::pending::<()>().await,
                            Ok(None) => {}
                            Err(error) => {
                                log::warn!("no launches from the desktop over D-Bus: {error}");
                            }
                        }
                    });
                })
                .ok();
        }
    }
    let handle_for_state = handle.clone();
    app = app.init(move || {
        state::State::init_with(state::RuntimeOptions {
            handle: Some(handle_for_state),
            ..options
        })
    });
    app = app
        .on_close_request(|s, _| s.close_request())
        .on_close(|s, tx| {
            if s.close_action == settings::CloseAction::Quit {
                tx.quit();
            }
        })
        .on_quit(|s, _| s.on_quit())
        .on_reopen(|s, _has_visible, _| {
            s.show_main_window("");
            true
        });
    app.run();
    if let Some(owner) = instance.as_ref() {
        owner.stop_accepting();
    }
    diagnostics::ended();
}
