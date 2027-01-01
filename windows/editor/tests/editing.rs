//! Works on a capture as somebody would, without a window. With `EDITOR_PICTURES` set to a folder, what would be on the
//! screen is written there.

#![cfg(windows)]

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};
use std::{env, fs, process};

use screenshot_codec::{PngOptions, encode_png};
use screenshot_editor::{Editing, Request, State};
use screenshot_image::Image;
use screenshot_store::{History, HistoryEntry};
use serde_json::{Value, json};

const WIDTH: usize = 900;
const HEIGHT: usize = 560;
const ID: &str = "0A1B2C3D-0000-4000-8000-000000000001";

fn png(pixels: &[u8], width: usize, height: usize) -> Vec<u8> {
    let image = Image::new(pixels, width, height, width * 4).unwrap();
    encode_png(&image, None, &PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 3 }).unwrap()
}

/// Something like a page with text.
fn page() -> Vec<u8> {
    let pixel = |index: usize| {
        let (x, y) = (index % WIDTH, index / WIDTH);
        let is_ink = (60..700).contains(&x) && y / 20 % 2 == 1 && (x / 6 * 37 + y / 20 * 11) % 7 < 5 && y % 20 < 11;
        if is_ink { [70, 52, 48, 255] } else { [252, 250 - (y * 30 / HEIGHT) as u8, 246, 255] }
    };
    (0..WIDTH * HEIGHT).flat_map(pixel).collect()
}

struct Desk {
    editing: Editing,
    pictures: Option<PathBuf>,
}

impl Desk {
    fn ask(&mut self, request: Value) -> State {
        let state = self.editing.answer(serde_json::from_value::<Request>(request).unwrap());
        self.editing.draw().unwrap();
        state
    }

    /// From one place of the image to another, as shares of it.
    fn drag(&mut self, state: &State, [left, top, right, bottom]: [f64; 4]) -> State {
        let at = |x: f64, y: f64| {
            let content = state.content;
            (content.x + content.width * x, content.y + content.height * y)
        };
        let ((x, y), (to_x, to_y)) = (at(left, top), at(right, bottom));
        self.ask(json!({ "call": "press", "x": x, "y": y, "clicks": 1 }));
        for step in 1..=8 {
            let share = f64::from(step) / 8.0;
            let (x, y) = (x + (to_x - x) * share, y + (to_y - y) * share);
            self.ask(json!({ "call": "drag", "x": x, "y": y, "keepsShape": false, "isCentered": false }));
        }
        self.ask(json!({ "call": "release" }))
    }

    fn keep(&mut self, name: &str) {
        let Some(folder) = &self.pictures else { return };
        // The buffer that is shown next still has what was shown two pictures ago.
        self.editing.draw().unwrap();
        self.editing.draw().unwrap();
        let shot = self.editing.canvas.read().unwrap();
        let mut pixels = shot.pixels;
        for pixel in pixels.chunks_exact_mut(4) {
            let rest = 255 - u16::from(pixel[3]);
            for part in &mut pixel[..3] {
                *part += (rest * 238 / 255) as u8;
            }
            pixel[3] = 255;
        }
        let file = folder.join(format!("{name}.png"));
        fs::write(file, png(&pixels, shot.width as usize, shot.height as usize)).unwrap();
    }
}

