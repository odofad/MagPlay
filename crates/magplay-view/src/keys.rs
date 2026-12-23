//! The keys MagPlay handles itself, and the command each sends (`docs/key-command-parity.md`).
//!
//! The one key map: a key becomes a `Command`, which goes the same way as a protocol line
//! (coding rulebook §13). A key whose command takes a value works it out from the state the
//! window is told of (full screen, mute). Keys MagPlay does not handle go to the host in M4.2.

use crate::window::FullScreen;
use magplay_core::command::{Audio, Command, Rate, Window};
use magplay_core::player::readout::Overlay;
use magplay_core::sound::Muted;
use winit::keyboard::{Key, ModifiersState, NamedKey};

/// The state a key's value is worked out from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// Whether the window fills the screen.
    pub fullscreen: FullScreen,
    /// Whether sound is muted.
    pub muted: Muted,
    /// Whether `k` is held down (Resolve-style stepping with `j` and `l`).
    pub k_held: Held,
    /// One second of the open clip's frames, rounded (24 at 23.976, 30 at 29.97); 0 with no clip.
    pub frames_in_a_second: u32,
    /// The shuttle rate now.
    pub rate: Rate,
    /// Whether the overlay is drawn.
    pub overlay: Overlay,
}

/// Whether a key is held down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Down.
    Yes,
    /// Up.
    No,
}

/// The command for a key pressed with `mods`, given the state `now`; `None` for a key
/// MagPlay does not handle.
#[must_use]
pub fn command(key: &Key, mods: ModifiersState, now: Now) -> Option<Command> {
    let plain = !(mods.control_key() || mods.alt_key() || mods.super_key());
    let set_fullscreen = |on| Command::Window(Window { fullscreen: Some(on), size: None });
    let set_mute = |on| Command::Audio(Audio { channels: None, map: None, volume: None, mute: Some(on) });
    let step = |frames: i64| Some(Command::Step { frames });
    let second = i64::from(now.frames_in_a_second);
    match key {
        Key::Named(NamedKey::Space) if plain && !mods.shift_key() => Some(Command::Toggle),
        Key::Named(NamedKey::ArrowRight) if plain && !mods.shift_key() => step(1),
        Key::Named(NamedKey::ArrowLeft) if plain && !mods.shift_key() => step(-1),
        Key::Named(NamedKey::ArrowRight) if plain && second > 0 => step(second),
        Key::Named(NamedKey::ArrowLeft) if plain && second > 0 => step(-second),
        // Resolve-style: with k held, l and j step one frame.
        Key::Character(c) if plain && now.k_held == Held::Yes && c.as_str() == "l" => step(1),
        Key::Character(c) if plain && now.k_held == Held::Yes && c.as_str() == "j" => step(-1),
        Key::Character(c) if plain && c.as_str() == "k" => Some(Command::Rate { value: Rate::Pause }),
        // l: forward, and each further press doubles, to 8×; j: backwards, then -2× and stays.
        Key::Character(c) if plain && c.as_str() == "l" => Some(Command::Rate { value: faster_forward(now.rate) }),
        Key::Character(c) if plain && c.as_str() == "j" => Some(Command::Rate { value: faster_back(now.rate) }),
        Key::Character(c) if plain && c.as_str() == "f" => Some(set_fullscreen(now.fullscreen == FullScreen::Off)),
        // Only while full screen: otherwise Esc is the host's (D8: back).
        Key::Named(NamedKey::Escape) if plain && now.fullscreen == FullScreen::On => Some(set_fullscreen(false)),
        // Shift+M gives "M"; plain m is the host's (Logging: mark).
        Key::Character(c) if plain && c.as_str() == "M" => Some(set_mute(now.muted == Muted::Off)),
        // Shift+O gives "O"; plain o is the host's (Logging: voice-over).
        Key::Character(c) if plain && c.as_str() == "O" => {
            Some(Command::Overlay { on: now.overlay == Overlay::Hidden, title: None })
        }
        _ => None,
    }
}

/// The rate after `j`: −1× from pause or forward; from −1× on, −2× (PLAN §11: the most in
/// reverse).
fn faster_back(now: Rate) -> Rate {
    match now {
        Rate::Back1 | Rate::Back2 => Rate::Back2,
        Rate::Pause | Rate::Forward1 | Rate::Forward2 | Rate::Forward4 | Rate::Forward8 => Rate::Back1,
    }
}

