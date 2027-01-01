//! The file with the settings.

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::{Key, all_keys};

/// More than anybody can set, but less than would do harm.
const LARGEST: u64 = 4 << 20;

/// All settings that are not as the app came. Names that this version does not know stay in the file for one that does.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settings {
    changed: BTreeMap<String, Value>,
}

/// Why a change was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Unknown,
    /// Only the program that stays open changes it.
    Private,
    WrongValue,
}

impl fmt::Display for Refused {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Unknown => "there is no such setting",
            Self::Private => "this setting is not for the user",
            Self::WrongValue => "the setting cannot have this value",
        })
    }
}

impl std::error::Error for Refused {}

impl Settings {
    /// A file that is missing or that nobody can read counts as empty. The second one is kept under another name.
    pub fn load(file: &Path) -> Self {
        let text = match fs::metadata(file) {
            Ok(about) if about.len() <= LARGEST => fs::read_to_string(file).unwrap_or_default(),
            Ok(_) => String::new(),
            Err(_) => return Self::default(),
        };
        match serde_json::from_str(&text) {
            Ok(changed) => Self { changed },
            Err(_) => {
                let _ = fs::rename(file, file.with_extension("broken.json"));
                Self::default()
            }
        }
    }

    /// Whatever happens meanwhile, the file is either the old or the new one.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = file.with_extension("new.json");
        fs::write(&new, serde_json::to_vec_pretty(&self.changed)?)?;
        fs::rename(&new, file)
    }

    pub fn get<T: Serialize + DeserializeOwned>(&self, key: &Key<T>) -> T {
        self.changed.get(key.name).and_then(|value| key.read(value)).unwrap_or_else(key.standard)
    }

    pub fn set<T: Serialize + DeserializeOwned>(&mut self, key: &Key<T>, value: T) {
        let value = serde_json::to_value((key.tidy)(value)).unwrap_or_default();
        self.keep(key.name, value);
    }

    /// A change that the user has made in the settings. None is for what the app came with.
    pub fn change(&mut self, name: &str, value: Option<&Value>) -> Result<(), Refused> {
        let key = all_keys().iter().find(|key| key.name == name).ok_or(Refused::Unknown)?;
        if !key.is_public {
            return Err(Refused::Private);
        }
        let value = value.map_or_else(|| Some((key.standard)()), key.read).ok_or(Refused::WrongValue)?;
        self.keep(key.name, value);
        Ok(())
    }

    /// Every setting that this version knows, with its value.
    pub fn values(&self) -> Map<String, Value> {
        let value = |name: &str| self.changed.get(name);
        all_keys()
            .iter()
            .map(|key| (key.name.to_owned(), value(key.name).and_then(key.read).unwrap_or_else(key.standard)))
            .collect()
    }

    /// What the app comes with is not written down, so that a later version can come with something else.
    fn keep(&mut self, name: &str, value: Value) {
        if all_keys().iter().any(|key| key.name == name && (key.standard)() == value) {
            self.changed.remove(name);
        } else {
            self.changed.insert(name.to_owned(), value);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{HotKey, OutputStyle, key};

    #[test]
    fn has_what_the_app_comes_with() {
        let settings = Settings::default();
        assert_eq!(settings.get(&key::STYLE), OutputStyle::Transparent);
        assert_eq!(settings.get(&key::CAPTURE_KEY), "ctrl+shift+49".parse().ok());
        let values = settings.values();
        assert_eq!(values.len(), all_keys().len());
        assert_eq!(values["style.shadowRoom"], json!(28.0));
        assert_eq!(values["shortcut.window"], Value::Null);
    }

    #[test]
    fn takes_only_what_a_setting_can_be() {
        let mut settings = Settings::default();
        assert_eq!(settings.change("style", Some(&json!("plain"))), Ok(()));
        assert_eq!(settings.get(&key::STYLE), OutputStyle::Plain);
        assert_eq!(settings.change("style", Some(&json!("shiny"))), Err(Refused::WrongValue));
        assert_eq!(settings.change("colour", Some(&json!(1))), Err(Refused::Unknown));
        assert_eq!(settings.change("state.onboardingDone", Some(&json!(true))), Err(Refused::Private));
        settings.change("style.cornerRadius", Some(&json!(900))).unwrap();
        assert_eq!(settings.get(&key::CORNER_RADIUS), 64.0);
        // Would swallow normal typing. The settings send the second one for a hot key that was cleared.
        settings.change("shortcut.capture", Some(&json!("shift+65"))).unwrap();
        assert_eq!(settings.get(&key::CAPTURE_KEY), None);
        settings.change("shortcut.capture", None).unwrap();
        assert!(settings.get(&key::CAPTURE_KEY).is_some());
        settings.change("shortcut.capture", Some(&json!("1"))).unwrap();
        assert_eq!(settings.get(&key::CAPTURE_KEY), None::<HotKey>);
        settings.change("style", None).unwrap();
        assert_eq!(settings.get(&key::STYLE), OutputStyle::Transparent);
    }

    #[test]
    fn writes_down_only_what_is_different() {
        let folder = std::env::temp_dir().join(format!("screenshot-settings-{}", std::process::id()));
        let file = folder.join("settings.json");
        let mut settings = Settings::default();
        settings.set(&key::THUMBNAIL_SECONDS, 10);
        settings.set(&key::SHOW_THUMBNAIL, true);
        settings.changed.insert("of.a.later.version".to_owned(), json!([1, 2]));
        settings.save(&file).unwrap();
        let text: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(text, json!({ "thumbnailSeconds": 10, "of.a.later.version": [1, 2] }));
        assert_eq!(Settings::load(&file), settings);

        fs::write(&file, "{ broken").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        assert!(folder.join("settings.broken.json").exists() && !file.exists());
        fs::remove_dir_all(folder).unwrap();
    }
}
