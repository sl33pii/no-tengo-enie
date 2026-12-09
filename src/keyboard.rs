//! Keyboard state with xkbcommon: keymap, modifiers and which character each key
//! produces.

use std::os::fd::OwnedFd;

use xkbcommon::xkb;

/// evdev keycodes start at 0; xkb ones start at 8.
const EVDEV_TO_XKB: u32 = 8;

/// Modifier masks as sent by the compositor.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Modifiers {
    pub depressed: u32,
    pub latched: u32,
    pub locked: u32,
    pub group: u32,
}

pub struct Keyboard {
    context: xkb::Context,
    /// `None` until the first keymap arrives.
    state: Option<xkb::State>,
    modifiers: Modifiers,
}

impl Keyboard {
    pub fn new() -> Self {
        Self {
            context: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            state: None,
            modifiers: Modifiers::default(),
        }
    }

    /// Loads an XKB keymap (text format v1) from the fd sent by the compositor.
    pub fn load_keymap(&mut self, fd: OwnedFd, size: usize) -> Result<(), &'static str> {
        // SAFETY: the fd is a keymap of `size` bytes the compositor just sent us.
        let keymap = unsafe {
            xkb::Keymap::new_from_fd(
                &self.context,
                fd,
                size,
                xkb::KEYMAP_FORMAT_TEXT_V1,
                xkb::KEYMAP_COMPILE_NO_FLAGS,
            )
        };
        let keymap = keymap.ok().flatten().ok_or("could not read the keymap")?;
        let mut state = xkb::State::new(&keymap);
        apply_modifiers(&mut state, self.modifiers);
        self.state = Some(state);
        Ok(())
    }

    pub fn modifiers(&self) -> Modifiers {
        self.modifiers
    }

    pub fn set_modifiers(&mut self, modifiers: Modifiers) {
        self.modifiers = modifiers;
        if let Some(state) = self.state.as_mut() {
            apply_modifiers(state, modifiers);
        }
    }

    /// The character `key` would type with the current modifiers, if it is exactly
    /// one and Ctrl/Alt/Super aren't held (so shortcuts are left alone).
    pub fn typed_char(&self, key: u32) -> Option<char> {
        let state = self.state.as_ref()?;
        let shortcut_mods = [xkb::MOD_NAME_CTRL, xkb::MOD_NAME_ALT, xkb::MOD_NAME_LOGO];
        if shortcut_mods
            .iter()
            .any(|m| state.mod_name_is_active(m, xkb::STATE_MODS_EFFECTIVE))
        {
            return None;
        }
        let text = state.key_get_utf8(xkb_keycode(key));
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Some(c),
            _ => None,
        }
    }

    /// The keysym of `key` (0 if there is no keymap yet).
    pub fn keysym(&self, key: u32) -> u32 {
        self.state
            .as_ref()
            .map(|state| state.key_get_one_sym(xkb_keycode(key)).raw())
            .unwrap_or(0)
    }
}

fn xkb_keycode(evdev_code: u32) -> xkb::Keycode {
    xkb::Keycode::new(evdev_code + EVDEV_TO_XKB)
}

fn apply_modifiers(state: &mut xkb::State, m: Modifiers) {
    state.update_mask(m.depressed, m.latched, m.locked, 0, 0, m.group);
}
