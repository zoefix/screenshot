//! Turns the texts in `spec/strings` that this program needs into Rust.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

/// The names in the program, and the keys that all platforms use. A text in the folder `windows` takes the place of one with
/// the same key.
const TEXTS: &[(&str, &str)] = &[
    ("BACKDROP", "style.backdrop"),
    ("CANCEL", "action.cancel"),
    ("CAPTURE", "menu.capture"),
    ("CAPTURE_FAILED", "error.capture"),
    ("CLOSE", "action.close"),
    ("COLOR_COPIED", "color.copied"),
    ("COPIED", "thumbnail.copied"),
    ("COPY", "action.copy"),
    ("COUNTDOWN", "capture.countdown"),
    ("DELAYED", "menu.delayed"),
    ("DELAYED_SECONDS", "menu.delayed.seconds"),
    ("FILE_NAME", "file.defaultTemplate"),
    ("FOLDER", "menu.folder"),
    ("HINT_ACCEPT", "hint.accept"),
    ("HINT_ALL_KEYS", "hint.allKeys"),
    ("HINT_CENTER", "hint.center"),
    ("HINT_COLOR", "hint.color"),
    ("HINT_DRAG", "hint.drag"),
    ("HINT_LEVEL", "hint.level"),
    ("HINT_MOVE", "hint.move"),
    ("HINT_MOVE_ALL", "hint.moveAll"),
    ("HINT_RESIZE", "hint.resize"),
    ("HINT_SCREEN", "hint.screen"),
    ("HINT_SPACE", "hint.space"),
    ("HINT_SQUARE", "hint.square"),
    ("HINT_WINDOW", "hint.window"),
    ("KEY_ARROWS", "key.arrows"),
    ("KEY_CLICK", "key.click"),
    ("KEY_DRAG", "key.drag"),
    ("KEY_SPACE", "key.space"),
    ("OPEN", "thumbnail.open"),
    ("PLAIN", "style.plain"),
    ("PRINT_SCREEN_TAKEN", "shortcut.taken"),
    ("QUIT", "menu.quit"),
    ("REPEAT", "menu.repeat"),
    ("REVEAL", "thumbnail.reveal"),
    ("SAVE", "action.save"),
    ("SAVED", "thumbnail.saved"),
    ("SAVE_FAILED", "error.save.other"),
    ("SAVE_FORMAT", "error.save.format"),
    ("SAVE_FORBIDDEN", "error.save.permission"),
    ("SAVE_NO_SPACE", "error.save.space"),
    ("SCREEN", "menu.screen"),
    ("SELECT", "selection.window"),
    ("SETTINGS", "menu.settings"),
    ("SHARE", "thumbnail.share"),
    ("SIZE", "hint.size"),
    ("STYLE", "action.style"),
    ("THUMBNAIL", "thumbnail.name"),
    ("TRANSPARENT", "style.transparent"),
    ("UPDATE", "menu.update"),
    ("UPDATED", "update.done"),
    ("UPDATE_FAILED", "studio.updates.installFailed"),
    ("UPDATE_FAILED_BODY", "update.failed.unknown"),
    ("UPDATE_BODY", "update.available.body"),
    ("UPDATE_TITLE", "update.available.title"),
    ("WINDOW", "menu.window"),
];

const LANGUAGES: [&str; 4] = ["zh-Hant", "zh-Hans", "en", "ja"];

pub fn generate() -> String {
    // Cargo runs this in the folder of the package.
    let folder = Path::new("../../spec/strings").to_owned();
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut known: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for folder in [folder.clone(), folder.join("windows")] {
        for entry in fs::read_dir(&folder).expect("spec/strings is there") {
            let path = entry.expect("a readable folder").path();
            if path.extension().is_some_and(|extension| extension == "json") {
                let text = fs::read_to_string(&path).expect("a readable file");
                let file: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text).expect("a file of texts");
                known.extend(file);
            }
        }
    }
    let mut code = String::new();
    for (name, key) in TEXTS {
        let all = known.get(*key).unwrap_or_else(|| panic!("there is no text {key}"));
        let texts = LANGUAGES.map(|language| {
            all[language].as_str().unwrap_or_else(|| panic!("{key} has no text for {language}")).to_owned()
        });
        writeln!(code, "pub const {name}: Text = Text({texts:?});").expect("a string takes everything");
    }
    let all: Vec<String> = TEXTS.iter().map(|(name, key)| format!("({key:?}, {name})")).collect();
    writeln!(code, "const BY_KEY: &[(&str, Text)] = &[{}];", all.join(", ")).expect("a string takes everything");
    code
}
