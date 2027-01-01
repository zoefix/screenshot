use std::iter::zip;

use super::inline::is_identifier;

const COMMENTS: [&str; 5] = ["//", "# ", "/*", "-- ", "<!--"];
const OPERATORS: &str = "== === != !== += -= *= /= := && || => ?? <-";
const ARITHMETIC: &str = "+ - * / % < > <= >= | & !";
/// Words that begin a line of code. In a sentence they are followed by other words.
const STARTS: &str = "let const var val func fn fun def class struct enum interface trait impl public private \
    protected internal static return import export package using namespace if for while else elif switch case try \
    except catch finally throw raise async await guard defer typedef break continue SELECT INSERT UPDATE DELETE \
    CREATE ALTER DROP";
/// Further words that may stand between the names in code.
const TYPES: &str = "void int float double char bool boolean string byte long short unsigned final override extends \
    implements default mut pub null nil true false";
const COMMANDS: &str = "git npm npx yarn pnpm pip pip3 brew cargo rustup docker kubectl sudo curl wget mkdir chmod \
    chown ssh scp rsync xcodebuild xcrun apt apt-get systemctl python3 defaults winget choco";
/// Commands that are words as well, so they only count behind a prompt.
const PROMPTED: &str = "cd ls cat echo rm cp mv touch open source export vim nano less tail head grep find make node \
    python ruby go swift java scoop dir";

/// The same for lines that are only near each other, such as those of an editor with empty ones between them. A doubtful
/// one has to look at least a little like code, because there may also be a button beside it.
pub fn code_lengths(lines: &[&str]) -> Vec<usize> {
    let ends: Vec<usize> = lines.iter().map(|line| code_end(line)).collect();
    let mut are_code: Vec<bool> = zip(lines, &ends).map(|(line, &end)| is_code(&line[..end])).collect();
    let found = are_code.iter().filter(|&&is_code| is_code).count();
    let filled = zip(lines, &ends).filter(|(line, end)| line[..**end].contains(char::is_alphabetic)).count();
    if found > 1 && found * 2 > filled {
        for (is_code, (line, &end)) in zip(&mut are_code, zip(lines, &ends)) {
            *is_code |= is_doubtful(&line[..end]);
        }
    }
    zip(ends, are_code).map(|(end, is_code)| if is_code { end } else { 0 }).collect()
}

/// How many bytes at the beginning of each line are code: all of them, those in front of a comment, or none.
pub(in crate::protect) fn lines(lines: &[&str]) -> Vec<usize> {
    let ends: Vec<usize> = lines.iter().map(|line| code_end(line)).collect();
    let is_fence = |line: &&str| line.trim_start().starts_with("```");
    let mut is_fenced = false;
    let mut are_code: Vec<bool> = zip(lines, &ends)
        .map(|(line, &end)| {
            is_fenced ^= is_fence(line);
            is_fence(line) || is_fenced || is_code(&line[..end])
        })
        .collect();
    let filled = ends.iter().filter(|&&end| end > 0).count();
    let found = are_code.iter().filter(|&&is_code| is_code).count();
    // Among lines of code even a doubtful one is code.
    if found > 1 && found * 2 > filled && !lines.iter().any(is_fence) {
        for (is_code, (line, &end)) in zip(&mut are_code, zip(lines, &ends)) {
            let bare = without_quotes(&line[..end]);
            *is_code |= is_latin(&bare) && phrases(&bare) < 3;
        }
    }
    zip(ends, are_code).map(|(end, is_code)| if is_code { end } else { 0 }).collect()
}

/// Where a line ends or its comment starts, which people do want to read.
fn code_end(line: &str) -> usize {
    let mut is_quoted = false;
    let mut last = ' ';
    for (index, letter) in line.char_indices() {
        let is_start = (last.is_whitespace() || ")};".contains(last)) && !is_quoted;
        if is_start && COMMENTS.iter().any(|comment| line[index..].starts_with(comment)) {
            return line[..index].trim_end().len();
        }
        is_quoted ^= letter == '"';
        last = letter;
    }
    line.trim_end().len()
}

/// Whether a line could be code: it has something of it, or only words that programs have as well.
fn is_doubtful(line: &str) -> bool {
    let bare = without_quotes(line);
    let words: Vec<&str> = bare.split_whitespace().collect();
    let is_known = |word: &&str| [STARTS, TYPES].iter().any(|list| contains(list, word.trim_end_matches([':', ';'])));
    !words.is_empty()
        && is_latin(&bare)
        && phrases(&bare) == 0
        && (words.iter().all(is_known) || signs(&bare, &words).iter().any(|&is_there| is_there))
}

