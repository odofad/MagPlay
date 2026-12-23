//! The keys MagPlay handles itself, and the command each sends (`docs/key-command-parity.md`).
//!
//! The one key map: a key becomes a `Command`, which goes the same way as a protocol line
//! (coding rulebook §13). A key whose command takes a value works it out from the state the
//! window is told of (full screen, mute). Keys MagPlay does not handle go to the host in M4.2.

use crate::window::FullScreen;
use magplay_core::command::{Audio, Command, Window};
use magplay_core::sound::Muted;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// The state a key's value is worked out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// Whether the window fills the screen.
    pub fullscreen: FullScreen,
    /// Whether sound is muted.
    pub muted: Muted,
}

/// The command for a key pressed with `mods`, given the state `now`; `None` for a key
/// MagPlay does not handle.
#[must_use]
pub fn command(key: &Key, mods: ModifiersState, now: Now) -> Option<Command> {
    let plain = !(mods.control_key() || mods.alt_key() || mods.super_key());
    let set_fullscreen = |on| Command::Window(Window { fullscreen: Some(on), size: None });
    let set_mute = |on| Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(on) });
    match key {
        Key::Named(NamedKey::Space) if plain && !mods.shift_key() => Some(Command::Toggle),
        Key::Character(c) if plain && c.as_str() == "f" => Some(set_fullscreen(now.fullscreen == FullScreen::Off)),
        // Only while full screen: otherwise Esc is the host's (D8: back).
        Key::Named(NamedKey::Escape) if plain && now.fullscreen == FullScreen::On => Some(set_fullscreen(false)),
        // Shift+M gives "M"; plain m is the host's (Logging: mark).
        Key::Character(c) if plain && c.as_str() == "M" => Some(set_mute(now.muted == Muted::Off)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(key: Key, fullscreen: FullScreen) -> Option<Command> {
        command(&key, ModifiersState::empty(), Now { fullscreen, muted: Muted::Off })
    }

    fn press_muted(key: Key, muted: Muted) -> Option<Command> {
        command(&key, ModifiersState::empty(), Now { fullscreen: FullScreen::Off, muted })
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
    fn shift_m_sets_mute_to_the_opposite_of_now_and_plain_m_is_the_hosts() {
        let mute = |on| Some(Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(on) }));
        assert_eq!(press_muted(Key::Character("M".into()), Muted::Off), mute(true));
        assert_eq!(press_muted(Key::Character("M".into()), Muted::On), mute(false));
        assert_eq!(press_muted(Key::Character("m".into()), Muted::Off), None);
    }

    #[test]
    fn shift_f_and_ctrl_space_are_not_these_keys() {
        // Shift+F gives "F", which is not "f"; Ctrl+Space and Shift+Space are the host's.
        assert_eq!(press(Key::Character("F".into()), FullScreen::Off), None);
        assert_eq!(
            command(
                &Key::Named(NamedKey::Space),
                ModifiersState::CONTROL,
                Now { fullscreen: FullScreen::Off, muted: Muted::Off }
            ),
            None
        );
        assert_eq!(
            command(
                &Key::Named(NamedKey::Space),
                ModifiersState::SHIFT,
                Now { fullscreen: FullScreen::Off, muted: Muted::Off }
            ),
            None
        );
    }

    #[test]
    fn keys_the_host_uses_are_left_to_it() {
        // Magvault's Logging keys (docs/key-command-parity.md) go to the host.
        for key in ["m", "o", "i", "1", "n", "["] {
            assert_eq!(press(Key::Character(key.into()), FullScreen::Off), None, "{key}");
        }
    }
}
