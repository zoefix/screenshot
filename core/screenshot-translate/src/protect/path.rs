//! Paths and the names of files.

use super::address::reach;
use super::is_open;
use crate::letters::{is_unspaced, is_word};

/// What the names of files end with.
const ENDINGS: &str = "txt md rtf pdf doc docx xls xlsx ppt pptx key pages numbers csv tsv json jsonl xml yml yaml \
    toml ini conf cfg log lock env html htm css scss less js mjs cjs ts tsx jsx vue svelte py ipynb rb rs go swift \
    java kt kts gradle c h cc cpp cxx hpp m mm cs php pl lua sh bash zsh fish bat cmd ps1 sql db sqlite plist strings \
    xcstrings entitlements storyboard xib wasm png jpg jpeg gif webp avif svg heic tif tiff bmp ico icns psd ai \
    sketch fig mp3 m4a wav flac aac ogg mp4 m4v mov avi mkv webm zip tar gz tgz bz2 xz zst 7z rar jar dmg pkg app exe \
    msi deb rpm apk ipa iso img dll dylib bin dat bak tmp pem crt epub ttf otf woff woff2 srt vtt patch diff";

/// The path from a root at the beginning of a text, such as `/usr/bin`, `~/Library` or `C:\Users`; its length.
pub(super) fn path(text: &str, before: Option<char>) -> Option<usize> {
    if !is_open(before) || !is_rooted(text) {
        return None;
    }
    let length = reach(text);
    let path = &text[..length];
    // 開/off is a choice.
    let is_choice = path.starts_with('/') && before.is_some_and(is_unspaced) && path.matches('/').count() < 2;
    (length > 2 && !is_choice).then_some(length)
}

fn is_rooted(text: &str) -> bool {
    let mut letters = text.chars();
    let start = (letters.next(), letters.next(), letters.next());
    match start {
        (Some('/'), Some(next), _) => next.is_ascii_alphanumeric() || "._-~$%{*@".contains(next),
        (Some('~' | '.'), Some('/'), Some(next)) => next.is_alphanumeric() || "._-$".contains(next),
        (Some('.'), Some('.'), Some('/')) => true,
        (Some('\\'), Some('\\'), Some(next)) => next.is_ascii_alphanumeric(),
        (Some(drive), Some(':'), Some('\\' | '/')) => drive.is_ascii_alphabetic(),
        // $HOME/bin and %APPDATA%\Notes
        (Some(sign @ ('$' | '%')), ..) => {
            let name = text[1..].find(|letter| !is_word(letter)).unwrap_or(text.len() - 1);
            let rest = text[1 + name..].strip_prefix('%').unwrap_or(&text[1 + name..]);
            let is_closed = (sign == '%') == (rest.len() < text.len() - 1 - name);
            let is_name = text[1..].starts_with(|letter: char| letter.is_ascii_alphabetic() || letter == '_');
            is_name && is_closed && rest.starts_with(['/', '\\'])
        }
        _ => false,
    }
}

/// The file at the beginning of a text, such as `main.rs`, `src/main.rs:12` or `.gitignore`; its length. Otherwise how
/// far there cannot be one.
pub(super) fn file(text: &str, before: Option<char>) -> Result<usize, usize> {
    let chunk = chunk(text);
    let name = text[..chunk].trim_end_matches(['.', '-', '/', '\\', '@', '+']);
    let last = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let is_hidden = is_open(before)
        && last.len() > 3
        && last.strip_prefix('.').is_some_and(|name| name.starts_with(|letter: char| letter.is_ascii_lowercase()));
    let is_known = last.rsplit_once('.').is_some_and(|(stem, ending)| is_file(stem, ending));
    let is_windows = name.contains('\\') && name.split('\\').all(|part| !part.is_empty());
    let rest = &text[name.len()..];
    // Without a space nobody can tell where a name starts, unless it stands alone.
    let unspaced = text[..chunk].find(|letter| !is_unspaced(letter)).unwrap_or(chunk);
    let is_alone = before.is_none_or(|letter| "「『“\"'《".contains(letter))
        && rest.chars().next().is_none_or(|letter| "」』”\"'》".contains(letter))
        && !text[unspaced..].starts_with(|letter: char| letter.is_ascii_alphabetic());
    if unspaced > 0 && !is_alone {
        return Err(unspaced);
    }
    if !(is_hidden || is_known || is_windows) {
        return Err(chunk);
    }
    let line = place(rest);
    Ok(name.len() + line + place(&rest[line..]))
}

