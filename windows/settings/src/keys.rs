//! Every setting: its name in the file, what it is as long as nobody has changed it, and what it may be.

use std::sync::LazyLock;

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// A setting whose value has this type.
#[derive(Debug)]
pub struct Key<T: 'static> {
    pub name: &'static str,
    pub(crate) standard: fn() -> T,
    /// Turns what is out of range into the nearest value that is not.
    pub(crate) tidy: fn(T) -> T,
}

/// A setting without its type, for whoever deals with all of them.
#[derive(Debug, Clone, Copy)]
pub struct AnyKey {
    pub name: &'static str,
    /// Whether the user changes it in the settings. All others belong to the program that stays open.
    pub is_public: bool,
    pub(crate) standard: fn() -> Value,
    /// The value as it is kept, or None for one that this setting cannot have.
    pub(crate) read: fn(&Value) -> Option<Value>,
}

impl<T: Serialize + DeserializeOwned> Key<T> {
    pub(crate) fn read(&self, value: &Value) -> Option<T> {
        T::deserialize(value).ok().map(self.tidy)
    }
}

macro_rules! keys {
    ($($visibility:ident $constant:ident: $type:ty = $name:literal, $standard:expr $(, $tidy:expr)?;)*) => {
        /// All settings by name.
        pub mod key {
            #![allow(clippy::redundant_closure)]
            use super::*;
            pub use super::families::*;
            use crate::*;

            $(pub const $constant: Key<$type> =
                Key { name: $name, standard: || $standard, tidy: keys!(@tidy $($tidy)?) };)*
        }

        const SINGLE: &[AnyKey] = &[$(AnyKey {
            name: $name,
            is_public: keys!(@public $visibility),
            standard: || serde_json::to_value((key::$constant.standard)()).expect("a simple value"),
            read: |value| serde_json::to_value(key::$constant.read(value)?).ok(),
        },)*];
    };
    (@tidy) => { |value| value };
    (@tidy $tidy:expr) => { $tidy };
    (@public user) => { true };
    (@public own) => { false };
}

const CONTROL_SHIFT: crate::Modifiers = crate::Modifiers::CONTROL.with(crate::Modifiers::SHIFT);

/// Only the hot keys that work. One that would swallow normal typing counts as none.
fn usable(key: Option<crate::HotKey>) -> Option<crate::HotKey> {
    key.filter(|key| key.is_usable())
}

fn short(mut text: String) -> String {
    text.truncate(text.floor_char_boundary(4096));
    text
}

