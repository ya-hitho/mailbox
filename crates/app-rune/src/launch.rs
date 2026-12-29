//! Launch routing and the profile's launcher socket.
//!
//! The protocol is the one the Qt app uses on `launcher.sock` in the profile's data folder, so
//! the desktop entry, D-Bus activation and `mailbox --toggle` keep working.

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::UnixDatagram;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mailbox_app_core::profile::{LockError, ProfileLock};
use mailbox_core::ipc::SocketPath;
use mailbox_desktop::launch::Launch;
use mailbox_desktop::mailto::Mailto;
use serde_json::Value;

const SOCKET: &str = "launcher.sock";

/// A launch request the running process must handle on its UI thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Incoming {
    pub launch: Launch,
    pub token: String,
}

/// One desktop activation request as an incoming launch.
pub fn from_request(request: mailbox_desktop::launch::Request) -> Incoming {
    let mailbox_desktop::launch::Request { launch, token: value } = request;
    Incoming { launch, token: String::from(value) }
}

/// The JSON fields of a `mailto:` link, back from [`Mailto::to_json`].
fn mailto_from_json(text: &str) -> Option<Mailto> {
    let value: Value = serde_json::from_str(text).ok()?;
    let field = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    Some(Mailto {
        to: field("to"),
        cc: field("cc"),
        bcc: field("bcc"),
        subject: field("subject"),
        body: field("body"),
    })
}

/// The launcher socket payload, before the activation token.
pub fn payload(launch: &Launch) -> Vec<u8> {
    match launch {
        Launch::Open => Vec::new(),
        Launch::Compose => b"compose\n".to_vec(),
        Launch::Mailto(fields) => format!("mailto\n{}\n", fields.to_json()).into_bytes(),
        Launch::Toggle => b"toggle\n".to_vec(),
    }
}

/// Reads a launcher payload: the launch and the activation token that follows it.
pub fn parse_payload(bytes: &[u8]) -> Option<Incoming> {
    let text = std::str::from_utf8(bytes).ok()?;
    if let Some(rest) = text.strip_prefix("toggle\n") {
        return Some(Incoming {
            launch: Launch::Toggle,
            token: rest.to_owned(),
        });
    }
    if let Some(rest) = text.strip_prefix("compose\n") {
        return Some(Incoming {
            launch: Launch::Compose,
            token: rest.to_owned(),
        });
    }
    if let Some(rest) = text.strip_prefix("mailto\n") {
        let (json, token) = rest.split_once('\n')?;
        return Some(Incoming {
            launch: Launch::Mailto(mailto_from_json(json)?),
            token: token.to_owned(),
        });
    }
    Some(Incoming {
        launch: Launch::Open,
        token: text.to_owned(),
    })
}

/// What the process command line asks for. Unknown flags belong to Rune and are left alone.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cli {
    pub demo: bool,
    pub silent: bool,
    pub test_notification: bool,
    pub launch: Option<Launch>,
    pub links: Vec<String>,
}

impl Cli {
    pub fn parse(args: &[String]) -> Self {
        let demo = args.iter().any(|arg| arg == "--demo");
        let silent = args
            .iter()
            .any(|arg| mailbox_desktop::notifications::is_silent(arg));
        let test_notification = args.iter().any(|arg| arg == "--test-notification");
        let toggle = args.iter().any(|arg| arg == "--toggle");
        let compose = args.iter().any(|arg| arg == "--compose");
        let links: Vec<String> = args
            .iter()
            .filter(|arg| arg.len() >= 7 && arg[..7].eq_ignore_ascii_case("mailto:"))
            .cloned()
            .collect();
        let mut launch = if toggle {
            Some(Launch::Toggle)
        } else {
            match Launch::of_links(args.iter().map(String::as_str)) {
                Launch::Open if compose => Some(Launch::Compose),
                Launch::Open => None,
                other => Some(other),
            }
        };
        if launch == Some(Launch::Open) {
            launch = None;
        }
        Self {
            demo,
            silent,
            test_notification,
            launch,
            links,
        }
    }

    pub fn requested(&self) -> Launch {
        self.launch.clone().unwrap_or(Launch::Open)
    }
}

type Wake = Arc<Mutex<Option<Arc<dyn Fn() + Send + Sync>>>>;

/// The running instance: the profile lock plus the launcher socket.
pub struct Instance {
    profile: Option<ProfileLock>,
    socket: UnixDatagram,
    endpoint: SocketPath,
    stop: Arc<AtomicBool>,
    wake: Wake,
}

