//! The core logic: what to do with each key.
//!
//! State machine (`Mode`):
//!
//! ```text
//!            press a letter with variants             `hold_delay` passes
//!   Idle ───────────────────────────────▶ Holding ───────────────────▶ Picking
//!     ▲                                      │                            │
//!     └──── release / other key / mods ──────┘                            │
//!     └────────────────────── pick / Esc / Backspace / other key ─────────┘
//! ```

use std::collections::HashSet;
use std::os::fd::{AsFd, OwnedFd};
use std::time::{Duration, Instant};

use wayland_client::protocol::wl_keyboard;
use wayland_client::QueueHandle;
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2 as KeyboardGrab,
    zwp_input_method_v2::ZwpInputMethodV2 as InputMethod,
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1 as VirtualKeyboard;

use crate::accents;
use crate::keyboard::{Keyboard, Modifiers};
use crate::picker::{Picker, PickerKey, PickerOutcome};
use crate::popup::Popup;

enum Mode {
    /// Nothing in progress: keys are forwarded as they are.
    Idle,
    /// A letter with variants is pressed and not forwarded yet. Waiting for it to be
    /// released (ordinary key) or for the delay to pass (popup).
    Holding(HeldKey),
    /// Popup visible.
    Picking(Picker),
}

#[derive(Clone, Copy)]
struct HeldKey {
    /// evdev code.
    key: u32,
    /// Timestamp of the press, to forward it with its original time.
    time: u32,
    /// The character it produces (with Shift applied: `N`).
    ch: char,
    /// When the popup opens if it's still held.
    popup_at: Instant,
}

/// The input-method protocol is double-buffered: `activate`/`deactivate` pile up
/// and are applied together when `done` arrives.
#[derive(Default)]
struct PendingActivation {
    active: bool,
    /// An `activate` arrived (e.g. a different text field) since the last `done`.
    reactivated: bool,
}

pub struct App {
    qh: QueueHandle<App>,
    input_method: InputMethod,
    /// Keys we don't care about are forwarded to the application through this.
    virtual_keyboard: VirtualKeyboard,
    popup: Popup,
    keyboard: Keyboard,
    /// The virtual keyboard has a keymap. Before that, sending it keys or modifiers
    /// is a protocol error.
    has_keymap: bool,

    /// Only exists while a text field is active.
    grab: Option<KeyboardGrab>,
    pending: PendingActivation,
    /// Number of `done` events received; `commit` must carry it.
    serial: u32,

    mode: Mode,
    /// Keys whose press was NOT forwarded: their release must not be forwarded either.
    suppressed_releases: HashSet<u32>,
    hold_delay: Duration,
    /// Another input method (ibus, fcitx5…) is already in use: we must exit.
    unavailable: bool,
}

impl App {
    pub fn new(
        qh: QueueHandle<App>,
        input_method: InputMethod,
        virtual_keyboard: VirtualKeyboard,
        popup: Popup,
        hold_delay: Duration,
    ) -> Self {
        Self {
            qh,
            input_method,
            virtual_keyboard,
            popup,
            keyboard: Keyboard::new(),
            has_keymap: false,
            grab: None,
            pending: PendingActivation::default(),
            serial: 0,
            mode: Mode::Idle,
            suppressed_releases: HashSet::new(),
            hold_delay,
            unavailable: false,
        }
    }

    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    /// When to wake up even if no events arrive (to open the popup).
    pub fn next_deadline(&self) -> Option<Instant> {
        match &self.mode {
            Mode::Holding(held) => Some(held.popup_at),
            _ => None,
        }
    }

    // ───────────────────────── Input-method events ─────────────────────────

    pub fn on_activate(&mut self) {
        self.pending.active = true;
        self.pending.reactivated = true;
    }

    pub fn on_deactivate(&mut self) {
        self.pending.active = false;
    }

    pub fn on_unavailable(&mut self) {
        eprintln!("no-tengo-enie: another input method is already active (ibus/fcitx5?).");
        self.unavailable = true;
    }

    /// Applies the pending changes: grabs the keyboard when entering a text field
    /// and releases it when leaving.
    pub fn on_done(&mut self) {
        self.serial = self.serial.wrapping_add(1);
        if self.pending.active {
            if self.grab.is_none() {
                self.grab = Some(self.input_method.grab_keyboard(&self.qh, ()));
            }
            if self.pending.reactivated {
                self.reset();
            }
        } else if let Some(grab) = self.grab.take() {
            grab.release();
            self.reset();
            self.suppressed_releases.clear();
        }
        self.pending.reactivated = false;
    }

    // ──────────────────────────── Keyboard events ────────────────────────────