keys! {
    // General
    user LANGUAGE: Language = "language", Language::System;
    user LAUNCH_AT_LOGIN: bool = "launchAtLogin", false;
    user SHOW_THUMBNAIL: bool = "showThumbnail", true;
    user THUMBNAIL_SIDE: ThumbnailSide = "thumbnailSide", ThumbnailSide::Right;
    user THUMBNAIL_SECONDS: u32 = "thumbnailSeconds", 6, |seconds| seconds.clamp(3, 60);

    // Hot keys. The first one is Ctrl+Shift+1.
    user CAPTURE_KEY: Option<HotKey> = "shortcut.capture", Some(HotKey::new(CONTROL_SHIFT, 0x31)), usable;
    user SCREEN_KEY: Option<HotKey> = "shortcut.screen", None, usable;
    user WINDOW_KEY: Option<HotKey> = "shortcut.window", None, usable;
    user REPEAT_KEY: Option<HotKey> = "shortcut.repeat", None, usable;
    user DELAYED_KEY: Option<HotKey> = "shortcut.delayed", None, usable;
    user TEXT_KEY: Option<HotKey> = "shortcut.text", None, usable;
    user TRANSLATE_KEY: Option<HotKey> = "shortcut.translate", None, usable;
    user RECORD_KEY: Option<HotKey> = "shortcut.record", Some(HotKey::new(CONTROL_SHIFT, 0x32)), usable;
    user REPLAY_KEY: Option<HotKey> = "shortcut.replay", None, usable;
    // Print Screen opens this app instead of the Snipping Tool.
    user REPLACE_SYSTEM_KEYS: bool = "shortcut.replaceSystem", false;

    // Capture
    user DETECT_ELEMENTS: bool = "capture.detectElements", true;
    // The system can only hide windows from everybody, so remote connections and shared screens do not show them either.
    user EXCLUDE_OWN_WINDOWS: bool = "capture.excludeOwnWindows", false;
    user HIDE_DESKTOP_ICONS: bool = "capture.hideDesktopIcons", false;
    user SHOW_CURSOR: bool = "capture.showCursor", false;
    user DELAY: u32 = "capture.delay", 3, |seconds| seconds.clamp(1, 60);
    user COLOR_FORMAT: ColorFormat = "capture.colorFormat", ColorFormat::Hex;
    // Empty for `Screenshots` in the pictures of the user.
    user SAVE_FOLDER: String = "capture.saveFolder", String::new(), short;
    // Empty for the text `file.defaultTemplate` in the language of the user.
    user FILE_NAME: String = "capture.fileName", String::new(), short;
    user FOLDER_PER_APP: bool = "capture.folderPerApp", false;

    // Style. Lengths are points, 96 of which make an inch.
    user STYLE: OutputStyle = "style", OutputStyle::Transparent;
    user FOLLOW_SYSTEM_CORNERS: bool = "style.followSystemCorners", true;
    user CORNER_RADIUS: f64 = "style.cornerRadius", 16.0, |radius| radius.clamp(0.0, 64.0);
    user SHADOW: ShadowChoice = "style.shadow", ShadowChoice::System;
    user SHADOW_ROOM: f64 = "style.shadowRoom", 28.0, |room| room.clamp(0.0, 56.0);
    user BACKDROP: BackdropChoice = "style.backdrop", BackdropChoice::Dawn;
    user BACKDROP_COLOR: String = "style.backdropColor", "#E8ECF4".to_owned(), short;
    // The name of a file in the folder of the backdrops, without its extension.
    user BACKDROP_PICTURE: String = "style.backdropPicture", String::new(), short;
    user BACKDROP_PADDING: f64 = "style.backdropPadding", 56.0, |padding| padding.clamp(0.0, 240.0);
    user RATIO: OutputRatio = "style.ratio", OutputRatio::Free;
    user WATERMARK: String = "style.watermark", String::new(), short;
    // The looks that the user has kept, as JSON in a text, like on macOS.
    user PRESETS: String = "style.presets", "[]".to_owned();
    user FORMAT: ImageFormat = "output.format", ImageFormat::Png;
    user QUALITY: f64 = "output.quality", 0.9, |quality| quality.clamp(0.1, 1.0);
    user SCALE: ImageScale = "output.scale", ImageScale::Native;
    user COPY_WHEN_SAVING: bool = "output.copyWhenSaving", true;

    // Recording
    user RECORD_FORMAT: RecordFormat = "record.format", RecordFormat::Mp4;
    user RECORD_RATE: u32 = "record.framesPerSecond", 60, |rate| rate.clamp(5, 120);
    user RECORD_SCALE: ImageScale = "record.scale", ImageScale::Native;
    // Seconds before a recording begins, 0 for none.
    user COUNTDOWN: u32 = "record.countdown", 3, |seconds| seconds.min(10);
    user RECORDS_SYSTEM_SOUND: bool = "record.systemSound", true;
    user RECORDS_MICROPHONE: bool = "record.microphone", false;
    // The identifiers are empty for the devices that the system prefers.
    user MICROPHONE: String = "record.microphoneID", String::new(), short;
    user RECORDS_POINTER: bool = "record.pointer", true;
    user SHOWS_CLICKS: bool = "record.clicks", false;
    user SHOWS_CAMERA: bool = "record.camera", false;
    user CAMERA: String = "record.cameraID", String::new(), short;
    user CAMERA_SHAPE: CameraShape = "record.cameraShape", CameraShape::Circle;
    user CAMERA_IS_MIRRORED: bool = "record.cameraMirrored", true;
    // The diameter in points.
    user CAMERA_SIZE: f64 = "record.cameraSize", 144.0, |size| size.clamp(72.0, 480.0);
    user CAMERA_CORNER: CameraCorner = "record.cameraCorner", CameraCorner::BottomRight;
    user SHOWN_KEYS: ShownKeys = "record.keys", ShownKeys::Off;
    // What is drawn during a recording goes away by itself after a few seconds.
    user DRAWING_FADES: bool = "record.drawingFades", false;
    user COPY_RECORDING: bool = "record.copy", true;

    // The last seconds of a display are kept all the time, to save something that has just happened.
    user REPLAY: bool = "replay", false;
    user REPLAY_SECONDS: u32 = "replay.seconds", 30, |seconds| match seconds {
        0..=22 => 15,
        23..=45 => 30,
        _ => 60,
    };

    // Translation. Languages are BCP 47: empty for the one of the app, and for one that suits the first.
    user TRANSLATE_TARGET: String = "translate.target", String::new(), short;
    user TRANSLATE_SECOND: String = "translate.second", String::new(), short;
    user TRANSLATE_ENGINE: TranslationEngine = "translate.engine", TranslationEngine::System;
    user TRANSLATE_VIEW: TranslationView = "translate.view", TranslationView::Translation;
    // What the core calls the service, and the one that runs on this computer.
    user CLOUD_SERVICE: String = "translate.cloud", "openai".to_owned(), service;
    user LOCAL_SERVICE: String = "translate.local", "ollama".to_owned(), service;
    user ASSISTANT: String = "translate.assistant", "codex".to_owned(), assistant;
    // The computers and the assistants that may get pictures and texts, one on each line.
    user MODEL_CONSENT: String = "translate.consent", String::new();
    // JSON in a text.
    user GLOSSARY: String = "translate.glossary", "[]".to_owned();
    // The languages that were chosen last for a single translation, one on each line.
    own TRANSLATE_RECENT: String = "translate.recent", String::new(), short;
    // Programs whose pictures never leave this computer, one on each line.
    user MODEL_EXCLUDED_APPS: String = "translate.excludedApps", String::new();
    // Annotations: how each tool was used last, as JSON in a text.
    own MARK_STYLES: String = "marks.styles", String::new();
    // The same for the editor, which has a memory of its own.
    user EDITOR_MARK_STYLES: String = "editor.marks.styles", String::new();

    // History
    user KEEPS_HISTORY: bool = "history.enabled", true;
    // 0 for no limit.
    user HISTORY_DAYS: u32 = "history.days", 30;
    user HISTORY_GIGABYTES: u32 = "history.gigabytes", 2;
    user HISTORY_READS_TEXT: bool = "history.readsText", false;
    // Programs whose captures are not kept, one on each line.
    user HISTORY_EXCLUDED_APPS: String = "history.excludedApps", String::new();
    user HISTORY_ASKS: bool = "history.asksBeforeDeleting", true;

    // Updates
    user CHECK_FOR_UPDATES: bool = "updates.automatic", true;
    // Seconds since 1970.
    own LAST_UPDATE_CHECK: f64 = "updates.lastCheck", 0.0;
    own SKIPPED_VERSION: String = "updates.skipped", String::new(), short;
    // The last new version that Windows has announced. Nobody hears twice about the same one.
    own ANNOUNCED_VERSION: String = "updates.announced", String::new(), short;

    // What has happened so far
    own GUIDE_DONE: bool = "state.onboardingDone", false;
    // What Windows did with Print Screen before this app took it, -1 for nothing. None as long as it has not.
    own PRINT_SCREEN_BEFORE: Option<i64> = "state.printScreenBefore", None;
    // How often there was a hint about the keys.
    own HINTS_SHOWN: u32 = "state.hintsShown", 0;
    // The folder of a movie that is being made, to rescue it after a sudden end.
    own UNFINISHED_RECORDING: String = "state.unfinishedRecording", String::new(), short;
    // The last area, to capture it again: left, top, width and height on the desktop in pixels.
    own LAST_AREA: Option<[i32; 4]> = "state.lastArea", None;
}

