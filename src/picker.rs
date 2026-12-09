//! The popup as a data model: which variants there are, which one is selected and
//! what each key does. Knows nothing about Wayland or drawing.

use xkbcommon::xkb::keysyms;

/// evdev codes (linux/input-event-codes.h) of the keys 1..9 on the top row.
const KEY_1: u32 = 2;
const KEY_9: u32 = 10;

/// What a key means while the popup is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKey {
    /// `1`–`9`: pick the variant at that index (starting at 0).
    Choose(usize),
    /// `←` `↑` `Shift+Tab`.
    Previous,
    /// `→` `↓` `Tab`.
    Next,
    /// `Enter`: type the selected variant.
    Confirm,
    /// `Esc`: type the original letter.
    KeepOriginal,
    /// `Backspace` / `Delete`: close without typing anything.
    Cancel,
    /// Any other key (that isn't a modifier).
    Other,
}

impl PickerKey {
    /// Translates a key into its popup action. Modifiers (Shift, Ctrl…) return
    /// `None`: they don't affect the popup and are forwarded to the application.
    pub fn from_key(keysym: u32, evdev_code: u32) -> Option<Self> {
        if is_modifier(keysym) {
            return None;
        }
        let key = match keysym {
            keysyms::KEY_Escape => Self::KeepOriginal,
            keysyms::KEY_BackSpace | keysyms::KEY_Delete => Self::Cancel,
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => Self::Confirm,
            keysyms::KEY_Left | keysyms::KEY_Up | keysyms::KEY_ISO_Left_Tab => Self::Previous,
            keysyms::KEY_Right | keysyms::KEY_Down | keysyms::KEY_Tab => Self::Next,
            _ if (KEY_1..=KEY_9).contains(&evdev_code) => {
                Self::Choose((evdev_code - KEY_1) as usize)
            }
            _ => Self::Other,
        };
        Some(key)
    }
}

/// Regular modifiers (Shift_L..Hyper_R) and the ISO ones (ISO_Lock..ISO_Level5_Lock).
fn is_modifier(keysym: u32) -> bool {
    (keysyms::KEY_Shift_L..=keysyms::KEY_Hyper_R).contains(&keysym)
        || (0xfe01..=0xfe13).contains(&keysym)
}

/// Result of pressing a key while the popup is open.
#[derive(Debug, PartialEq, Eq)]
pub enum PickerOutcome {
    /// The selection changed: redraw. The popup stays open.
    SelectionChanged,
    /// The popup closes.
    Closed {
        /// Text to type into the application, if any.
        commit: Option<String>,
        /// If `true`, the key wasn't meant for the popup and must be processed as
        /// an ordinary key press (after typing `commit`).
        pass_through: bool,
    },
}

/// State of the open popup.
#[derive(Debug)]
pub struct Picker {
    /// The letter that was held down (n).
    base: char,
    /// Its variants (ñ…). Never empty.
    candidates: Vec<String>,
    selected: usize,
}

impl Picker {
    /// `None` if there are no variants.
    pub fn new(base: char, candidates: Vec<String>) -> Option<Self> {
        if candidates.is_empty() {
            return None;
        }
        Some(Self { base, candidates, selected: 0 })
    }

    pub fn candidates(&self) -> &[String] {
        &self.candidates
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn handle(&mut self, key: PickerKey) -> PickerOutcome {
        let n = self.candidates.len();
        match key {
            PickerKey::Previous => {
                self.selected = (self.selected + n - 1) % n;
                PickerOutcome::SelectionChanged
            }
            PickerKey::Next => {
                self.selected = (self.selected + 1) % n;
                PickerOutcome::SelectionChanged
            }
            PickerKey::Confirm => self.close_with(self.candidates[self.selected].clone()),
            PickerKey::Choose(i) if i < n => self.close_with(self.candidates[i].clone()),
            PickerKey::KeepOriginal => self.close_with(self.base.to_string()),
            PickerKey::Cancel => PickerOutcome::Closed { commit: None, pass_through: false },
            // A number with no variant, or any other key: type the original letter
            // and let the key go on its way.
            PickerKey::Choose(_) | PickerKey::Other => PickerOutcome::Closed {
                commit: Some(self.base.to_string()),
                pass_through: true,
            },
        }
    }

    fn close_with(&self, text: String) -> PickerOutcome {
        PickerOutcome::Closed { commit: Some(text), pass_through: false }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picker() -> Picker {
        Picker::new('a', vec!["á".into(), "à".into(), "â".into()]).unwrap()
    }

    fn closed(commit: Option<&str>, pass_through: bool) -> PickerOutcome {
        PickerOutcome::Closed { commit: commit.map(String::from), pass_through }
    }

    #[test]
    fn navigation_wraps_around() {
        let mut p = picker();
        assert_eq!(p.handle(PickerKey::Previous), PickerOutcome::SelectionChanged);
        assert_eq!(p.selected(), 2);
        p.handle(PickerKey::Next);
        assert_eq!(p.selected(), 0);
    }

    #[test]
    fn confirm_writes_selected() {
        let mut p = picker();
        p.handle(PickerKey::Next);
        assert_eq!(p.handle(PickerKey::Confirm), closed(Some("à"), false));
    }

    #[test]
    fn number_keys() {
        assert_eq!(picker().handle(PickerKey::Choose(2)), closed(Some("â"), false));
        // Out of range: like any other key.
        assert_eq!(picker().handle(PickerKey::Choose(5)), closed(Some("a"), true));
    }

    #[test]
    fn escape_cancel_and_other() {
        assert_eq!(picker().handle(PickerKey::KeepOriginal), closed(Some("a"), false));
        assert_eq!(picker().handle(PickerKey::Cancel), closed(None, false));
        assert_eq!(picker().handle(PickerKey::Other), closed(Some("a"), true));
    }

    #[test]
    fn key_translation() {
        assert_eq!(PickerKey::from_key(keysyms::KEY_Shift_L, 42), None);
        assert_eq!(PickerKey::from_key(keysyms::KEY_Escape, 1), Some(PickerKey::KeepOriginal));
        assert_eq!(PickerKey::from_key(keysyms::KEY_1, KEY_1), Some(PickerKey::Choose(0)));
        assert_eq!(PickerKey::from_key(keysyms::KEY_x, 45), Some(PickerKey::Other));
    }
}