fn is_code(line: &str) -> bool {
    let bare = without_quotes(line);
    let words: Vec<&str> = bare.split_whitespace().collect();
    let (Some(first), Some(last)) = (words.first(), words.last()) else { return false };
    if !is_latin(&bare) {
        return false;
    }
    if first.starts_with('}') || last.ends_with('{') || is_import(&words) || is_command(&words) || has_prompt(&bare) {
        return true;
    }
    let is_key = bare.starts_with('"') && bare.contains("\":");
    let is_property = first.ends_with(':') && first.starts_with(|letter: char| letter.is_ascii_lowercase());
    let is_tag = bare.trim_start().strip_prefix('<').is_some_and(|tag| tag.starts_with(char::is_alphabetic));
    let strong = 2 * usize::from(is_key)
        + usize::from(words.contains(&"="))
        + usize::from(words.iter().any(|word| contains(OPERATORS, word)))
        + usize::from(contains(STARTS, first.trim_end_matches(':')))
        + usize::from(last.ends_with(';'))
        + usize::from(last.ends_with(';') && is_property)
        + usize::from(last.ends_with('('))
        + usize::from(is_tag)
        + usize::from(bare.contains("</") || bare.contains("/>"))
        + usize::from(bare.contains("(\"") || bare.contains("('"));
    let weak = signs(&bare, &words).into_iter().filter(|&is_there| is_there).count();
    strong > 2 || (strong > 0 && strong + weak > 1 && phrases(&bare) == 0)
}

/// What code often has, and sentences seldom do.
fn signs(bare: &str, words: &[&str]) -> [bool; 6] {
    [
        words.iter().any(|word| contains(ARITHMETIC, word)),
        words.iter().any(|word| has_member(word)),
        words.iter().any(|word| has_call(word)),
        words.iter().any(|word| word.contains('=') && *word != "=" && !contains(OPERATORS, word)),
        bare.split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_')).any(is_identifier),
        ["->", "::", "++", "--", "()"].iter().any(|sign| bare.contains(sign)),
    ]
}

fn is_import(words: &[&str]) -> bool {
    match words {
        ["import" | "package", _] | ["import", _, "as", _] | ["from", _, "import", ..] => true,
        [first, _, ..] => ["#include", "#import", "#define", "#ifdef", "#ifndef", "#pragma"].contains(first),
        _ => false,
    }
}

/// Whether a line is typed into a terminal, such as `$ cd src` or `git commit -m "…"`.
fn is_command(words: &[&str]) -> bool {
    let (words, is_prompted) = match words {
        ["$" | "%" | "❯" | "➜", rest @ ..] => (rest, true),
        _ => (words, false),
    };
    let Some((name, arguments)) = words.split_first() else { return false };
    let has_option = arguments.iter().any(|word| word.starts_with('-') || word.contains(['/', '=', '~']));
    let is_short =
        arguments.len() < 4 && !arguments.iter().any(|word| word.contains(|letter: char| letter.is_ascii_uppercase()));
    let is_known = contains(COMMANDS, name) || (is_prompted && contains(PROMPTED, name));
    is_known && !arguments.is_empty() && (has_option || is_short)
}

/// Whether a line starts like those of a terminal on Windows, such as `PS C:\src>` or `C:\src>`.
fn has_prompt(bare: &str) -> bool {
    let bare = bare.trim_start();
    let folder = bare.strip_prefix("PS ").unwrap_or(bare);
    let is_path = matches!(folder.as_bytes(), [drive, b':', b'\\', ..] if drive.is_ascii_alphabetic());
    is_path && folder.split_once('>').is_some_and(|(folder, _)| !folder.ends_with(' '))
}

/// Whether something like `user.name` is in a word, which is neither an address nor a path.
fn has_member(word: &str) -> bool {
    let is_name = |part: &str| part.len() > 1;
    !word.contains(['/', '@'])
        && word
            .split(|letter: char| !(letter.is_ascii_alphanumeric() || letter == '_' || letter == '.'))
            .any(|chain| chain.split_once('.').is_some_and(|(object, member)| is_name(object) && is_name(member)))
}

/// Whether something like `name(` is in a word, but not (s) for the plural.
fn has_call(word: &str) -> bool {
    word.split_once(['(', '[']).is_some_and(|(name, inside)| {
        name.ends_with(|letter: char| letter.is_ascii_alphanumeric())
            && !inside.starts_with("s)")
            && !inside.starts_with("es)")
    })
}