/// The services that translate, as the core calls them.
pub const SERVICES: &[&str] = &[
    "openai",
    "anthropic",
    "gemini",
    "deepseek",
    "kimi",
    "qwen",
    "glm",
    "minimax",
    "grok",
    "mistral",
    "openrouter",
    "custom",
    "ollama",
    "lmstudio",
];
const ASSISTANTS: &[&str] = &["codex", "agy", "dsh", "qwen"];

fn service(name: String) -> String {
    if SERVICES.contains(&name.as_str()) { name } else { "openai".to_owned() }
}

fn assistant(name: String) -> String {
    if ASSISTANTS.contains(&name.as_str()) { name } else { "codex".to_owned() }
}

/// Settings that there are once for each service or assistant, such as `translate.openai.model`.
mod families {
    use std::sync::LazyLock;

    use super::{ASSISTANTS, AnyKey, Key, SERVICES, short};

    macro_rules! families {
        ($($(#[$note:meta])* $function:ident($of:ident, $prefix:literal): $type:ty = $field:literal, $standard:expr
            $(, $tidy:expr)?;)*) => {
            $($(#[$note])*
            pub fn $function(one: &str) -> Key<$type> {
                Key { name: name($prefix, one, $field), standard: || $standard, tidy: families!(@tidy $($tidy)?) }
            })*

            pub(super) static ALL: LazyLock<Vec<AnyKey>> = LazyLock::new(|| {
                let mut all = Vec::new();
                $(for one in $of {
                    all.push(AnyKey {
                        // Once for as long as the program lives.
                        name: Box::leak(format!("{}.{one}.{}", $prefix, $field).into_boxed_str()),
                        is_public: true,
                        standard: || serde_json::to_value(($function("").standard)()).expect("a simple value"),
                        read: |value| serde_json::to_value($function("").read(value)?).ok(),
                    });
                })*
                all
            });
        };
        (@tidy) => { |value| value };
        (@tidy $tidy:expr) => { $tidy };
    }

    /// Nothing for what nobody knows, and there is no setting with that name.
    fn name(prefix: &str, one: &str, field: &str) -> &'static str {
        let is_wanted = |name: &str| {
            let rest = name.strip_prefix(prefix).and_then(|rest| rest.strip_prefix('.'));
            rest.and_then(|rest| rest.strip_suffix(field)).and_then(|rest| rest.strip_suffix('.')) == Some(one)
        };
        if one.is_empty() { "" } else { ALL.iter().map(|key| key.name).find(|name| is_wanted(name)).unwrap_or("") }
    }

    families! {
        /// Where the user has an account. None for what fits their country.
        model_region(SERVICES, "translate"): Option<String> = "region", None;
        /// None for the one that suits the service best.
        model_protocol(SERVICES, "translate"): Option<String> = "protocol", None;
        /// Another address than the usual one, such as that of a proxy. Empty if there is none.
        model_endpoint(SERVICES, "translate"): String = "endpoint", String::new(), short;
        /// With what is known about it, as JSON in a text. Empty as long as none was chosen.
        model(SERVICES, "translate"): String = "model", String::new(), short;
        /// How long it thinks. None leaves that to the app.
        model_effort(SERVICES, "translate"): Option<String> = "effort", None;
        model_temperature(SERVICES, "translate"): Option<f64> = "temperature", None,
            |degree| degree.map(|degree| degree.clamp(0.0, 2.0));
        /// The longest answer in tokens. Less is not enough for a full screen, and more does nobody offer.
        model_limit(SERVICES, "translate"): Option<u32> = "limit", None,
            |limit| limit.map(|limit| limit.clamp(1_000, 1_000_000));
        model_sees_picture(SERVICES, "translate"): bool = "picture", true;
        /// More fields for every request, as a JSON object.
        model_extras(SERVICES, "translate"): String = "extras", String::new(), short;
        /// What an assistant thinks with, and how hard. Empty for what is usual.
        assistant_model(ASSISTANTS, "translate.assistant"): String = "model", String::new(), short;
        assistant_effort(ASSISTANTS, "translate.assistant"): String = "effort", String::new(), short;
    }
}

static ALL: LazyLock<Vec<AnyKey>> = LazyLock::new(|| SINGLE.iter().chain(families::ALL.iter()).copied().collect());

pub fn all_keys() -> &'static [AnyKey] {
    &ALL
}
