//! no-tengo-enie — hold a letter down to pick an accented variant
//! (n → ñ, a → á, ? → ¿ …), like the "press and hold" of KDE Plasma.
//!
//! It works as a Wayland *input method* (protocol input-method-unstable-v2):
//!   1. When an application activates a text field (text-input-v3), the compositor
//!      tells us (`activate`) and we "grab" the keyboard (`grab_keyboard`).
//!   2. Every key goes through here. Ordinary keys are forwarded at once to the
//!      application through a virtual keyboard (virtual-keyboard-unstable-v1).
//!   3. Letters with variants (see `config::ACCENTS`) are held back: if released
//!      quickly they are forwarded as they are; if held longer than `--delay` ms a
//!      popup is shown.
//!   4. The chosen variant is typed with the input method's `commit_string`.
//!
//! Modules:
//!   - `config`   — everything configurable (variant table, colours, sizes…).
//!   - `accents`  — looking up the variants of a letter.
//!   - `keyboard` — keymap and modifiers (xkbcommon).
//!   - `picker`   — the popup as data: selection and what each key does.
//!   - `app`      — the state machine that decides what to do with each key.
//!   - `render`   — drawing the popup (cairo + pango).
//!   - `popup`    — showing that drawing on the Wayland surface.
//!   - `wayland`  — connecting to the compositor and dispatching its events.
//!
//! See README.md for details and how to extend it.

mod accents;
mod app;
mod config;
mod keyboard;
mod picker;
mod popup;
mod render;
mod wayland;

use std::os::fd::AsRawFd;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use wayland_client::{backend::WaylandError, Connection, EventQueue};

use crate::app::App;

fn main() -> ExitCode {
    let Some(delay_ms) = parse_args() else {
        return ExitCode::SUCCESS;
    };

    let (conn, queue, app) = match wayland::connect(Duration::from_millis(delay_ms)) {
        Ok(parts) => parts,
        Err(e) => {
            eprintln!("no-tengo-enie: {e}");
            return ExitCode::FAILURE;
        }
    };
    run(conn, queue, app)
}

/// Returns the delay in ms, or `None` if only the help had to be shown.
fn parse_args() -> Option<u64> {
    let mut delay = config::DEFAULT_DELAY_MS;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--delay" | "-d" => {
                delay = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(config::DEFAULT_DELAY_MS);
            }
            "--help" | "-h" => {
                println!(
                    "no-tengo-enie [--delay MS]   (default {} ms)",
                    config::DEFAULT_DELAY_MS
                );
                return None;
            }
            _ => {}
        }
    }
    Some(delay)
}

/// Event loop: handles whatever arrives from Wayland and, while a letter is held,
/// wakes up in time to open the popup.
fn run(conn: Connection, mut queue: EventQueue<App>, mut app: App) -> ExitCode {
    loop {
        // If the compositor closes the connection (e.g. niri exits), quit without error.
        if queue.dispatch_pending(&mut app).is_err() || conn.flush().is_err() {
            return ExitCode::SUCCESS;
        }

        if app.is_unavailable() {
            return ExitCode::FAILURE;
        }

        if let Some(guard) = queue.prepare_read() {
            let timeout = poll_timeout_ms(app.next_deadline());
            if wait_readable(guard.connection_fd().as_raw_fd(), timeout) {
                if let Err(e) = guard.read() {
                    let would_block = matches!(&e, WaylandError::Io(io) if io.kind() == std::io::ErrorKind::WouldBlock);
                    if !would_block {
                        eprintln!("no-tengo-enie: connection lost: {e}");
                        return ExitCode::SUCCESS;
                    }
                }
            }
        }
        app.on_timeout();
    }
}

fn poll_timeout_ms(deadline: Option<Instant>) -> i32 {
    match deadline {
        Some(d) => d.saturating_duration_since(Instant::now()).as_millis() as i32 + 1,
        None => -1,
    }
}

fn wait_readable(fd: i32, timeout_ms: i32) -> bool {
    let mut pfd = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: `pfd` is a valid pollfd for the duration of the call.
    unsafe { libc::poll(&mut pfd, 1, timeout_ms) > 0 }
}
