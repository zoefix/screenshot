//! What the window asks for, and what it gets to know: JSON, so that both sides can change without the other one breaking.

use std::path::PathBuf;

use screenshot_marks::{Choice, Controller, Name, Shown, key, options};
use screenshot_model::{MarkAlignment, MarkArea};
use screenshot_settings::OutputStyle;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::crop::Ratio;
use crate::layout::Spot;

/// Places are lengths of the window, from the top left corner of the canvas.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "call", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Request {
    /// Only the state. Tries once more to write what could not be written.
    State,
    /// The values of all settings, and where pictures for the backdrop are. Comes first, and again when something changes.
    Look {
        settings: Map<String, Value>,
        style: OutputStyle,
        backdrops: PathBuf,
        wallpaper: Option<PathBuf>,
    },
    /// The color that the user has chosen for everything that is active, as `0xRRGGBB`.
    Accent {
        color: u32,
    },
    /// Without a zoom the whole image is shown.
    View {
        zoom: Option<f64>,
        x: f64,
        y: f64,
    },
    /// What lies at a place stays there. More of the same follows as long as it is not settled.
    Zoom {
        zoom: f64,
        x: f64,
        y: f64,
        is_settled: bool,
    },
    Press {
        x: f64,
        y: f64,
        clicks: u32,
    },
    Drag {
        x: f64,
        y: f64,
        keeps_shape: bool,
        is_centered: bool,
    },
    Release,
    /// What the pointer should look like there.
    Point {
        x: f64,
        y: f64,
    },
    /// Covers places that somebody else has found, in the way the user covers things, and all of them in one step. They are
    /// in pixels of the finished picture, which is turned and cropped already.
    Cover {
        places: Vec<MarkArea>,
    },
    /// The same tool once more puts it away.
    Tool {
        tool: String,
    },
    /// One of the choices that the state has named.
    Choose {
        option: String,
        choice: String,
    },
    Color {
        color: u32,
    },
    /// Takes the color of the image at a place.
    Pick {
        x: f64,
        y: f64,
    },
    Undo,
    Redo,
    Delete,
    Duplicate,
    Deselect,
    /// In pixels of the image.
    Move {
        dx: f64,
        dy: f64,
    },
    Resize {
        dx: f64,
        dy: f64,
    },
    Walk {
        is_forward: bool,
    },
    Place,
    /// The letters of the text that is being typed, which something above the canvas shows.
    Type {
        text: String,
    },
    EndTyping {
        text: String,
    },
    Rotate,
    Flip,
    BeginCrop,
    Ratio {
        ratio: Ratio,
    },
    ResetCrop,
    EndCrop {
        applies: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// The one that was chosen.
    pub tool: Option<&'static str>,
    /// The one whose options are on offer, which is that of a mark when one is selected.
    pub styled_tool: Option<&'static str>,
    pub color: Option<u32>,
    pub options: Vec<OptionState>,
    pub has_selection: bool,
    /// The number of the mark that is selected.
    pub selection: Option<u64>,
    pub can_undo: bool,
    pub can_redo: bool,
    pub crop: Option<CropState>,
    /// The size of what is left, in pixels of the image.
    pub width: u32,
    pub height: u32,
    pub zoom: f64,
    pub is_fitted: bool,
    /// How much there is to scroll, and where it is now.
    pub extent: (f64, f64),
    pub offset: (f64, f64),
    pub content: Spot,
    pub typing: Option<TypingState>,
    pub pointer: Option<&'static str>,
    /// Goes up whenever something else is in the image: with every change of the marks, and when it is turned or cropped.
    /// The look around it does not count.
    pub version: u64,
    /// How many places were covered, if that was asked for.
    pub covered: Option<usize>,
    /// What was done last has not been kept, because the disk is full or something else was in the way.
    pub is_unsaved: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OptionState {
    pub id: &'static str,
    pub choices: Vec<ChoiceState>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceState {
    pub id: String,
    /// The key of its name, and what goes into the place in that text.
    pub name: Option<String>,
    pub amount: Option<String>,
    /// One of these is there.
    pub symbol: Option<&'static str>,
    pub dot: Option<f32>,
    pub color: Option<u32>,
    pub text: Option<String>,
    pub is_chosen: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CropState {
    pub ratio: Ratio,
    pub width: u32,
    pub height: u32,
}

/// Where the text goes, and how it is written.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TypingState {
    pub id: u64,
    pub text: String,
    pub place: Spot,
    pub size: f64,
    pub color: u32,
    pub alignment: &'static str,
}

impl ChoiceState {
    fn new(choice: &Choice, is_chosen: bool) -> Self {
        let (name, amount) = match &choice.name {
            Name::Key(key) => (Some(key.clone()), None),
            Name::Amount(key, amount) => (Some(key.clone()), Some(amount.clone())),
            Name::Plain(_) => (None, None),
        };
        let mut state =
            Self { id: choice.id.clone(), name, amount, symbol: None, dot: None, color: None, text: None, is_chosen };
        match &choice.shown {
            Shown::Symbol(symbol) => state.symbol = Some(symbol),
            Shown::Dot(width) => state.dot = Some(*width),
            Shown::Color(color) => state.color = Some(*color),
            Shown::Text(text) => state.text = Some(text.clone()),
        }
        state
    }
}

/// What can be chosen for the tool or the mark that is selected.
pub(crate) fn options_of(controller: &Controller) -> Vec<OptionState> {
    let Some((tool, style)) = controller.styled_tool().zip(controller.style()) else { return Vec::new() };
    options(tool, &style)
        .iter()
        .map(|option| OptionState {
            id: option.id,
            choices: option.choices.iter().map(|one| ChoiceState::new(one, one.is_chosen(&style))).collect(),
        })
        .collect()
}

pub(crate) fn name_of(tool: screenshot_model::MarkTool) -> &'static str {
    key(tool)
}

pub(crate) fn alignment_of(alignment: MarkAlignment) -> &'static str {
    match alignment {
        MarkAlignment::Leading => "leading",
        MarkAlignment::Center => "center",
        MarkAlignment::Trailing => "trailing",
    }
}

