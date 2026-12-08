//! Demo helper for capture.sh: reads a key script and plays it through a
//! zwp_virtual_keyboard_v1 with a plain US keymap.
//!
//! It is pointed at the *outer* nested niri. A compositor built on smithay hands
//! virtual-keyboard keys straight to the focused window, which here is the window of
//! the *inner* niri; for the inner niri they are ordinary keyboard input, so they go
//! through its input-method grab, where no-tengo-enie sees them.
//!
//! Script, one command per line (`#` starts a comment):
//!   type TEXT     tap each character of TEXT (US layout, Shift added when needed)
//!   tap KEY       press and release KEY (an xkb keysym name: n, Return, Right, 1, question)
//!   press KEY     press KEY and keep it down
//!   release KEY   release KEY
//!   sleep MS      wait
//!   shot NAME     run `$SHOT_CMD NAME` and wait for it

use std::io::{BufRead, Write};
use std::os::fd::{AsFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use wayland_client::{
    delegate_noop,
    globals::{registry_queue_init, GlobalListContents},
    protocol::{wl_registry, wl_seat},
    Connection, Dispatch, QueueHandle,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1 as vkm_v1, zwp_virtual_keyboard_v1 as vk_v1,
};
use xkbcommon::xkb;

struct App;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for App {
    fn event(_: &mut Self, _: &wl_registry::WlRegistry, _: wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(App: ignore wl_seat::WlSeat);
delegate_noop!(App: ignore vkm_v1::ZwpVirtualKeyboardManagerV1);
delegate_noop!(App: ignore vk_v1::ZwpVirtualKeyboardV1);

const SHIFT_KEY: u32 = 42; // evdev KEY_LEFTSHIFT
const SHIFT_MASK: u32 = 1;
const STEP: Duration = Duration::from_millis(70);

struct Kbd {
    conn: Connection,
    vk: vk_v1::ZwpVirtualKeyboardV1,
    keymap: xkb::Keymap,
    start: Instant,
}

impl Kbd {
    fn now(&self) -> u32 {
        self.start.elapsed().as_millis() as u32
    }

    /// evdev code of a keysym, and whether Shift is needed for it.
    fn find(&self, sym: xkb::Keysym) -> Option<(u32, bool)> {
        let (lo, hi) = (self.keymap.min_keycode().raw(), self.keymap.max_keycode().raw());
        for level in 0..2 {
            for kc in lo..=hi {
                let syms = self.keymap.key_get_syms_by_level(xkb::Keycode::new(kc), 0, level);
                if syms.contains(&sym) {
                    return Some((kc - 8, level == 1));
                }
            }
        }
        None
    }

    fn by_name(&self, name: &str) -> (u32, bool) {
        let sym = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
        self.find(sym).unwrap_or_else(|| panic!("no key for keysym {name:?}"))
    }

    fn by_char(&self, c: char) -> (u32, bool) {
        self.find(xkb::utf32_to_keysym(c as u32)).unwrap_or_else(|| panic!("no key for {c:?}"))
    }

    fn key(&self, code: u32, down: bool) {
        self.vk.key(self.now(), code, down as u32);
        self.conn.flush().expect("flush");
    }

    fn press(&self, (code, shift): (u32, bool)) {
        if shift {
            self.key(SHIFT_KEY, true);
            self.vk.modifiers(SHIFT_MASK, 0, 0, 0);
            std::thread::sleep(STEP);
        }
        self.key(code, true);
    }

    fn release(&self, (code, shift): (u32, bool)) {
        self.key(code, false);
        if shift {
            std::thread::sleep(STEP);
            self.key(SHIFT_KEY, false);
            self.vk.modifiers(0, 0, 0, 0);
            self.conn.flush().expect("flush");
        }
    }

    fn tap(&self, k: (u32, bool)) {
        self.press(k);
        std::thread::sleep(STEP);
        self.release(k);
        std::thread::sleep(STEP);
    }
}

fn memfd_with(data: &[u8]) -> std::fs::File {
    let fd = unsafe { libc::memfd_create(c"inject-keymap".as_ptr(), libc::MFD_CLOEXEC) };
    assert!(fd >= 0, "memfd_create failed");
    let mut f = std::fs::File::from(unsafe { OwnedFd::from_raw_fd(fd) });
    f.write_all(data).expect("write keymap");
    f
}

fn main() {
    let conn = Connection::connect_to_env().expect("no Wayland connection");
    let (globals, mut queue) = registry_queue_init::<App>(&conn).expect("registry");
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals.bind(&qh, 1..=7, ()).expect("wl_seat");
    let vkm: vkm_v1::ZwpVirtualKeyboardManagerV1 =
        globals.bind(&qh, 1..=1, ()).expect("no virtual-keyboard-v1");
    let vk = vkm.create_virtual_keyboard(&seat, &qh, ());

    let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let keymap = xkb::Keymap::new_from_names(&ctx, "evdev", "pc105", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
        .expect("us keymap");
    let mut text = keymap.get_as_string(xkb::KEYMAP_FORMAT_TEXT_V1).into_bytes();
    text.push(0);
    let file = memfd_with(&text);
    vk.keymap(1 /* xkb_v1 */, file.as_fd(), text.len() as u32);
    queue.roundtrip(&mut App).expect("roundtrip");

    let k = Kbd { conn, vk, keymap, start: Instant::now() };
    let input: Box<dyn BufRead> = match std::env::args().nth(1) {
        Some(p) => Box::new(std::io::BufReader::new(std::fs::File::open(p).expect("open script"))),
        None => Box::new(std::io::stdin().lock()),
    };
    for line in input.lines() {
        let line = line.expect("read script");
        let line = line.split('#').next().unwrap_or("").trim_end();
        let (cmd, arg) = line.trim_start().split_once(' ').unwrap_or((line.trim_start(), ""));
        match cmd {
            "" => {}
            "type" => arg.chars().for_each(|c| k.tap(k.by_char(c))),
            "tap" => k.tap(k.by_name(arg)),
            "press" => k.press(k.by_name(arg)),
            "release" => k.release(k.by_name(arg)),
            "sleep" => std::thread::sleep(Duration::from_millis(arg.parse().expect("sleep MS"))),
            "shot" => {
                let shot = std::env::var("SHOT_CMD").expect("SHOT_CMD not set");
                let ok = std::process::Command::new("sh")
                    .args(["-c", &format!("{shot} \"$1\""), "sh", arg])
                    .status()
                    .map(|s| s.success())
                    .unwrap_or(false);
                if !ok {
                    eprintln!("inject: shot {arg} failed");
                }
            }
            other => panic!("unknown command {other:?}"),
        }
        queue.roundtrip(&mut App).expect("roundtrip");
    }
}