#[test]
fn everything_that_is_done_is_kept() {
    let folder = env::temp_dir().join(format!("screenshot-editor-{}", process::id()));
    let history = History::new(&folder);
    let entry = HistoryEntry {
        id: ID.into(),
        date: SystemTime::now(),
        kind: "selection".into(),
        app_name: Some("Aurora".into()),
        apps: Some(Vec::new()),
        width: WIDTH as u32,
        height: HEIGHT as u32,
        scale: 1.5,
        is_shaped: false,
        style: "transparent".into(),
        has_marks: false,
        text: None,
        is_temporary: false,
    };
    history.add(&entry, &png(&page(), WIDTH, HEIGHT), None, None).unwrap();

    let pictures = env::var_os("EDITOR_PICTURES").map(PathBuf::from);
    let open = || {
        let mut editing = Editing::open(&folder, ID, "").expect("the capture opens");
        editing.canvas.attach((1800, 1200), 1.5).unwrap();
        Desk { editing, pictures: pictures.clone() }
    };
    let look = |style: &str| {
        let backdrops = folder.join("Backdrops");
        json!({ "call": "look", "settings": {}, "style": style, "backdrops": backdrops, "wallpaper": null })
    };
    let mut desk = open();
    let state = desk.ask(look("transparent"));
    assert_eq!((state.width, state.height, state.is_fitted), (900, 560, true));
    assert!(!state.can_undo && state.tool.is_none() && state.options.is_empty());
    desk.keep("1 transparent");

    for (tool, way) in [
        ("rectangle", [0.06, 0.08, 0.30, 0.34]),
        ("arrow", [0.60, 0.40, 0.44, 0.24]),
        ("highlighter", [0.08, 0.55, 0.40, 0.55]),
        ("redaction", [0.50, 0.50, 0.72, 0.68]),
        ("magnifier", [0.86, 0.30, 0.90, 0.36]),
    ] {
        let state = desk.ask(json!({ "call": "tool", "tool": tool }));
        assert_eq!(state.tool, Some(tool));
        assert!(!state.options.is_empty(), "{tool}");
        desk.drag(&state, way);
    }
    let start = Instant::now();
    let state = desk.ask(json!({ "call": "state" }));
    println!("one picture takes {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    assert!(state.can_undo && state.has_selection);
    desk.keep("2 marks");

    let state = desk.ask(json!({ "call": "tool", "tool": "text" }));
    let state = desk.drag(&state, [0.10, 0.80, 0.10, 0.80]);
    let typing = state.typing.expect("a new text wants letters");
    assert_eq!(typing.text, "");
    let wider = desk.ask(json!({ "call": "type", "text": "Hello\r\nWorld" })).typing.unwrap();
    assert!(wider.place.width > typing.place.width && wider.place.height > typing.place.height);
    let state = desk.ask(json!({ "call": "end-typing", "text": "Hello\r\nWorld" }));
    assert!(state.typing.is_none() && state.has_selection);
    desk.ask(json!({ "call": "choose", "option": "color", "choice": "blue" }));
    assert_eq!(desk.ask(look("backdrop")).color, Some(0x0A_84FF));
    desk.keep("3 backdrop");

    desk.ask(json!({ "call": "begin-crop" }));
    let state = desk.ask(json!({ "call": "ratio", "ratio": "square" }));
    assert_eq!(state.crop.map(|crop| (crop.width, crop.height)), Some((560, 560)));
    desk.keep("4 cropping");
    let state = desk.ask(json!({ "call": "end-crop", "applies": true }));
    assert_eq!((state.width, state.height), (560, 560));
    let state = desk.ask(json!({ "call": "rotate" }));
    assert_eq!((state.width, state.height), (560, 560));
    let middle = (state.content.x + 50.0, state.content.y + 50.0);
    let state = desk.ask(json!({ "call": "zoom", "zoom": 3.0, "x": middle.0, "y": middle.1, "isSettled": true }));
    assert!(!state.is_fitted && state.zoom == 3.0 && state.extent.0 > 1200.0);
    desk.keep("5 turned, and very close");

    // Somebody has found something private, and the picture to cover it in was cropped and turned.
    let places = json!([
        { "x": 20.0, "y": 30.0, "width": 90.0, "height": 24.0 }, { "x": 20.0, "y": 90.0, "width": 60.0, "height": 24.0 }
    ]);
    let (version, state) = (state.version, desk.ask(json!({ "call": "cover", "places": places })));
    assert_eq!((state.covered, state.version), (Some(2), version + 1));
    desk.ask(json!({ "call": "undo" }));
    let state = desk.ask(json!({ "call": "redo" }));
    assert_eq!((state.covered, state.version), (None, version + 3));
    assert_eq!(desk.ask(look("transparent")).version, version + 3, "the look does not count");
    desk.ask(look("backdrop"));
    desk.keep("5b covered");

    assert!(desk.editing.saver().finish());
    drop(desk);
    let kept = history.entry(ID).unwrap();
    assert!(kept.has_marks && kept.style == "backdrop");
    assert!(history.preview(ID).is_some());

    let mut desk = open();
    let state = desk.ask(look("backdrop"));
    assert_eq!((state.width, state.height, state.can_undo), (560, 560, false));
    desk.keep("6 opened again");
    drop(desk);
    // Nobody has the file of the picture open any more.
    std::thread::sleep(Duration::from_millis(50));
    // The marks may cover something, so the picture does not open without them.
    fs::write(folder.join(ID).join("marks.json"), "{").unwrap();
    assert!(Editing::open(&folder, ID, "").is_none());
    fs::remove_dir_all(&folder).unwrap();
}
