//! Key names, as the protocol spells them (PLAN §4, agreed with Magvault).
//!
//! A printable key is the character it produces (`"m"`, `"M"`, `"2"`, `"["`); a named key is
//! one of [`NamedKey`]. These names map one-to-one onto crossterm's, which Magvault uses. The
//! window's own key names (`winit`'s) are mapped onto these in one place in `magplay-view`,
//! so a `winit` upgrade cannot change them.

use serde::de::{self, IntoDeserializer};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A key with a name of its own, rather than a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[expect(missing_docs, reason = "each variant is the key its name says; PLAN §4 lists them")]
pub enum NamedKey {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Esc,
    Tab,
    Backspace,
    Delete,
    Insert,
    Space,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
}

/// A key: a printable character, or a named key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A printable character, as typed: `m` and `M` are different keys.
    Char(char),
    /// A key with a name.
    Named(NamedKey),
}

impl Key {
    /// A key for a printable character; `None` for a space or a control character, which
    /// have names or are not keys.
    #[must_use]
    pub fn printable(c: char) -> Option<Self> {
        (!c.is_whitespace() && !c.is_control()).then_some(Self::Char(c))
    }
}

impl Serialize for Key {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Char(c) => serializer.collect_str(c),
            Self::Named(named) => named.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for Key {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        let mut chars = text.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            return Key::printable(c).ok_or_else(|| de::Error::custom(format!("not a key name: {text:?}")));
        }
        let named: Result<NamedKey, de::value::Error> = NamedKey::deserialize(text.as_str().into_deserializer());
        named.map(Key::Named).map_err(|_| de::Error::custom(format!("not a key name: {text:?}")))
    }
}

/// A modifier held with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    /// Shift, sent only when it changes nothing visible (`Shift+Space`, not `M`).
    Shift,
    /// Control.
    Ctrl,
    /// Alt.
    Alt,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(key: Key) -> String {
        serde_json::to_string(&key).expect("serialises")
    }

    fn parse(text: &str) -> Result<Key, serde_json::Error> {
        serde_json::from_str(text)
    }

    #[test]
    fn printable_keys_are_their_character() {
        for c in ['m', 'M', '2', '[', ']', '/', '?', 'é'] {
            let key = Key::printable(c).expect("printable");
            assert_eq!(json(key), format!("\"{c}\""));
            assert_eq!(parse(&json(key)).expect("parses"), key);
        }
        assert_eq!(Key::printable(' '), None, "a space is the named key Space");
        assert_eq!(Key::printable('\n'), None);
    }

    #[test]
    fn named_keys_are_spelled_as_plan_4_lists_them() {
        let all = "Up Down Left Right PageUp PageDown Home End Enter Esc Tab Backspace Delete Insert Space \
                   F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12";
        for name in all.split_whitespace() {
            let key = parse(&format!("\"{name}\"")).expect(name);
            assert!(matches!(key, Key::Named(_)), "{name}");
            assert_eq!(json(key), format!("\"{name}\""));
        }
    }

    #[test]
    fn other_names_are_refused() {
        for bad in ["\"\"", "\" \"", "\"up\"", "\"F13\"", "\"Shift\"", "\"mm\"", "3"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn modifiers_are_lower_case_words() {
        let mods = [Modifier::Shift, Modifier::Ctrl, Modifier::Alt];
        assert_eq!(serde_json::to_string(&mods).expect("serialises"), r#"["shift","ctrl","alt"]"#);
    }
}
