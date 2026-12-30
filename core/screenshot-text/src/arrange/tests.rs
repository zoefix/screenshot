use super::BlockKind::{Button, Heading, ListItem, Paragraph, TableCell};
use super::*;
use crate::letters;

/// The font size of the pages in these tests.
const SIZE: f64 = 16.0;

/// A line at a place in font sizes.
fn line(text: &str, x: f64, y: f64) -> PlacedLine {
    sized(text, x, y, 1.0)
}

/// A line in a font that is `scale` times as large.
fn sized(text: &str, x: f64, y: f64, scale: f64) -> PlacedLine {
    let size = SIZE * scale;
    let width = letters::measure(text) * size;
    PlacedLine { text: text.to_owned(), x: x * SIZE, y: y * SIZE, width, height: 1.1 * size }
}

/// Lines below each other, `step` font sizes apart.
fn column(texts: &[&str], x: f64, y: f64, step: f64) -> Vec<PlacedLine> {
    texts.iter().enumerate().map(|(index, text)| line(text, x, y + index as f64 * step)).collect()
}

/// Breaks a text the way a page of this width does, between words and between Chinese or Japanese characters.
fn broken(text: &str, width: f64) -> Vec<String> {
    let mut lines = vec![String::new()];
    let mut piece = String::new();
    let mut letters = text.chars().peekable();
    while let Some(letter) = letters.next() {
        piece.push(letter);
        let may_break = letters.peek().is_none_or(|&next| {
            let is_dense = letters::is_unspaced(letter) || letters::is_unspaced(next);
            let is_kept = letters::is_opening(letter) || letters::is_closing(next) || next == ' ';
            letter == ' ' || (is_dense && !is_kept)
        });
        if may_break {
            let last = lines.last_mut().unwrap();
            if letters::measure(&format!("{last}{}", piece.trim_end())) > width {
                lines.push(String::new());
            }
            lines.last_mut().unwrap().push_str(&std::mem::take(&mut piece));
        }
    }
    lines.iter().map(|line| line.trim_end().to_owned()).collect()
}

fn paragraph(text: &str, width: f64, x: f64, y: f64) -> Vec<PlacedLine> {
    let lines = broken(text, width);
    column(&lines.iter().map(String::as_str).collect::<Vec<_>>(), x, y, 1.5)
}

fn texts(lines: &[PlacedLine]) -> Vec<String> {
    arrange(lines).into_iter().map(|block| block.text).collect()
}

const ENGLISH: &str = "Screenshot keeps every picture on this Mac. Nothing is sent anywhere, and there is no account \
                       to sign in to, so what you capture stays with you until you decide to share it.";
const TRADITIONAL: &str = "螢幕截圖會留在這台電腦上，不會傳送到任何地方，也不需要註冊帳號。選好範圍之後按一下按鍵，\
                           就能複製、儲存、標註或是翻譯，也可以把圖片固定在最上層隨時對照。";
const SIMPLIFIED: &str = "按下 Return 就会把图片复制到剪贴板，再按一次 Escape 就能离开。如果想把图片存成 PNG \
                          文件，请在设置里选择要保存的文件夹位置。";
const JAPANESE: &str = "スクリーンショットはこのMacの中だけに保存されます。どこにも送信されず、\
                        アカウントの登録も必要ありません。範囲を選んでキーを押すだけで、コピーや保存、\
                        翻訳ができます。";
const KOREAN: &str = "스크린샷은 이 Mac에만 저장됩니다. 어디에도 전송되지 않으며 계정도 필요하지 않습니다. 영역을 \
                      선택하고 키를 누르면 바로 복사하거나 저장할 수 있습니다.";

#[test]
fn mends_paragraphs_in_every_language() {
    for (text, width) in [(ENGLISH, 24.0), (TRADITIONAL, 16.0), (SIMPLIFIED, 17.0), (JAPANESE, 15.0), (KOREAN, 16.0)] {
        let lines = paragraph(text, width, 2.0, 3.0);
        assert!(lines.len() > 3, "{text}");
        let numbers = (0..lines.len() as u32).collect();
        let expected = ArrangedBlock { kind: Paragraph, cell: None, lines: numbers, text: text.into() };
        assert_eq!(arrange(&lines), [expected]);
    }
}