impl Instance {
    /// Takes the profile lock and binds `launcher.sock`. `None` means another process owns the
    /// profile and has the launch (unless `silent`, which never wakes it for `Open`).
    pub fn acquire(
        data: &Path,
        launch: &Launch,
        silent: bool,
        send: Sender<Incoming>,
    ) -> io::Result<Option<Self>> {
        let endpoint = SocketPath::new(data, SOCKET)?;
        let deadline = Instant::now() + Duration::from_secs(3);
        let token = std::env::var("XDG_ACTIVATION_TOKEN").unwrap_or_default();
        let sender = UnixDatagram::unbound()?;
        sender.set_nonblocking(true)?;
        loop {
            match ProfileLock::acquire_with_legacy_dir(data) {
                Ok(profile) => {
                    match fs::symlink_metadata(&endpoint.path) {
                        Ok(meta) if meta.file_type().is_socket() => {
                            fs::remove_file(&endpoint.path)?
                        }
                        Ok(_) => {
                            return Err(io::Error::other(format!("{SOCKET} is not a socket")));
                        }
                        Err(error) if error.kind() == ErrorKind::NotFound => {}
                        Err(error) => return Err(error),
                    }
                    let socket = UnixDatagram::bind(&endpoint.path)?;
                    fs::set_permissions(
                        &endpoint.path,
                        <std::fs::Permissions as PermissionsExt>::from_mode(0o600),
                    )?;
                    socket.set_nonblocking(true)?;
                    let stop = Arc::new(AtomicBool::new(false));
                    let wake: Wake = Arc::new(Mutex::new(None));
                    Self::spawn_listener(
                        socket.try_clone()?,
                        stop.clone(),
                        wake.clone(),
                        send,
                    );
                    return Ok(Some(Self {
                        profile: Some(profile),
                        socket,
                        endpoint,
                        stop,
                        wake,
                    }));
                }
                Err(LockError::InUse { .. }) => {
                    if silent && matches!(launch, Launch::Open) {
                        return Ok(None);
                    }
                }
                Err(LockError::Io { source, .. }) => return Err(source),
            }
            let mut bytes = payload(launch);
            if token.len() <= 4096 {
                bytes.extend_from_slice(token.as_bytes());
            }
            match sender.send_to(&bytes, &endpoint.path) {
                Ok(_) => return Ok(None),
                Err(error)
                    if matches!(
                        error.kind(),
                        ErrorKind::NotFound | ErrorKind::ConnectionRefused | ErrorKind::WouldBlock
                    ) && Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(error) => return Err(error),
            }
        }
    }

    fn spawn_listener(
        socket: UnixDatagram,
        stop: Arc<AtomicBool>,
        wake: Wake,
        send: Sender<Incoming>,
    ) {
        std::thread::Builder::new()
            .name("mailbox-launcher".into())
            .spawn(move || {
                let mut buffer = vec![0u8; 64 * 1024];
                while !stop.load(Ordering::Relaxed) {
                    match socket.recv(&mut buffer) {
                        Ok(size) => {
                            if let Some(incoming) = parse_payload(&buffer[..size]) {
                                let _ = send.send(incoming);
                                if let Some(wake) =
                                    wake.lock().ok().and_then(|slot| slot.as_ref().cloned())
                                {
                                    wake();
                                }
                            }
                        }
                        Err(error) if error.kind() == ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(15));
                        }
                        Err(_) => break,
                    }
                }
            })
            .expect("the launcher thread starts");
    }

    /// Hands the profile writer lock to the app's profile session.
    pub fn take_lock(&mut self) -> Option<ProfileLock> {
        self.profile.take()
    }

    /// Wakes the UI loop when a launch arrives (set from `AppHandle::wake`).
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        if let Ok(mut slot) = self.wake.lock() {
            *slot = Some(Arc::new(wake));
        }
    }

    pub fn stop_accepting(&self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Err(error) = fs::remove_file(&self.endpoint.path) {
            log::warn!("could not remove the launcher socket: {error}");
        }
    }

    /// Keeps the socket descriptor field alive next to the listener clone.
    pub fn is_bound(&self) -> bool {
        self.socket.local_addr().is_ok()
    }
}

/// The profile data folder that holds `launcher.sock`.
pub fn data_dir() -> PathBuf {
    mailbox_core::profile::home()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn payloads_round_trip() {
        let activation = String::from("wayland-activation-1");
        for launch in [
            Launch::Open,
            Launch::Compose,
            Launch::Toggle,
            Launch::Mailto(Mailto {
                to: "a@example.com".into(),
                subject: "Hi\nthere".into(),
                ..Mailto::default()
            }),
        ] {
            let mut bytes = payload(&launch);
            bytes.extend_from_slice(activation.as_bytes());
            let incoming = parse_payload(&bytes).expect("payload");
            assert_eq!(incoming.launch, launch);
            assert_eq!(incoming.token, activation);
        }
    }

    #[test]
    fn command_line_flags() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let demo = Cli::parse(&args(&["--demo"]));
        assert!(demo.demo);
        assert_eq!(demo.launch, None);
        let toggle = Cli::parse(&args(&["--toggle"]));
        assert_eq!(toggle.launch, Some(Launch::Toggle));
        let compose = Cli::parse(&args(&["--compose"]));
        assert_eq!(compose.launch, Some(Launch::Compose));
        let silent = Cli::parse(&args(&["--background"]));
        assert!(silent.silent);
        let link = Cli::parse(&args(&["mailto:a@example.com?subject=Test"]));
        assert!(matches!(link.launch, Some(Launch::Mailto(_))));
        assert_eq!(link.links.len(), 1);
    }
}
