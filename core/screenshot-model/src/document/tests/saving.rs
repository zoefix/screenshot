use super::*;

/// What this version writes. Files like this have to stay readable, whatever comes later.
const SAVED: &str = r#"
{"version":1,
"frame":{"width":400.0,"height":250.0,"turns":1,"flipped":true,
"crop":{"x":10.0,"y":0.0,"width":100.0,"height":400.0}},
"marks":[
{"id":3,"tool":"arrow",
"style":{"color":689407,"width":6.0,"size":20.0,"line":"bent","fill":"none","corner_radius":8.0,
"has_background":false,"alignment":"leading","redaction":"pixelate","strength":0.5,"zoom":2.0,"stamp":"👍","number":0},
"points":[[10.0,20.5],[110.0,20.5],[60.0,-3.25]]},
{"id":4,"tool":"counter",
"style":{"color":16729402,"width":4.0,"size":28.0,"line":"arrow","fill":"none","corner_radius":8.0,
"has_background":false,"alignment":"leading","redaction":"pixelate","strength":0.5,"zoom":2.0,"stamp":"👍","number":7},
"points":[[50.0,60.0]]},
{"id":9,"tool":"redaction",
"style":{"color":16729402,"width":4.0,"size":20.0,"line":"arrow","fill":"none","corner_radius":8.0,
"has_background":false,"alignment":"leading","redaction":"blur","strength":0.9,"zoom":2.0,"stamp":"👍","number":0},
"area":{"x":5.0,"y":6.0,"width":70.0,"height":8.0},"seed":18446744073709551615}
]}"#;