#[test]
fn korean_words_may_be_broken_as_well() {
    let lines = ["스크린샷은 컴퓨터에만 저장됩", "니다 어디에도 전송되지 않으", "며 계정도 필요하지 않습니다"];
    assert_eq!(texts(&column(&lines, 0.0, 0.0, 1.5)), [lines.concat()]);
}

#[test]
fn two_lines_are_enough_when_the_first_one_is_not_finished() {
    let dialog = ["“Screenshot” would like to access files in your", "Documents folder."];
    assert_eq!(texts(&column(&dialog, 0.0, 0.0, 1.3)), [dialog.join(" ")]);

    let (first, second) = ("Screenshot needs this permission to", "take screenshots.");
    let indent = (letters::measure(first) - letters::measure(second)) / 2.0;
    let centered = [line(first, 5.0, 0.0), line(second, 5.0 + indent, 1.3)];
    assert_eq!(texts(&centered), [format!("{first} {second}")]);

    let done = ["已經把圖片複製到剪貼簿了。", "可以直接貼上。"];
    assert_eq!(texts(&column(&done, 0.0, 0.0, 1.7)), done);
}

#[test]
fn entries_of_a_menu_stay_apart() {
    let english = ["New Window", "New Private Window", "Open File…", "Close"];
    for menu in [english, ["新增視窗", "開啟檔案", "關閉", "列印"]] {
        let blocks = arrange(&column(&menu, 1.0, 1.0, 1.8));
        assert!(blocks.iter().all(|block| block.kind == Button));
        assert_eq!(blocks.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), menu);
    }
}

#[test]
fn finds_headings_and_paragraphs() {
    let mut lines = vec![sized("Getting started with Screenshot", 0.0, 0.0, 2.0)];
    lines.extend(paragraph(ENGLISH, 24.0, 0.0, 3.5));
    let second = lines.len();
    lines.extend(paragraph(ENGLISH, 24.0, 0.0, 3.5 + 1.5 * second as f64));
    let blocks = arrange(&lines);
    assert_eq!(blocks.iter().map(|block| block.kind).collect::<Vec<_>>(), [Heading, Paragraph, Paragraph]);
    assert_eq!(blocks[1].text, ENGLISH);
    assert_eq!(blocks[2].lines[0], second as u32);
}

#[test]
fn an_indentation_begins_a_paragraph() {
    let page = [
        line("第一段的開頭會縮排兩個字寬", 2.0, 0.0),
        line("接下來的每一行都從左邊的邊緣開始", 0.0, 1.5),
        line("而且這一行剛好把整個寬度都填滿了", 0.0, 3.0),
        line("第二段也是從縮排的地方開始", 2.0, 4.5),
        line("所以看得出來是新的一段。", 0.0, 6.0),
    ];
    let blocks = arrange(&page);
    assert_eq!(blocks.iter().map(|block| block.lines.clone()).collect::<Vec<_>>(), [vec![0, 1, 2], vec![3, 4]]);
}

#[test]
fn items_of_a_list_go_on_beside_their_bullets() {
    let list = [
        line("• Copies the image to the clipboard, so that it", 0.0, 0.0),
        line("can be pasted right away", 1.2, 1.5),
        line("• Saves it as a file", 0.0, 3.0),
        line("3.", 0.0, 4.5),
        line("Shows a thumbnail", 2.0, 4.5),
    ];
    let blocks = arrange(&list);
    assert!(blocks.iter().all(|block| block.kind == ListItem));
    let first = "• Copies the image to the clipboard, so that it can be pasted right away";
    assert_eq!(texts(&list), [first, "• Saves it as a file", "3. Shows a thumbnail"]);
}

