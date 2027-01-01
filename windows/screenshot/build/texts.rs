//! Turns the texts in `spec/strings` that this program needs into Rust.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;

/// The names in the program, and the keys that all platforms use. A text in the folder `windows` takes the place of one with
/// the same key.
const TEXTS: &[(&str, &str)] = &[
    ("ACTION_DONE", "action.done"),
    ("ACTION_RETRY", "action.retry"),
    ("ACTION_UNDO", "action.undo"),
    ("AMOUNT_DARKNESS", "amount.darkness"),
    ("AMOUNT_SIZE", "amount.size"),
    ("AMOUNT_STRENGTH", "amount.strength"),
    ("AMOUNT_WIDTH", "amount.width"),
    ("AMOUNT_ZOOM", "amount.zoom"),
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
    ("ERROR_SCROLL", "error.scroll"),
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
    ("HISTORY_KIND_DISPLAY", "history.kind.display"),
    ("HISTORY_KIND_IMPORTED", "history.kind.imported"),
    ("HISTORY_KIND_LONG", "history.kind.long"),
    ("HISTORY_KIND_SELECTION", "history.kind.selection"),
    ("HISTORY_KIND_WINDOW", "history.kind.window"),
    ("HISTORY_OPEN_FAILED", "history.open.failed"),
    ("HISTORY_READ", "history.read"),
    ("KEYS_ADD", "keys.add"),
    ("KEYS_RULER", "keys.ruler"),
    ("KEYS_TOOLS", "keys.tools"),
    ("KEY_ARROWS", "key.arrows"),
    ("KEY_CLICK", "key.click"),
    ("KEY_DRAG", "key.drag"),
    ("KEY_SPACE", "key.space"),
    ("MARKS_ALIGNMENT_CENTER", "marks.alignment.center"),
    ("MARKS_ALIGNMENT_LEADING", "marks.alignment.leading"),
    ("MARKS_ALIGNMENT_TRAILING", "marks.alignment.trailing"),
    ("MARKS_BACKGROUND_FILLED", "marks.background.filled"),
    ("MARKS_BACKGROUND_NONE", "marks.background.none"),
    ("MARKS_COLOR_BLACK", "marks.color.black"),
    ("MARKS_COLOR_BLUE", "marks.color.blue"),
    ("MARKS_COLOR_GREEN", "marks.color.green"),
    ("MARKS_COLOR_ORANGE", "marks.color.orange"),
    ("MARKS_COLOR_PINK", "marks.color.pink"),
    ("MARKS_COLOR_PURPLE", "marks.color.purple"),
    ("MARKS_COLOR_RED", "marks.color.red"),
    ("MARKS_COLOR_WHITE", "marks.color.white"),
    ("MARKS_COLOR_YELLOW", "marks.color.yellow"),
    ("MARKS_FILL_NONE", "marks.fill.none"),
    ("MARKS_FILL_SOLID", "marks.fill.solid"),
    ("MARKS_FILL_TINTED", "marks.fill.tinted"),
    ("MARKS_LINE_ARROW", "marks.line.arrow"),
    ("MARKS_LINE_BENT", "marks.line.bent"),
    ("MARKS_LINE_PLAIN", "marks.line.plain"),
    ("MARKS_OPTIONS", "marks.options"),
    ("MARKS_PICK_COLOR", "marks.pickColor"),
    ("MARKS_REDACTION_BLUR", "marks.redaction.blur"),
    ("MARKS_REDACTION_PIXELATE", "marks.redaction.pixelate"),
    ("MARKS_REDACTION_SOLID", "marks.redaction.solid"),
    ("MARKS_TOOL_ARROW", "marks.tool.arrow"),
    ("MARKS_TOOL_COUNTER", "marks.tool.counter"),
    ("MARKS_TOOL_ELLIPSE", "marks.tool.ellipse"),
    ("MARKS_TOOL_HIGHLIGHTER", "marks.tool.highlighter"),
    ("MARKS_TOOL_MAGNIFIER", "marks.tool.magnifier"),
    ("MARKS_TOOL_PEN", "marks.tool.pen"),
    ("MARKS_TOOL_RECTANGLE", "marks.tool.rectangle"),
    ("MARKS_TOOL_REDACTION", "marks.tool.redaction"),
    ("MARKS_TOOL_SPOTLIGHT", "marks.tool.spotlight"),
    ("MARKS_TOOL_STAMP", "marks.tool.stamp"),
    ("MARKS_TOOL_TEXT", "marks.tool.text"),
    ("MENU_CLIPBOARD", "menu.clipboard"),
    ("MENU_HISTORY", "menu.history"),
    ("MENU_PINS_HIDE", "menu.pins.hide"),
    ("MENU_PINS_SHOW", "menu.pins.show"),
    ("MENU_RECENT", "menu.recent"),
    ("MENU_TEXT", "menu.text"),
    ("OPEN", "thumbnail.open"),
    ("OPEN_FAILED", "open.failed"),
    ("OPEN_NOTHING", "open.nothing"),
    ("PIN_CLICK_THROUGH", "pin.clickThrough"),
    ("PIN_CLOSE", "pin.close"),
    ("PIN_CLOSE_ALL", "pin.closeAll"),
    ("PIN_HELP", "pin.help"),
    ("PIN_NAME", "pin.name"),
    ("PIN_RESET", "pin.reset"),
    ("PLAIN", "style.plain"),
    ("PRINT_SCREEN_TAKEN", "shortcut.taken"),
    ("QUIT", "menu.quit"),
    ("READ_COPIED", "read.copied"),
    ("READ_FAILED", "read.failed"),
    ("READ_FORM_HELP", "read.form.help"),
    ("READ_FORM_LAYOUT", "read.form.layout"),
    ("READ_FORM_TEXT", "read.form.text"),
    ("READ_HINT", "read.hint"),
    ("READ_LOOK_UP", "read.lookUp"),
    ("READ_NOTHING", "read.nothing"),
    ("READ_OPEN", "read.open"),
    ("READ_READING", "read.reading"),
    ("READ_SELECT_ALL", "read.selectAll"),
    ("READ_WAITING", "read.waiting"),
    ("REPEAT", "menu.repeat"),
    ("REVEAL", "thumbnail.reveal"),
    ("SAVE", "action.save"),
    ("SAVED", "thumbnail.saved"),
    ("SAVE_FAILED", "error.save.other"),
    ("SAVE_FORBIDDEN", "error.save.permission"),
    ("SAVE_FORMAT", "error.save.format"),
    ("SAVE_NO_SPACE", "error.save.space"),
    ("SCREEN", "menu.screen"),
    ("SCROLL_BEGIN", "scroll.begin"),
    ("SCROLL_DOWN", "scroll.down"),
    ("SCROLL_FINISHING", "scroll.finishing"),
    ("SCROLL_FULL", "scroll.full"),
    ("SCROLL_GOING", "scroll.going"),
    ("SCROLL_LENGTH", "scroll.length"),
    ("SCROLL_LOST", "scroll.lost"),
    ("SCROLL_SIDEWAYS", "scroll.sideways"),
    ("SCROLL_TURN", "scroll.turn"),
    ("SECRETS_BUSY", "secrets.busy"),
    ("SECRETS_DONE", "secrets.done"),
    ("SECRETS_FIND", "secrets.find"),
    ("SECRETS_NONE", "secrets.none"),
    ("SELECT", "selection.window"),
    ("SELECTION_ANNOUNCE", "selection.announce"),
    ("SELECTION_DISCARD", "selection.discard"),
    ("SELECTION_EDIT", "selection.edit"),
    ("SELECTION_PIN", "selection.pin"),
    ("SELECTION_READ", "selection.read"),
    ("SELECTION_SCROLL", "selection.scroll"),
    ("SELECTION_SIZE", "selection.size"),
    ("SELECTION_SIZE_HELP", "selection.size.help"),
    ("SELECTION_TOOLBAR", "selection.toolbar"),
    ("SETTINGS", "menu.settings"),
    ("SHARE", "thumbnail.share"),
    ("SIZE", "hint.size"),
    ("STYLE", "action.style"),
    ("THUMBNAIL", "thumbnail.name"),
    ("THUMBNAIL_EDIT", "thumbnail.edit"),
    ("TRANSPARENT", "style.transparent"),
    ("UPDATE", "menu.update"),
    ("UPDATED", "update.done"),
    ("UPDATE_BODY", "update.available.body"),
    ("UPDATE_FAILED", "studio.updates.installFailed"),
    ("UPDATE_FAILED_BODY", "update.failed.unknown"),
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