/// A file with a single mark in the style its tool starts with.
fn file(tool: MarkTool, shape: &str) -> String {
    let (name, style) = (serde_json::to_string(&tool).unwrap(), serde_json::to_string(&mark_style(tool)).unwrap());
    format!(r#"{{"version":1,"marks":[{{"id":1,"tool":{name},"style":{style},{shape}}}]}}"#)
}

fn is_malformed(text: &str) -> bool {
    matches!(MarkDocument::from_json(text), Err(MarkError::Malformed))
}

#[test]
fn the_format_of_a_file_does_not_change() {
    let saved: String = SAVED.split_whitespace().collect();
    let mut document = MarkDocument::from_json(&saved).unwrap();
    assert_eq!(document.to_json(), saved);
    assert_eq!(ids(&document), [3, 4, 9]);
    assert_eq!(draw(&mut document, MarkTool::Stamp, point(50.0, 50.0), point(50.0, 50.0)), 10);
}

#[test]
fn every_tool_is_saved_in_its_own_way() {
    const LINE: &str = r#""points":[[10.0,10.0],[90.0,50.0]]"#;
    const AREA: &str = r#""area":{"x":10.0,"y":10.0,"width":80.0,"height":40.0}"#;
    for (tool, shape) in [
        (MarkTool::Arrow, LINE),
        (MarkTool::Rectangle, AREA),
        (MarkTool::Ellipse, AREA),
        (MarkTool::Pen, LINE),
        (MarkTool::Highlighter, LINE),
        (MarkTool::Text, r#""area":{"x":90.0,"y":38.0,"width":60.0,"height":24.0},"text":"Hello""#),
        (MarkTool::Spotlight, AREA),
        (MarkTool::Magnifier, r#""points":[[10.0,10.0],[99.44,10.0]]"#),
        (MarkTool::Stamp, r#""points":[[90.0,50.0]]"#),
    ] {
        let mut document = MarkDocument::new();
        draw(&mut document, tool, point(10.0, 10.0), point(90.0, 50.0));
        assert_eq!(document.to_json(), file(tool, shape));
    }
}

#[test]
fn a_text_without_characters_is_not_saved() {
    let mut document = MarkDocument::new();
    let empty = document.to_json();
    document.begin(MarkTool::Text, mark_style(MarkTool::Text), point(50.0, 50.0));
    let id = document.finish().unwrap();
    assert_eq!(document.to_json(), empty);
    assert_eq!(empty, r#"{"version":1,"marks":[]}"#);

    let text = "A \"quote\",\n\ttwo lines \\ and 圖片 👍🏽";
    document.set_text(id, text, 90.0, 48.0);
    let read = MarkDocument::from_json(&document.to_json()).unwrap();
    assert_eq!(read.text(id).as_deref(), Some(text));
}

#[test]
fn refuses_what_is_no_document_of_marks() {
    let stamp = file(MarkTool::Stamp, r#""points":[[1.0,2.0]]"#);
    assert!(!is_malformed(&stamp));
    for (old, new) in [
        (r#""version":1"#, r#""version":2"#),
        (r#""version":1,"#, ""),
        (r#""version":1"#, r#""version":1,"version":1"#),
        (r#""version":1"#, r#""version":1,"author":null"#),
        (r#""version":1"#, r#""version":1,"frame":{"width":9,"height":9}"#),
        (r#""id":1"#, r#""id":-1"#),
        (r#""id":1"#, r#""id":1.5"#),
        (r#""id":1,"#, ""),
        (r#""tool":"stamp""#, r#""tool":"Stamp""#),
        (r#""tool":"stamp""#, r#""tool":"arrow""#),
        (r#""tool":"stamp""#, r#""tool":"redaction""#),
        (r#""zoom":2.0"#, r#""zoom":null"#),
        (r#""zoom":2.0"#, r#""zoom":1e999"#),
        (r#""zoom":2.0,"#, ""),
        ("[[1.0,2.0]]", "[]"),
        ("[[1.0,2.0]]", "[[1.0]]"),
        ("[[1.0,2.0]]", "[[1.0,2.0,3.0]]"),
        ("[[1.0,2.0]]", "[[1.0,2.0],[3.0,4.0]]"),
        ("[[1.0,2.0]]", r#"[[1.0,2.0]],"seed":1"#),
        ("[[1.0,2.0]]", r#"[[1.0,2.0]],"text":"Hello""#),
        ("[[1.0,2.0]]", r#"[[1.0,2.0]],"area":{"x":0,"y":0,"width":9,"height":9}"#),
    ] {
        assert!(stamp.contains(old), "{old}");
        assert!(is_malformed(&stamp.replace(old, new)), "{new:?} instead of {old:?}");
    }
    let (shorter, longer) = (&stamp[..stamp.len() - 1], format!("{stamp}{stamp}"));
    for text in ["", " ", "null", "[]", "{}", "👍", shorter, &longer] {
        assert!(is_malformed(text), "{text:?}");
    }

    let blank = r#""area":{"x":0,"y":0,"width":9,"height":9},"text":" \n ""#;
    assert!(is_malformed(&file(MarkTool::Text, blank)));
    let marks = |ids: [u64; 2]| {
        let mark = &stamp[r#"{"version":1,"marks":["#.len()..stamp.len() - 2];
        let marks = ids.map(|id| mark.replace(r#""id":1"#, &format!(r#""id":{id}"#)));
        format!(r#"{{"version":1,"marks":[{}]}}"#, marks.join(","))
    };
    assert!(!is_malformed(&marks([1, 2])));
    assert!(is_malformed(&marks([1, 1])) && is_malformed(&marks([2, 1])), "the oldest comes first");
}

#[test]
fn refuses_too_much_of_anything() {
    let points = |count: usize| file(MarkTool::Pen, &format!(r#""points":[{}]"#, vec!["[0,0]"; count].join(",")));
    assert!(!is_malformed(&points(100_000)) && is_malformed(&points(100_001)));

    let text = |length: usize| {
        let text = "x".repeat(length);
        file(MarkTool::Text, &format!(r#""area":{{"x":0,"y":0,"width":9,"height":9}},"text":"{text}""#))
    };
    assert!(!is_malformed(&text(MAX_TEXT)) && is_malformed(&text(MAX_TEXT + 1)));

    let stamp = file(MarkTool::Stamp, r#""points":[[1.0,2.0]]"#);
    let blanks = |count: usize| format!("{stamp}{}", " ".repeat(count));
    assert!(!is_malformed(&blanks(1 << 20)) && is_malformed(&blanks(64 << 20)));

    for start in ["", r#"{"version":"#, r#"{"version":1,"marks":"#, r#"{"version":1,"frame":"#, r#"{"a":"#] {
        for deep in ["[", r#"{"marks":"#] {
            assert!(is_malformed(&format!("{start}{}", deep.repeat(500_000))), "{start}{deep}");
        }
    }
}

#[test]
fn a_document_can_be_full() {
    let mark = file(MarkTool::Stamp, r#""points":[[1.0,2.0]]"#);
    let mark = &mark[r#"{"version":1,"marks":["#.len()..mark.len() - 2];
    let marks = |count: u64| {
        let marks: Vec<String> = (1..=count).map(|id| mark.replacen('1', &id.to_string(), 1)).collect();
        format!(r#"{{"version":1,"marks":[{}]}}"#, marks.join(","))
    };
    assert!(is_malformed(&marks(10_001)));

    let mut document = MarkDocument::from_json(&marks(10_000)).unwrap();
    let begin = |document: &mut MarkDocument| {
        document.begin(MarkTool::Stamp, mark_style(MarkTool::Stamp), point(5.0, 5.0));
        document.finish()
    };
    assert!(begin(&mut document).is_none() && document.duplicate(1).is_none());
    document.delete(1);
    assert_eq!(begin(&mut document), Some(10_001));
    assert!(begin(&mut document).is_none() && !is_malformed(&document.to_json()));

    // There is an end to identifiers as well.
    let saved = marks(1).replace(r#""id":1"#, &format!(r#""id":{}"#, u64::MAX));
    let mut document = MarkDocument::from_json(&saved).unwrap();
    assert!(begin(&mut document).is_none() && document.duplicate(u64::MAX).is_none());
    document.select(Some(u64::MAX));
    assert!(document.selection().is_some() && document.to_json() == saved);
}

#[test]
fn brings_absurd_numbers_within_bounds() {
    let shapes = [
        (MarkTool::Arrow, r##""points":[[#,#],[#,0]]"##),
        (MarkTool::Arrow, r##""points":[[#,0],[5,5],[0,#]]"##),
        (MarkTool::Rectangle, r##""area":{"x":#,"y":#,"width":#,"height":#}"##),
        (MarkTool::Ellipse, r##""area":{"x":0,"y":#,"width":-9,"height":#}"##),
        (MarkTool::Pen, r##""points":[[#,#],[0,0],[0,#],[#,#]]"##),
        (MarkTool::Highlighter, r##""points":[[#,#],[#,#]]"##),
        (MarkTool::Text, r##""area":{"x":#,"y":#,"width":#,"height":#},"text":"Hello""##),
        (MarkTool::Counter, r##""points":[[#,#]]"##),
        (MarkTool::Redaction, r##""area":{"x":#,"y":0,"width":0,"height":#},"seed":7"##),
        (MarkTool::Spotlight, r##""area":{"x":#,"y":#,"width":#,"height":#}"##),
        (MarkTool::Magnifier, r##""points":[[#,#],[0,#]]"##),
        (MarkTool::Stamp, r##""points":[[#,#]]"##),
    ];
    for number in ["1e308", "-1e308", "5e-324", "-0.0", "123456789"] {
        for (tool, shape) in shapes {
            let mut saved = file(tool, shape).replace('#', number);
            for name in ["width", "size", "corner_radius", "strength", "zoom"] {
                let style = serde_json::to_value(mark_style(tool)).unwrap();
                let (old, new) = (format!(r#""{name}":{}"#, style[name]), format!(r#""{name}":{number}"#));
                saved = saved.replacen(&old, &new, 1);
            }
            let mut document = MarkDocument::from_json(&saved).unwrap();
            document.select(Some(1));
            assert_finite(&mut document);
            pull(&mut document, MarkPart::Body, point(0.0, 0.0), point(5.0, -5.0), FREE);
            pull(&mut document, MarkPart::Handle { index: 0 }, point(0.0, 0.0), point(5.0, -5.0), FREE);
            document.hit(point(5.0, 5.0), 9.0);
            document.duplicate(1);
            assert_finite(&mut document);
            assert!(!is_malformed(&document.to_json()), "{tool:?} {number}");
        }
    }
}

#[test]
fn what_people_write_stays_out_of_logs() {
    let mut document = MarkDocument::for_picture(400.0, 250.0);
    draw(&mut document, MarkTool::Text, point(50.0, 50.0), point(50.0, 50.0));
    let log = format!("{document:?} {:?}", MarkDocument::from_json("Hello").unwrap_err());
    assert!(log.contains("400") && !log.contains("Hello"), "{log}");
}