#[test]
fn reads_columns_one_after_the_other() {
    let title = "A title that goes over both columns of this page";
    let footer = "This line below both of the columns is as wide as the whole page, from its left edge to the right";
    let mut lines = paragraph(TRADITIONAL, 20.0, 24.0, 5.0);
    lines.extend(paragraph(ENGLISH, 20.0, 0.0, 5.0));
    lines.extend([line(footer, 0.0, 30.0), sized(title, 0.0, 0.0, 2.0)]);
    assert_eq!(texts(&lines), [title, ENGLISH, TRADITIONAL, footer]);

    // Paragraphs that begin side by side do not make a table.
    let mut lines = paragraph(ENGLISH, 20.0, 0.0, 0.0);
    lines.extend(paragraph(TRADITIONAL, 20.0, 24.0, 0.0));
    lines.extend(paragraph(TRADITIONAL, 20.0, 0.0, 20.0));
    lines.extend(paragraph(ENGLISH, 20.0, 24.0, 20.0));
    assert_eq!(texts(&lines), [ENGLISH, TRADITIONAL, TRADITIONAL, ENGLISH]);
}

#[test]
fn reads_a_table_row_by_row() {
    let rows = [["Name", "Size", "Kind"], ["Report.pdf", "2 MB", "PDF document"], ["Photo", "14 MB", "PNG image"]];
    let below = "Everything below the table is ordinary text again, and wider than any of its columns";
    for step in [1.3, 2.0, 3.0] {
        let mut lines = Vec::new();
        for (column, x) in [0.0, 12.0, 20.0].into_iter().enumerate() {
            let cells = rows.map(|row| row[column]);
            lines.extend(self::column(&cells, x, 0.0, step));
        }
        lines.push(line(below, 0.0, 12.0));
        let blocks = arrange(&lines);
        assert!(blocks[..9].iter().all(|block| block.kind == TableCell), "{step}");
        assert_eq!(blocks[..9].iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), rows.concat(), "{step}");
        assert_eq!((blocks.len(), blocks[9].kind), (10, Paragraph));
    }
}

#[test]
fn a_spreadsheet_takes_the_table() {
    let rows = [
        [("Name", 0.0), ("Size", 14.0), ("Kind", 24.0)],
        [("Report.pdf", 0.0), ("2 MB", 17.0), ("PDF document", 24.0)],
        [("Folder", 0.0), ("", 0.0), ("Folder", 24.0)],
        [("", 0.0), ("14 MB", 16.5), ("PNG image", 24.0)],
    ];
    let mut lines = vec![line("Everything that was saved today, with its size and its kind", 0.0, -4.0)];
    for (row, cells) in rows.iter().enumerate() {
        let cells = cells.iter().filter(|cell| !cell.0.is_empty());
        lines.extend(cells.map(|(text, x)| line(text, *x, row as f64 * 2.2)));
    }
    let expected = "Everything that was saved today, with its size and its kind\n\
                    Name\tSize\tKind\nReport.pdf\t2 MB\tPDF document\nFolder\t\tFolder\n\t14 MB\tPNG image";
    assert_eq!(transcript(&arrange(&lines)), expected);
}

#[test]
fn a_loose_table_has_no_empty_places() {
    let rows: [&[(&str, f64)]; 5] = [
        &[("About", 0.0), ("Style", 14.0), ("Plain", 40.0)],
        &[("The corners are transparent", 14.0)],
        &[("Corners like those of the system", 14.0)],
        &[("Radius", 14.0), ("16 pt", 54.0)],
        &[("Format", 14.0), ("PNG", 54.5)],
    ];
    let place = |(row, cells): (usize, &&[(&str, f64)])| {
        cells.iter().map(|(text, x)| line(text, *x, row as f64 * 2.4)).collect::<Vec<_>>()
    };
    let lines: Vec<PlacedLine> = rows.iter().enumerate().flat_map(place).collect();
    let expected = "About\tStyle\tPlain\nThe corners are transparent\nCorners like those of the system\n\
                    Radius\t16 pt\nFormat\tPNG";
    assert_eq!(transcript(&arrange(&lines)), expected);
}

