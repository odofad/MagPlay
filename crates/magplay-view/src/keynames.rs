//! `winit`'s keys as the protocol names them (PLAN §4; build plan M4.2). The one place the
//! two meet, so a `winit` upgrade cannot change what a host sees.

use magplay_core::command::key::{Key, Modifier, NamedKey};
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey as WinitNamed};

/// The protocol's name for a key, or `None` for a key the protocol has no name for (a
/// modifier on its own, a media key, dead keys), which is not sent.
#[must_use]
pub fn key_of(key: &WinitKey) -> Option<Key> {
    match key {
        WinitKey::Character(text) => {
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Key::printable(c),
                _ => None,
            }
        }
        WinitKey::Named(named) => named_of(*named).map(Key::Named),
        WinitKey::Unidentified(_) | WinitKey::Dead(_) => None,
    }
}

fn named_of(named: WinitNamed) -> Option<NamedKey> {
    Some(match named {
        WinitNamed::ArrowUp => NamedKey::Up,
        WinitNamed::ArrowDown => NamedKey::Down,
        WinitNamed::ArrowLeft => NamedKey::Left,
        WinitNamed::ArrowRight => NamedKey::Right,
        WinitNamed::PageUp => NamedKey::PageUp,
        WinitNamed::PageDown => NamedKey::PageDown,
        WinitNamed::Home => NamedKey::Home,
        WinitNamed::End => NamedKey::End,
        WinitNamed::Enter => NamedKey::Enter,
        WinitNamed::Escape => NamedKey::Esc,
        WinitNamed::Tab => NamedKey::Tab,
        WinitNamed::Backspace => NamedKey::Backspace,
        WinitNamed::Delete => NamedKey::Delete,
        WinitNamed::Insert => NamedKey::Insert,
        WinitNamed::Space => NamedKey::Space,
        WinitNamed::F1 => NamedKey::F1,
        WinitNamed::F2 => NamedKey::F2,
        WinitNamed::F3 => NamedKey::F3,
        WinitNamed::F4 => NamedKey::F4,
        WinitNamed::F5 => NamedKey::F5,
        WinitNamed::F6 => NamedKey::F6,
        WinitNamed::F7 => NamedKey::F7,
        WinitNamed::F8 => NamedKey::F8,
        WinitNamed::F9 => NamedKey::F9,
        WinitNamed::F10 => NamedKey::F10,
        WinitNamed::F11 => NamedKey::F11,
        WinitNamed::F12 => NamedKey::F12,
        _ => return None,
    })
}

/// The modifiers to send with `key`: Ctrl and Alt as held; Shift only with a named key,
/// since with a character Shift is already in the character (`M`, `@`), PLAN §4.
#[must_use]
pub fn mods_of(mods: ModifiersState, key: Key) -> Vec<Modifier> {
    let mut out = Vec::with_capacity(3);
    if mods.shift_key() && matches!(key, Key::Named(_)) {
        out.push(Modifier::Shift);
    }
    if mods.control_key() {
        out.push(Modifier::Ctrl);
    }
    if mods.alt_key() {
        out.push(Modifier::Alt);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn characters_are_themselves_and_named_keys_have_plan_4s_names() {
        assert_eq!(key_of(&WinitKey::Character("m".into())), Some(Key::Char('m')));
        assert_eq!(key_of(&WinitKey::Character("M".into())), Some(Key::Char('M')));
        assert_eq!(key_of(&WinitKey::Character("[".into())), Some(Key::Char('[')));
        assert_eq!(key_of(&WinitKey::Character("é".into())), Some(Key::Char('é')));
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::ArrowUp)), Some(Key::Named(NamedKey::Up)));
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::Escape)), Some(Key::Named(NamedKey::Esc)));
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::Space)), Some(Key::Named(NamedKey::Space)));
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::F12)), Some(Key::Named(NamedKey::F12)));
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::Shift)), None, "a modifier alone is not a key");
        assert_eq!(key_of(&WinitKey::Named(WinitNamed::MediaPlayPause)), None);
        assert_eq!(key_of(&WinitKey::Character("ab".into())), None, "not one character");
    }

    #[test]
    fn every_named_key_of_plan_4_comes_from_some_winit_key() {
        use magplay_core::command::key::NamedKey::*;
        let all = [
            Up, Down, Left, Right, PageUp, PageDown, Home, End, Enter, Esc, Tab, Backspace, Delete, Insert, Space, F1,
            F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
        ];
        let from_winit: Vec<NamedKey> = [
            WinitNamed::ArrowUp,
            WinitNamed::ArrowDown,
            WinitNamed::ArrowLeft,
            WinitNamed::ArrowRight,
            WinitNamed::PageUp,
            WinitNamed::PageDown,
            WinitNamed::Home,
            WinitNamed::End,
            WinitNamed::Enter,
            WinitNamed::Escape,
            WinitNamed::Tab,
            WinitNamed::Backspace,
            WinitNamed::Delete,
            WinitNamed::Insert,
            WinitNamed::Space,
            WinitNamed::F1,
            WinitNamed::F2,
            WinitNamed::F3,
            WinitNamed::F4,
            WinitNamed::F5,
            WinitNamed::F6,
            WinitNamed::F7,
            WinitNamed::F8,
            WinitNamed::F9,
            WinitNamed::F10,
            WinitNamed::F11,
            WinitNamed::F12,
        ]
        .into_iter()
        .filter_map(named_of)
        .collect();
        assert_eq!(from_winit, all);
    }

    #[test]
    fn shift_is_sent_with_named_keys_only_and_ctrl_and_alt_always() {
        let shift = ModifiersState::SHIFT;
        assert_eq!(mods_of(shift, Key::Char('M')), [], "Shift is in the M already");
        assert_eq!(mods_of(shift, Key::Named(NamedKey::Space)), [Modifier::Shift]);
        assert_eq!(
            mods_of(ModifiersState::CONTROL | ModifiersState::ALT, Key::Char('m')),
            [Modifier::Ctrl, Modifier::Alt]
        );
        assert_eq!(mods_of(ModifiersState::empty(), Key::Named(NamedKey::Up)), []);
    }
}