fn is_file(stem: &str, ending: &str) -> bool {
    let has_one_case = ending == ending.to_ascii_lowercase() || ending == ending.to_ascii_uppercase();
    // 10 a.m. is no file.
    let is_long = ending.len() > 1 || stem.len() > 2;
    let is_known = ENDINGS.split(' ').any(|known| known.eq_ignore_ascii_case(ending));
    has_one_case && is_long && is_known && stem.contains(char::is_alphanumeric)
}

/// The letters that a path without a root may consist of. Those of scripts without spaces have to begin a part of it.
fn chunk(text: &str) -> usize {
    let mut last = '/';
    let end = text.char_indices().find(|&(_, letter)| {
        let may_start = "/\\_-".contains(last) || is_unspaced(last);
        last = letter;
        !(is_word(letter)
            || "._-+@/\\".contains(letter)
            || (may_start && is_unspaced(letter) && letter.is_alphanumeric()))
    });
    end.map_or(text.len(), |(index, _)| index)
}

/// `:12`, the line in a file.
fn place(text: &str) -> usize {
    let digits = text.strip_prefix(':').map_or(0, |line| line.bytes().take_while(u8::is_ascii_digit).count());
    if digits > 0 { 1 + digits } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of a text that `path` keeps.
    fn kept_path(text: &str) -> &str {
        path(text, None).map_or("", |length| &text[..length])
    }

    /// The part of a text that `file` keeps.
    fn kept_file(text: &str) -> &str {
        file(text, None).map_or("", |length| &text[..length])
    }

    #[test]
    fn finds_paths_with_a_root() {
        for (text, path) in [
            ("/usr/local/bin.", "/usr/local/bin"),
            ("/etc", "/etc"),
            ("/help shows", "/help"),
            ("~/Library/Preferences, then", "~/Library/Preferences"),
            ("./build.sh --all", "./build.sh"),
            ("../src/main.rs", "../src/main.rs"),
            ("C:\\Users\\anna\\file.txt", "C:\\Users\\anna\\file.txt"),
            ("D:/Games", "D:/Games"),
            ("\\\\server\\share", "\\\\server\\share"),
            ("$HOME/bin/tool", "$HOME/bin/tool"),
            ("%APPDATA%\\Notes", "%APPDATA%\\Notes"),
            ("/Users/ann/文件/報告.pdf 已", "/Users/ann/文件/報告.pdf"),
            ("/Users/ann/My\\ Files/a", "/Users/ann/My\\ Files/a"),
            ("/app/index.js:10:15)", "/app/index.js:10:15"),
        ] {
            assert_eq!(kept_path(text), path, "{text}");
        }
        assert_eq!(path("/usr/bin", Some('在')), Some(8));
    }

    #[test]
    fn a_slash_alone_makes_no_path() {
        for text in
            ["/", "/ month", "//", "// comment", "/否", "/a", "~", "~5", ".", "..", "...", "a:b", "$5/month", "%", "%d"]
        {
            assert_eq!(kept_path(text), "", "{text}");
        }
        assert_eq!(path("/or", Some('d')), None);
        assert_eq!(path("/month", Some('5')), None);
        assert_eq!(path("/off", Some('開')), None);
    }

    #[test]
    fn finds_files() {
        for (text, file) in [
            ("README.md.", "README.md"),
            ("report-final_2.pdf is", "report-final_2.pdf"),
            ("IMG_1234.HEIC", "IMG_1234.HEIC"),
            ("archive.tar.gz", "archive.tar.gz"),
            ("src/main.rs:42:5: error", "src/main.rs:42:5"),
            ("src\\app\\main.cs", "src\\app\\main.cs"),
            ("SOFTWARE\\Microsoft", "SOFTWARE\\Microsoft"),
            (".gitignore", ".gitignore"),
            ("main.c", "main.c"),
            ("icon@2x.png,", "icon@2x.png"),
            ("Résumé.docx", "Résumé.docx"),
            ("報告.pdf", "報告.pdf"),
            ("app.json檔案", "app.json"),
        ] {
            assert_eq!(kept_file(text), file, "{text}");
        }
        assert_eq!(file("報告.pdf」已", Some('「')), Ok(10));
    }

    #[test]
    fn says_how_far_there_is_no_file() {
        for (text, length) in [
            ("and/or either", 6),
            ("a.m. today", 4),
            ("Done.Go", 7),
            ("word", 4),
            ("TCP/IP.", 7),
            ("...", 3),
            (" ", 0),
            ("", 0),
            ("請打開報告.pdf，", 15),
            ("編輯config.json", 6),
        ] {
            assert_eq!(file(text, None), Err(length), "{text}");
        }
        assert_eq!(file("報告.pdf", Some('開')), Err(6));
    }
}