    pub fn on_keymap(&mut self, format: u32, fd: OwnedFd, size: u32) {
        // wlroots sends `no_keymap` (empty) while the seat has no keyboard yet. The
        // virtual keyboard can't take that one: wait for a real keymap.
        if format != wl_keyboard::KeymapFormat::XkbV1 as u32 {
            return;
        }
        // The virtual keyboard uses exactly the same keymap as the real one.
        self.virtual_keyboard.keymap(format, fd.as_fd(), size);
        self.has_keymap = true;
        if let Err(e) = self.keyboard.load_keymap(fd, size as usize) {
            eprintln!("no-tengo-enie: {e}");
        }
    }

    pub fn on_modifiers(&mut self, modifiers: Modifiers) {
        if modifiers != self.keyboard.modifiers() {
            // Keep the order: the held letter was pressed BEFORE this change.
            self.flush_held_key();
        }
        self.keyboard.set_modifiers(modifiers);
        if self.has_keymap {
            let m = modifiers;
            self.virtual_keyboard.modifiers(m.depressed, m.latched, m.locked, m.group);
        }
    }

    pub fn on_key(&mut self, time: u32, key: u32, pressed: bool) {
        if let Mode::Holding(held) = self.mode {
            if !pressed && key == held.key {
                // Short press: behaves like an ordinary key.
                self.mode = Mode::Idle;
                self.suppressed_releases.remove(&key);
                self.forward_key(held.time, key, true);
                self.forward_key(time, key, false);
                return;
            }
            // Any other key: let the held letter go first (fast typing).
            self.flush_held_key();
        }

        if pressed {
            self.on_key_press(time, key);
        } else {
            self.on_key_release(time, key);
        }
    }

    fn on_key_press(&mut self, time: u32, key: u32) {
        if self.handle_picker_key(key) {
            self.suppressed_releases.insert(key);
            return;
        }
        if let Some(ch) = self.accentable_char(key) {
            self.suppressed_releases.insert(key);
            let popup_at = Instant::now() + self.hold_delay;
            self.mode = Mode::Holding(HeldKey { key, time, ch, popup_at });
            return;
        }
        self.forward_key(time, key, true);
    }

    fn on_key_release(&mut self, time: u32, key: u32) {
        if !self.suppressed_releases.remove(&key) {
            self.forward_key(time, key, false);
        }
    }

    /// Call when `next_deadline()` is reached: opens the popup if the letter is still held.
    pub fn on_timeout(&mut self) {
        let Mode::Holding(held) = self.mode else { return };
        if Instant::now() < held.popup_at {
            return;
        }
        // The key is still in `suppressed_releases`: its release will be ignored.
        let candidates = accents::variants_for(held.ch).unwrap_or_default();
        self.mode = match Picker::new(held.ch, candidates) {
            Some(picker) => {
                self.popup.show(&picker);
                Mode::Picking(picker)
            }
            None => Mode::Idle,
        };
    }

    pub fn on_scale_changed(&mut self, scale: i32) {
        if self.popup.set_scale(scale) {
            if let Mode::Picking(picker) = &self.mode {
                self.popup.show(picker);
            }
        }
    }

    // ──────────────────────────────── Helpers ────────────────────────────────

    /// Key pressed while the popup is open. Returns `true` if the popup consumes it.
    fn handle_picker_key(&mut self, key: u32) -> bool {
        let Mode::Picking(picker) = &mut self.mode else { return false };
        let Some(picker_key) = PickerKey::from_key(self.keyboard.keysym(key), key) else {
            return false; // modifier
        };
        match picker.handle(picker_key) {
            PickerOutcome::SelectionChanged => {
                self.popup.show(picker);
                true
            }
            PickerOutcome::Closed { commit, pass_through } => {
                if let Some(text) = commit {
                    self.commit_text(text);
                }
                self.mode = Mode::Idle;
                self.popup.hide();
                !pass_through
            }
        }
    }

    /// The character of `key` if it has variants (and Ctrl/Alt/Super aren't held).
    fn accentable_char(&self, key: u32) -> Option<char> {
        self.keyboard.typed_char(key).filter(|&c| accents::has_variants(c))
    }

    /// Forwards the press of the held letter, if any.
    fn flush_held_key(&mut self) {
        if let Mode::Holding(held) = self.mode {
            self.mode = Mode::Idle;
            self.suppressed_releases.remove(&held.key);
            self.forward_key(held.time, held.key, true);
        }
    }

    /// Back to `Idle` without typing anything.
    fn reset(&mut self) {
        match &self.mode {
            Mode::Holding(held) => {
                self.suppressed_releases.remove(&held.key);
            }
            Mode::Picking(_) => self.popup.hide(),
            Mode::Idle => {}
        }
        self.mode = Mode::Idle;
    }

    fn forward_key(&self, time: u32, key: u32, pressed: bool) {
        if self.has_keymap {
            self.virtual_keyboard.key(time, key, pressed as u32);
        }
    }

    fn commit_text(&self, text: String) {
        self.input_method.commit_string(text);
        self.input_method.commit(self.serial);
    }
}
