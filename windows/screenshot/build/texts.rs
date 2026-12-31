//! Turns the texts in `spec/strings` that this program needs into Rust.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

/// The names in the program, and the keys that all platforms use.
const TEXTS: [(&str, &str); 5] = [
    ("CAPTURE", "menu.capture"),
    ("COPY", "action.copy"),
    ("QUIT", "menu.quit"),
    ("SELECT", "selection.window"),
    ("TRANSPARENT", "style.transparent"),
];

const LANGUAGES: [&str; 4] = ["zh-Hant", "zh-Hans", "en", "ja"];

pub fn generate() -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/strings");
    println!("cargo::rerun-if-changed={}", folder.display());
    let mut known: BTreeMap<String, serde_json::Value> = BTreeMap::new();
    for entry in fs::read_dir(&folder).expect("spec/strings is there") {
        let path = entry.expect("a readable folder").path();
        if path.extension().is_some_and(|extension| extension == "json") {
            let text = fs::read_to_string(&path).expect("a readable file");
            let file: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text).expect("a file of texts");
            known.extend(file);
        }
    }
    let mut code = String::new();
    for (name, key) in TEXTS {
        let all = known.get(key).unwrap_or_else(|| panic!("there is no text {key}"));
        let texts = LANGUAGES.map(|language| {
            all[language].as_str().unwrap_or_else(|| panic!("{key} has no text for {language}")).to_owned()
        });
        writeln!(code, "pub const {name}: Text = Text({texts:?});").expect("a string takes everything");
    }
    code
}