/// How often two ordinary words follow each other, as they do in sentences.
fn phrases(bare: &str) -> usize {
    let is_ordinary = |word: &str| {
        let word = word.trim_end_matches([',', '.', ':', ';', '!', '?']);
        word.len() > 1
            && word.bytes().all(|byte| byte.is_ascii_alphabetic())
            && !is_identifier(word)
            && ![STARTS, TYPES].iter().any(|list| contains(list, word))
    };
    let ordinary: Vec<bool> = bare.split_whitespace().map(is_ordinary).collect();
    ordinary.windows(2).filter(|pair| pair[0] && pair[1]).count()
}

fn is_latin(text: &str) -> bool {
    !text.contains(|letter: char| letter.is_alphabetic() && !letter.is_ascii())
}

fn without_quotes(line: &str) -> String {
    line.split('"').step_by(2).collect::<Vec<_>>().join("\"\"")
}

fn contains(list: &str, word: &str) -> bool {
    list.split(' ').any(|known| known == word)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The part of each line that is code.
    fn code(text: &str) -> Vec<&str> {
        let all: Vec<&str> = text.split('\n').collect();
        zip(&all, lines(&all)).map(|(line, end)| &line[..end]).collect()
    }

    #[test]
    fn knows_code() {
        for line in [
            "let total = items.count",
            "const App = () => {",
            "    if user.isActive {",
            "for (let i = 0; i < 10; i++) {",
            "public static void main(String[] args) {",
            "return value;",
            "foo();",
            "int count = 5;",
            "}",
            "def main():",
            "print(\"Hello, world\")",
            "import os",
            "from os import path",
            "#include <stdio.h>",
            "export default App;",
            "export PATH=\"$HOME/bin:$PATH\"",
            "<div class=\"box\">",
            "<p>Hello world</p>",
            "\"name\": \"Aurora\",",
            "margin: 0 auto;",
            "SELECT * FROM users WHERE id = 5;",
            "npm install --save react",
            "git commit -m \"Fix typo\"",
            "sudo rm -rf /",
            "$ cd src",
            "winget install --id Git.Git",
            "PS C:\\Users\\anna> Get-ChildItem",
            "PS C:\\Program Files> .\\build.ps1 -Release",
            "C:\\src>dir",
        ] {
            assert_eq!(code(line), [line], "{line}");
        }
    }

    #[test]
    fn knows_sentences() {
        for line in [
            "",
            "Save changes?",
            "Settings -> Privacy & Security",
            "A = Area, B = Base",
            "Color: red; size: large",
            "to use the Services; or",
            "if you agree;",
            "return to the previous page",
            "let me know if you need help",
            "for the first time in years",
            "import photos from your camera",
            "Use foo() to get my_var",
            "Edit config.json and set max_size",
            "See https://example.com/?a=1&b=2 now",
            "Press [Enter] to continue",
            "Hello, {name}! You have {count} files.",
            "Run git status to see the changes",
            "$ per month",
            "C:\\ > Users > anna",
            "PS I have left you some cake",
            "winget is a tool that installs programs",
            "<b>Note</b> that this works",
            "名稱 = 值;",
        ] {
            assert_eq!(code(line), [""], "{line}");
        }
    }

    #[test]
    fn people_want_to_read_comments() {
        assert_eq!(code("let size = 5 // The size"), ["let size = 5"]);
        assert_eq!(code("  // Say hello"), [""]);
        assert_eq!(code("# Heading"), [""]);
        assert_eq!(code("print(\"a // b\")"), ["print(\"a // b\")"]);
    }

    #[test]
    fn lines_of_code_support_each_other() {
        assert_eq!(code("let a = b.c\nreturn a;\na"), ["let a = b.c", "return a;", "a"]);
        assert_eq!(
            code("Install it like this:\n$ brew install ffmpeg\n$ cd project\nThen restart your computer."),
            ["", "$ brew install ffmpeg", "$ cd project", ""]
        );
        assert_eq!(code("return a;\nPrivacy\nTerms\nHelp"), ["return a;", "", "", ""]);
    }

    #[test]
    fn lines_nearby_tell_whether_it_is_code() {
        let lengths = |lines: &[&str]| code_lengths(lines);
        let lines = [
            "1",
            "import AppKit",
            "// Keeps the panel in front",
            "final class FloatingPanel: NSPanel {",
            "return  // Nothing to do",
            "if !area.contains(frame) { setFrameOrigin(point) }",
            "orderFrontRegardless()// 不搶走焦點",
            "}",
            "Copy",
            "Build succeeded",
        ];
        assert_eq!(lengths(&lines), [0, 13, 0, 36, 6, 50, 22, 1, 0, 0]);
        // By themselves these are words.
        assert_eq!(lengths(&["return", "Privacy", "Terms"]), [0, 0, 0]);
    }

    #[test]
    fn everything_between_fences_is_code() {
        assert_eq!(code("```swift\nany words here\n```\nany words here"), ["```swift", "any words here", "```", ""]);
    }
}