/// The rate after `l`: 1× from pause or reverse; otherwise twice the rate, to 8×.
fn faster_forward(now: Rate) -> Rate {
    match now {
        Rate::Forward1 => Rate::Forward2,
        Rate::Forward2 => Rate::Forward4,
        Rate::Forward4 | Rate::Forward8 => Rate::Forward8,
        Rate::Pause | Rate::Back1 | Rate::Back2 => Rate::Forward1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Now = Now {
        fullscreen: FullScreen::Off,
        muted: Muted::Off,
        k_held: Held::No,
        frames_in_a_second: 25,
        rate: Rate::Pause,
        overlay: Overlay::Shown,
    };

    fn press(key: Key, fullscreen: FullScreen) -> Option<Command> {
        command(&key, ModifiersState::empty(), Now { fullscreen, ..NOW })
    }

    fn press_muted(key: Key, muted: Muted) -> Option<Command> {
        command(&key, ModifiersState::empty(), Now { muted, ..NOW })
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
    fn shift_o_sets_the_overlay_to_the_opposite_of_now_and_plain_o_is_the_hosts() {
        let overlay = |on| Some(Command::Overlay { on, title: None });
        let o = Key::Character("O".into());
        assert_eq!(command(&o, ModifiersState::empty(), Now { overlay: Overlay::Shown, ..NOW }), overlay(false));
        assert_eq!(command(&o, ModifiersState::empty(), Now { overlay: Overlay::Hidden, ..NOW }), overlay(true));
        assert_eq!(press(Key::Character("o".into()), FullScreen::Off), None);
    }

    #[test]
    fn shift_f_and_ctrl_space_are_not_these_keys() {
        // Shift+F gives "F", which is not "f"; Ctrl+Space and Shift+Space are the host's.
        assert_eq!(press(Key::Character("F".into()), FullScreen::Off), None);
        assert_eq!(command(&Key::Named(NamedKey::Space), ModifiersState::CONTROL, NOW), None);
        assert_eq!(command(&Key::Named(NamedKey::Space), ModifiersState::SHIFT, NOW), None);
    }

    #[test]
    fn the_arrows_step_a_frame_and_with_shift_a_second_of_frames() {
        let step = |n| Some(Command::Step { frames: n });
        assert_eq!(press(Key::Named(NamedKey::ArrowRight), FullScreen::Off), step(1));
        assert_eq!(press(Key::Named(NamedKey::ArrowLeft), FullScreen::Off), step(-1));
        assert_eq!(command(&Key::Named(NamedKey::ArrowRight), ModifiersState::SHIFT, NOW), step(25));
        assert_eq!(command(&Key::Named(NamedKey::ArrowLeft), ModifiersState::SHIFT, NOW), step(-25));
        let no_clip = Now { frames_in_a_second: 0, ..NOW };
        assert_eq!(command(&Key::Named(NamedKey::ArrowLeft), ModifiersState::SHIFT, no_clip), None);
        assert_eq!(command(&Key::Named(NamedKey::ArrowRight), ModifiersState::CONTROL, NOW), None, "the host's");
    }

    #[test]
    fn with_k_held_l_and_j_step_a_frame() {
        let held = Now { k_held: Held::Yes, ..NOW };
        assert_eq!(
            command(&Key::Character("l".into()), ModifiersState::empty(), held),
            Some(Command::Step { frames: 1 })
        );
        assert_eq!(
            command(&Key::Character("j".into()), ModifiersState::empty(), held),
            Some(Command::Step { frames: -1 })
        );
    }

    #[test]
    fn l_plays_forward_and_doubles_to_8x_and_k_pauses() {
        let at = |rate| Now { rate, ..NOW };
        let rate = |value| Some(Command::Rate { value });
        let l = Key::Character("l".into());
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Pause)), rate(Rate::Forward1));
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Forward1)), rate(Rate::Forward2));
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Forward2)), rate(Rate::Forward4));
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Forward4)), rate(Rate::Forward8));
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Forward8)), rate(Rate::Forward8), "stays at 8");
        assert_eq!(command(&l, ModifiersState::empty(), at(Rate::Back2)), rate(Rate::Forward1), "from reverse: 1");
        assert_eq!(press(Key::Character("k".into()), FullScreen::Off), rate(Rate::Pause));
    }

    #[test]
    fn j_plays_backwards_then_at_2x_and_stays_there() {
        let at = |rate| Now { rate, ..NOW };
        let rate = |value| Some(Command::Rate { value });
        let j = Key::Character("j".into());
        assert_eq!(command(&j, ModifiersState::empty(), at(Rate::Pause)), rate(Rate::Back1));
        assert_eq!(command(&j, ModifiersState::empty(), at(Rate::Forward4)), rate(Rate::Back1), "from forward: -1");
        assert_eq!(command(&j, ModifiersState::empty(), at(Rate::Back1)), rate(Rate::Back2));
        assert_eq!(command(&j, ModifiersState::empty(), at(Rate::Back2)), rate(Rate::Back2), "stays at -2");
        // With k held, j steps instead.
        let held = Now { k_held: Held::Yes, ..NOW };
        assert_eq!(command(&j, ModifiersState::empty(), held), Some(Command::Step { frames: -1 }));
    }

    #[test]
    fn keys_the_host_uses_are_left_to_it() {
        // Magvault's Logging keys (docs/key-command-parity.md) go to the host.
        for key in ["m", "o", "i", "1", "n", "["] {
            assert_eq!(press(Key::Character(key.into()), FullScreen::Off), None, "{key}");
        }
    }
}
