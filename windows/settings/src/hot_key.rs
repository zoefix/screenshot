//! A key with modifiers.

use std::fmt;
use std::str::FromStr;

use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The values of `RegisterHotKey`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct Modifiers(pub u32);

impl Modifiers {
    pub const ALT: Self = Self(1);
    pub const CONTROL: Self = Self(2);
    pub const SHIFT: Self = Self(4);
    pub const WINDOWS: Self = Self(8);

    const NAMES: [(Self, &str); 4] =
        [(Self::CONTROL, "ctrl"), (Self::ALT, "alt"), (Self::SHIFT, "shift"), (Self::WINDOWS, "win")];

    pub const fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// Written as `ctrl+shift+49`, with the number that Windows has for the key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HotKey {
    pub modifiers: Modifiers,
    pub key: u16,
}

const PRINT_SCREEN: u16 = 0x2C;
const FUNCTION_KEYS: std::ops::RangeInclusive<u16> = 0x70..=0x87;

impl HotKey {
    pub const fn new(modifiers: Modifiers, key: u16) -> Self {
        Self { modifiers, key }
    }

    /// Function keys and Print Screen work alone. Everything else needs more than Shift, or it would swallow normal typing.
    pub fn is_usable(self) -> bool {
        let strong = Modifiers::CONTROL.with(Modifiers::ALT).with(Modifiers::WINDOWS);
        self.key == PRINT_SCREEN || FUNCTION_KEYS.contains(&self.key) || self.modifiers.has(strong)
    }
}

impl fmt::Display for HotKey {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (_, name) in Modifiers::NAMES.iter().filter(|(modifier, _)| self.modifiers.has(*modifier)) {
            write!(formatter, "{name}+")?;
        }
        write!(formatter, "{}", self.key)
    }
}

impl FromStr for HotKey {
    type Err = &'static str;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (modifiers, key) = text.rsplit_once('+').unwrap_or(("", text));
        let key = key.parse().ok().filter(|key| (1..255).contains(key)).ok_or("no key with this number")?;
        let modifiers =
            modifiers.split('+').filter(|name| !name.is_empty()).try_fold(Modifiers::default(), |all, name| {
                let known = Modifiers::NAMES.iter().find(|(_, known)| *known == name);
                known.map(|(modifier, _)| all.with(*modifier)).ok_or("an unknown modifier")
            })?;
        Ok(Self { modifiers, key })
    }
}

impl Serialize for HotKey {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for HotKey {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?.parse().map_err(D::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_written_the_way_it_is_read() {
        let key = HotKey::new(Modifiers::CONTROL.with(Modifiers::SHIFT), 49);
        assert_eq!(key.to_string(), "ctrl+shift+49");
        assert_eq!("ctrl+shift+49".parse(), Ok(key));
        assert_eq!("44".parse(), Ok(HotKey::new(Modifiers::default(), 44)));
        for wrong in ["", "ctrl+", "cmd+49", "ctrl+0", "ctrl+255", "ctrl+x"] {
            assert!(wrong.parse::<HotKey>().is_err(), "{wrong}");
        }
    }

    #[test]
    fn needs_more_than_shift() {
        let usable = |text: &str| text.parse::<HotKey>().unwrap().is_usable();
        assert!(usable("ctrl+49") && usable("win+shift+83") && usable("44") && usable("shift+112"));
        assert!(!usable("49") && !usable("shift+49"));
    }
}