#[test]
fn text_without_a_table_has_no_tabs() {
    let mut lines = vec![sized("Getting started with Screenshot", 0.0, 0.0, 2.0)];
    lines.extend(paragraph(ENGLISH, 24.0, 0.0, 3.5));
    assert_eq!(transcript(&arrange(&lines)), format!("Getting started with Screenshot\n{ENGLISH}"));
    assert_eq!(transcript(&[]), "");
}

#[test]
fn the_layout_keeps_every_place() {
    let page = "total 24        12:30\n  drwxr-xr-x    screens\n\nlet 名稱 = 1;    // 註解\n    return 名稱;";
    let mut lines = Vec::new();
    for (row, text) in page.lines().enumerate() {
        // Every letter has the same width here, and the others are twice as wide.
        let mut column = 0;
        for part in text.split("  ") {
            let own = part.trim_start();
            let start = column + part.len() - own.len();
            let width: usize = own.chars().map(|letter| if letters::is_ideographic(letter) { 2 } else { 1 }).sum();
            if !own.is_empty() {
                let (x, y) = (30.0 + start as f64 * 9.6, row as f64 * 22.4);
                lines.push(PlacedLine { text: own.into(), x, y, width: width as f64 * 9.6, height: 17.6 });
            }
            column = start + width + 2;
        }
    }
    assert_eq!(layout(&lines), page);
    assert_eq!(layout(&[]), "");
}

#[test]
fn an_inexact_edge_is_no_indentation() {
    let mut lines = vec![sized("About pictures", 0.35, 0.0, 1.8), line("Every picture stays on this Mac", 0.0, 3.0)];
    lines.push(line("until you decide to share it.", 0.28, 4.5));
    lines.push(line("- One letter is one", 0.75, 6.0));
    assert_eq!(
        layout(&lines),
        "About pictures\n\nEvery picture stays on this Mac\nuntil you decide to share it.\n  - One letter is one"
    );
}

#[test]
fn a_sidebar_comes_before_what_is_next_to_it() {
    let sidebar = ["General", "Shortcuts", "Capture", "Style", "Privacy", "About"];
    let content = ["Launch at login", "Show a thumbnail", "On the right", "Six seconds", "Language", "English", "Done"];
    let mut lines = column(&content, 14.0, 0.0, 1.7);
    lines.extend(column(&sidebar, 0.0, 0.0, 2.15));
    assert_eq!(texts(&lines), [&sidebar[..], &content[..]].concat());
}

#[test]
fn a_conversation_goes_from_top_to_bottom() {
    let messages = ["Are you there?", "Yes, just now", "Lunch?", "In five minutes", "Great"];
    let place = |index: usize| line(messages[index], (index % 2) as f64 * 20.0, index as f64 * 3.0);
    assert_eq!(texts(&(0..messages.len()).rev().map(place).collect::<Vec<_>>()), messages);
}

#[test]
fn a_listing_keeps_its_lines_and_its_indentation() {
    let code = "fn main() {\n    let a = compute(1, 2);\n    return a;\n}";
    let mut lines = Vec::new();
    for (index, text) in code.lines().enumerate() {
        let indentation = text.len() - text.trim_start().len();
        // Every letter has the same width here.
        let (x, width) = (40.0 + indentation as f64 * 9.6, text.trim_start().len() as f64 * 9.6);
        lines.push(PlacedLine { text: text.trim_start().into(), x, y: index as f64 * 22.4, width, height: 17.6 });
    }
    assert_eq!(texts(&lines), [code]);

    let numbers = ["1", "2", "3", "4"];
    lines.extend(numbers.iter().enumerate().map(|(index, number)| line(number, 0.0, index as f64 * 1.4)));
    assert_eq!(texts(&lines), [numbers.join("\n").as_str(), code]);
}

