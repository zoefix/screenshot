//! File names from a template such as `{app} {date} {time}`.

/// Leaves room for an extension and a counter in the 255 bytes most file systems allow.
const MAX_BYTES: usize = 200;

/// The name when nothing is left of the template.
const FALLBACK: &str = "Screenshot";

/// What a file name can tell about an image.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileNameContext {
    /// `2026-12-29`
    pub date: String,
    /// `14.20.36`
    pub time: String,
    pub app: Option<String>,
    pub window: Option<String>,
    pub width: u32,
    pub height: u32,
    pub number: u32,
}

impl FileNameContext {
    /// The value of a token, which may be empty, or `None` for a token that does not exist.
    fn value(&self, token: &str) -> Option<String> {
        Some(match token {
            "date" => self.date.clone(),
            "time" => self.time.clone(),
            "app" => self.app.clone().unwrap_or_default(),
            "window" => self.window.clone().unwrap_or_default(),
            "width" => self.width.to_string(),
            "height" => self.height.to_string(),
            "number" => self.number.to_string(),
            _ => return None,
        })
    }
}

/// Fills in the template. The result is a safe file name on macOS, Windows and Linux, without an extension.
pub fn render_file_name(template: &str, context: &FileNameContext) -> String {
    let name: String = fill_in(template, context).chars().filter_map(allowed).collect();
    let mut name = avoid_device_name(name.trim_matches(is_edge));
    name.truncate(name.floor_char_boundary(MAX_BYTES));
    name.truncate(name.trim_end_matches(is_edge).len());
    if name.is_empty() { FALLBACK.to_owned() } else { name }
}

/// Unknown tokens stay as they are. A token without a value takes the separator before it along, or the one after it
/// if there is none before.
fn fill_in(template: &str, context: &FileNameContext) -> String {
    let mut name = String::new();
    // Everything from here on was typed into the template and is no part of a value.
    let mut typed = 0;
    let mut skips_separator = false;
    let mut rest = template;
    while let Some(next) = rest.chars().next() {
        let token = rest.strip_prefix('{').and_then(|rest| rest.split_once('}'));
        if let Some((value, after)) = token.and_then(|(token, after)| Some((context.value(token)?, after))) {
            rest = after;
            if value.trim().is_empty() {
                let kept = typed + name[typed..].trim_end_matches(is_separator).len();
                skips_separator = kept == name.len();
                name.truncate(kept);
            } else {
                name.push_str(&value);
                typed = name.len();
                skips_separator = false;
            }
            continue;
        }
        rest = &rest[next.len_utf8()..];
        if !(skips_separator && is_separator(next)) {
            skips_separator = false;
            name.push(next);
        }
    }
    name
}

fn is_separator(character: char) -> bool {
    character.is_whitespace() || "-_.,:;|/\\·–—、，".contains(character)
}

/// What may be neither at the start nor at the end of a name.
fn is_edge(character: char) -> bool {
    character == '.' || character.is_whitespace()
}

/// Replaces what a file system refuses, and drops marks that could make a name read differently from what it is.
fn allowed(character: char) -> Option<char> {
    match character {
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' => None,
        '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => Some('-'),
        '\u{2028}' | '\u{2029}' => Some(' '),
        _ if character.is_control() => Some(' '),
        _ => Some(character),
    }
}

