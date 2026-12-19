//! The keys MagPlay handles itself, and the command each sends (`docs/key-command-parity.md`).
//!
//! The one key map: a key becomes a `Command`, which goes the same way as a protocol line
//! (coding rulebook §13). Built so far (M1.9): `Space`, `f` and `Esc`. The rest of the table
//! comes with its commands; keys MagPlay does not handle go to the host in M4.2.

use crate::window::FullScreen;
use magplay_core::command::{Command, Window};
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// The command for a key pressed with `mods`, while the window is or is not full screen;
/// `None` for a key MagPlay does not handle.
#[must_use]
pub fn command(key: &Key, mods: ModifiersState, fullscreen: FullScreen) -> Option<Command> {
    let plain = !(mods.control_key() || mods.alt_key() || mods.super_key());
    let set_fullscreen = |on| Command::Window(Window { fullscreen: Some(on), size: None });
    match key {
        Key::Named(NamedKey::Space) if plain && !mods.shift_key() => Some(Command::Toggle),
        Key::Character(c) if plain && c.as_str() == "f" => Some(set_fullscreen(fullscreen == FullScreen::Off)),
        // Only while full screen: otherwise Esc is the host's (D8: back).
        Key::Named(NamedKey::Escape) if plain && fullscreen == FullScreen::On => Some(set_fullscreen(false)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, fullscreen: FullScreen) -> Option<Command> {
        command(&key, ModifiersState::empty(), fullscreen)
    }

    fn fill(on: bool) -> Option<Command> {
        Some(Command::Window(Window { fullscreen: Some(on), size: None }))
    }

    #[test]
    fn space_toggles() {
        assert_eq!(press(Key::Named(NamedKey::Space), FullScreen::Off), Some(Command::Toggle));
    }

    #[test]
    fn f_sets_full_screen_to_the_opposite_of_now() {
        assert_eq!(press(Key::Character("f".into()), FullScreen::Off), fill(true));
        assert_eq!(press(Key::Character("f".into()), FullScreen::On), fill(false));
    }

    #[test]
    fn esc_leaves_full_screen_only_while_full_screen() {
        assert_eq!(press(Key::Named(NamedKey::Escape), FullScreen::On), fill(false));
        assert_eq!(press(Key::Named(NamedKey::Escape), FullScreen::Off), None);
    }

    #[test]
    fn shift_f_and_ctrl_space_are_not_these_keys() {
        // Shift+F gives "F", which is not "f"; Ctrl+Space and Shift+Space are the host's.
        assert_eq!(press(Key::Character("F".into()), FullScreen::Off), None);
        assert_eq!(command(&Key::Named(NamedKey::Space), ModifiersState::CONTROL, FullScreen::Off), None);
        assert_eq!(command(&Key::Named(NamedKey::Space), ModifiersState::SHIFT, FullScreen::Off), None);
    }

    #[test]
    fn keys_the_host_uses_are_left_to_it() {
        // Magvault's Logging keys (docs/key-command-parity.md) go to the host.
        for key in ["m", "o", "i", "1", "n", "["] {
            assert_eq!(press(Key::Character(key.into()), FullScreen::Off), None, "{key}");
        }
    }
}
