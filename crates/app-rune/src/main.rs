//! `mailbox`: the Mailbox desktop app on Rune.
//!
//! Run the shell: `cargo run -p mailbox-rune -- --demo`
//! Capture a scene: `cargo run -p mailbox-rune -- --demo --scene light --snap target/mailbox-rune.png`

mod account_mark;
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
mod signature_editor;
mod signature_images;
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

    diagnostics::startup_trace("diagnostics.start");
    diagnostics::start();
    diagnostics::startup_trace("diagnostics.done");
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

    diagnostics::startup_trace("instance.acquired");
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
    diagnostics::startup_trace("app.new");
    let handle = app.handle();
    if let Some(owner) = instance.as_ref() {
        let wake = handle.clone();
        owner.set_wake(move || wake.wake());
    }
    let mut tray = None;
    let mut tray_actions = None;
    if !headless {
        let (actions, received) = std::sync::mpsc::channel();
        let wake = handle.clone();
        let quit_handle = handle.clone();
        match platform::start_tray(
            actions,
            Arc::new(move || wake.wake()),
            Arc::new(move || quit_handle.quit()),
        ) {
            Ok(control) => {
                tray = Some(control);
                tray_actions = Some(received);
            }
            Err(message) => {
                log::warn!("{message}");
            }
        }
    }
    diagnostics::startup_trace("tray.started");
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
            s.window_shown = false;
            if s.close_action == settings::CloseAction::Quit {
                tx.quit();
            }
        })
        .on_quit(|s, _| s.on_quit())
        .on_reopen(|s, _has_visible, _| {
            s.show_main_window("");
            true
        });
    diagnostics::startup_trace("dbus.spawned");
    // Evaluate the rest of the theme list on a worker after the first frame is on its way, so
    // the theme screen opens with evaluated entries without delaying launch.
    let preload_handle = handle.clone();
    let preload_started = Arc::new(std::sync::atomic::AtomicBool::new(false));
    app = app.on_ready(move |_| {
        if preload_started.swap(true, std::sync::atomic::Ordering::AcqRel) {
            return;
        }
        let handle = preload_handle.clone();
        let spawn_handle = handle.clone();
        handle.update_if(move |state: &mut state::State, _| {
            let Some(preload) = state.theme_editor.entries.take_preload() else {
                return false;
            };
            let install = spawn_handle.clone();
            let _ = std::thread::Builder::new()
                .name("mailbox-themes".into())
                .spawn(move || {
                    let entries = preload.evaluate();
                    install.update_if(move |state, _| {
                        state.theme_editor.entries.install_preloaded(entries);
                        state.screen == state::Screen::Themes
                    });
                });
            false
        });
    });
    if std::env::var_os("MAILBOX_LAUNCH_TRACE").is_some() {
        let printed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        app = app.on_frame_encoded(move |frame| {
            if printed.swap(true, std::sync::atomic::Ordering::Relaxed) {
                return;
            }
            let now = std::time::Instant::now();
            let age_now = rune::process_age().map_or(0.0, |d| d.as_secs_f64() * 1000.0);
            eprintln!(
                "mailbox startup first_frame seq={} update={:?} encode={:?} outcome={:?}",
                frame.seq(),
                frame.update_ms(),
                frame.encode_ms(),
                frame.outcome()
            );
            let mut marks = rune::marks::marks();
            marks.sort_by_key(|(_, at)| *at);
            for (name, at) in marks {
                let at_ms = age_now - now.duration_since(at).as_secs_f64() * 1000.0;
                eprintln!("mailbox startup mark {name:32} {at_ms:8.2} ms");
            }
        });
    }
    diagnostics::startup_trace("run.enter");
    app.run();
    diagnostics::startup_trace("run.exit");
    if let Some(owner) = instance.as_ref() {
        owner.stop_accepting();
    }
    diagnostics::ended();
}