#[cfg(test)]
mod tests {
    use screenshot_marks::Styles;
    use screenshot_model::{MarkDocument, MarkTool};
    use serde_json::json;

    use super::*;

    #[test]
    fn requests_are_written_like_this() {
        let read = |value: Value| serde_json::from_value::<Request>(value).unwrap();
        assert_eq!(
            read(json!({ "call": "press", "x": 1.5, "y": 2, "clicks": 1 })),
            Request::Press { x: 1.5, y: 2.0, clicks: 1 }
        );
        assert_eq!(read(json!({ "call": "begin-crop" })), Request::BeginCrop);
        let drag = json!({ "call": "drag", "x": 0, "y": 0, "keepsShape": true, "isCentered": false });
        assert_eq!(read(drag), Request::Drag { x: 0.0, y: 0.0, keeps_shape: true, is_centered: false });
        assert_eq!(read(json!({ "call": "ratio", "ratio": "four-three" })), Request::Ratio { ratio: Ratio::FourThree });
        let places = json!([{ "x": 1, "y": 2, "width": 3, "height": 4 }]);
        let place = MarkArea { x: 1.0, y: 2.0, width: 3.0, height: 4.0 };
        assert_eq!(read(json!({ "call": "cover", "places": places })), Request::Cover { places: vec![place] });
        assert!(serde_json::from_value::<Request>(json!({ "call": "format-the-disk" })).is_err());
    }

    #[test]
    fn says_what_can_be_chosen() {
        let mut controller = Controller::new(MarkDocument::new(), Styles::default());
        assert!(options_of(&controller).is_empty());
        controller.choose(Some(MarkTool::Pen));
        let options = options_of(&controller);
        assert_eq!(options.iter().map(|option| option.id).collect::<Vec<_>>(), ["width", "color"]);
        let red = &options[1].choices[0];
        assert_eq!((red.color, red.is_chosen, red.name.as_deref()), (Some(0xFF_453A), true, Some("marks.color.red")));
        assert_eq!(options[0].choices[1].amount.as_deref(), Some("2"));
    }
}