/// Windows reserves some names for devices, whatever extension follows.
fn avoid_device_name(name: &str) -> String {
    let stem = name.split('.').next().unwrap_or_default().trim_end();
    let device = stem.to_ascii_uppercase();
    let port = device.strip_prefix("COM").or_else(|| device.strip_prefix("LPT"));
    let is_reserved = matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || port.is_some_and(|number| number.chars().count() == 1 && "0123456789¹²³".contains(number));
    if is_reserved { format!("{stem}_{}", &name[stem.len()..]) } else { name.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn context() -> FileNameContext {
        FileNameContext {
            date: "2026-12-29".into(),
            time: "14.20.36".into(),
            app: Some("Safari".into()),
            window: Some("Apple".into()),
            width: 2560,
            height: 1440,
            number: 7,
        }
    }

    fn anonymous() -> FileNameContext {
        FileNameContext { app: None, window: Some("  ".into()), ..context() }
    }

    fn plain(name: &str) -> String {
        render_file_name(name, &context())
    }

    #[test]
    fn fills_in_every_token() {
        assert_eq!(plain("Screenshot {date} at {time}"), "Screenshot 2026-12-29 at 14.20.36");
        assert_eq!(plain("{app} - {window} {width}x{height} #{number}"), "Safari - Apple 2560x1440 #7");
        assert_eq!(plain("{app}{app}"), "SafariSafari");
    }

    #[test]
    fn leaves_unknown_tokens_alone() {
        assert_eq!(plain("{user} {Date} {date"), "{user} {Date} {date");
        assert_eq!(plain("{{app}} {} }{"), "{Safari} {} }{");
    }

    #[test]
    fn a_missing_value_takes_one_separator_along() {
        let render = |template: &str| render_file_name(template, &anonymous());
        assert_eq!(render("{app} {date}"), "2026-12-29");
        assert_eq!(render("{date} {app}"), "2026-12-29");
        assert_eq!(render("Screenshot {window} {date}"), "Screenshot 2026-12-29");
        assert_eq!(render("{app} - {date}"), "2026-12-29");
        assert_eq!(render("A - {app} - B"), "A - B");
        assert_eq!(render("{date}_{app}_{time}"), "2026-12-29_14.20.36");
        assert_eq!(render("{app} {window} {date}"), "2026-12-29");
        assert_eq!(render("{date} {app} {window}"), "2026-12-29");
        assert_eq!(render("{app}"), "Screenshot");
    }

    #[test]
    fn values_keep_their_own_separators() {
        let context = FileNameContext { app: Some("Foo Inc_".into()), window: None, ..context() };
        assert_eq!(render_file_name("{app}{window}", &context), "Foo Inc_");
        assert_eq!(render_file_name("{app}{window} {number}", &context), "Foo Inc_7");
    }

    #[test]
    fn replaces_what_file_systems_refuse() {
        assert_eq!(plain("a/b\\c:d*e?f\"g<h>i|j"), "a-b-c-d-e-f-g-h-i-j");
        assert_eq!(plain("a\tb\nc\u{7f}d\0e"), "a b c d e");
        let window = Some("../../etc/passwd".into());
        assert_eq!(render_file_name("{window}", &FileNameContext { window, ..context() }), "-..-etc-passwd");
        assert_eq!(plain("photo\u{202E}gnp.exe"), "photognp.exe");
    }

    #[test]
    fn has_no_dots_or_spaces_at_the_ends() {
        assert_eq!(plain(" ..hidden. . "), "hidden");
        assert_eq!(plain("...."), "Screenshot");
        assert_eq!(plain(""), "Screenshot");
        assert_eq!(plain(" \u{3000}\t"), "Screenshot");
    }

    #[test]
    fn avoids_the_names_of_devices() {
        assert_eq!(plain("con"), "con_");
        assert_eq!(plain("NUL.txt"), "NUL_.txt");
        assert_eq!(plain("Com1 .backup"), "Com1_ .backup");
        assert_eq!(plain("LPT³"), "LPT³_");
        assert_eq!(plain("CON. ."), "CON_");
        for name in ["Console", "COM", "COM10", "LPTx", "my con"] {
            assert_eq!(plain(name), name);
        }
    }

    #[test]
    fn is_never_longer_than_file_systems_allow() {
        assert_eq!(plain(&"a".repeat(500)), "a".repeat(200));
        // Three bytes each: 66 of them fit, and two bytes stay unused.
        assert_eq!(plain(&"圖".repeat(100)), "圖".repeat(66));
        let ends_with_a_space = "a".repeat(199) + " b";
        assert_eq!(plain(&ends_with_a_space), "a".repeat(199));
    }
}