/// An empty line has made two of them out of a listing, and the first one looks like a sentence without its end.
#[test]
fn a_comment_does_not_go_on_in_the_code_below_it() {
    let comment = "// Keeps the panel in front of all other windows";
    let both = [comment, "final class FloatingPanel: NSPanel {"];
    assert_eq!(texts(&column(&both, 4.0, 2.0, 1.5)), [both.join("\n")]);
    let both =
        ["if !area.contains(frame) { setFrameOrigin(point) }", "orderFrontRegardless() // Does not take the focus"];
    assert_eq!(texts(&column(&both, 4.0, 2.0, 1.5)), [both.join("\n")]);
}

/// 13 points above 11, as in the settings of the system.
#[test]
fn a_note_is_no_part_of_the_name_above_it() {
    let both = ["Tint windows with the wallpaper color", "Windows take on some of the color behind them."];
    let lines = [line(both[0], 4.0, 2.0), sized(both[1], 4.0, 3.45, 11.0 / 13.0)];
    assert_eq!(texts(&lines), both);
}

/// The box around the first line is much too high, as reading makes it now and then.
#[test]
fn the_last_word_stays_with_its_paragraph() {
    let mut lines = column(&["有人看過星期六的天氣嗎？我有點擔心那段山", "路。"], 4.0, 2.0, 1.45);
    lines[0].y -= 0.25 * SIZE;
    lines[0].height = 1.6 * SIZE;
    assert_eq!(texts(&lines), ["有人看過星期六的天氣嗎？我有點擔心那段山路。"]);
}

#[test]
fn puts_the_parts_of_a_line_together() {
    let lines = [line("world", 3.0, 0.02), line("Hello", 0.0, 0.0)];
    let expected = ArrangedBlock { kind: Button, cell: None, lines: vec![1, 0], text: "Hello world".into() };
    assert_eq!(arrange(&lines), [expected]);
}

#[test]
fn follows_the_direction_of_the_text() {
    let upright = |text: &str, x: f64| {
        let length = letters::measure(text) * SIZE;
        PlacedLine { text: text.into(), x, y: 10.0, width: 1.1 * SIZE, height: length }
    };
    let columns = [upright("左へ読んでいきます", 76.0), upright("縦書きの日本語の文章は右から", 100.0)];
    assert_eq!(texts(&columns), ["縦書きの日本語の文章は右から左へ読んでいきます"]);

    let buttons = [line("אישור", 5.0, 0.0), line("ביטול", 15.0, 0.0)];
    assert_eq!(texts(&buttons), ["ביטול", "אישור"]);
}

#[test]
fn leaves_out_what_is_nowhere() {
    assert!(arrange(&[]).is_empty());
    let good = line("Here", 1.0, 1.0);
    let bad = [
        PlacedLine { text: "  ".into(), ..good.clone() },
        PlacedLine { x: f64::NAN, ..good.clone() },
        PlacedLine { y: f64::INFINITY, ..good.clone() },
        PlacedLine { width: 0.0, ..good.clone() },
        PlacedLine { height: -5.0, ..good.clone() },
        PlacedLine { x: 1e300, ..good.clone() },
    ];
    assert!(arrange(&bad).is_empty());
    let blocks = arrange(&[&bad[..], &[good]].concat());
    assert_eq!(blocks.iter().map(|block| block.lines.clone()).collect::<Vec<_>>(), [vec![6]]);
}

#[test]
fn every_line_appears_once_on_any_page() {
    let mut state = 0x2545_F491_u32;
    let mut random = |limit: u32| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        f64::from(state % limit)
    };
    let words = ["word", "ten words", "a longer text", "字", "說明文字", "• item", "2.", "x = y;", "\u{200B}"];
    for count in [1, 2, 7, 60, 900] {
        let page = (0..count).map(|_| {
            let (text, x, y) = (words[random(9) as usize], random(900), random(700));
            PlacedLine { text: text.into(), x, y, width: 1.0 + random(300), height: 1.0 + random(40) }
        });
        let blocks = arrange(&page.collect::<Vec<_>>());
        let mut found: Vec<u32> = blocks.into_iter().flat_map(|block| block.lines).collect();
        found.sort_unstable();
        assert_eq!(found, (0..count).collect::<Vec<_>>());
    }
}
