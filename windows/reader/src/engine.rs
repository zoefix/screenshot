//! Puts everything together that reads a picture.

use std::path::Path;
use std::thread;

use screenshot_reading::reader::{self, Waiting};
use screenshot_reading::{Line, Picture, Problem, Reading, Urgency};
use screenshot_translation::GoOn;

use crate::codes;
use crate::finding::Finder;
use crate::lines::{Korean, Reader};
use crate::net::Net;
use crate::pixels::Pixels;
use crate::system::give_way;
use crate::trouble::Trouble;

/// The open models of PaddleOCR. One finds the lines in a picture, and the others read each of them.
pub struct Engine {
    finder: Finder,
    reader: Reader,
    korean: Korean,
}

impl Engine {
    /// From the folder that `windows/scripts/models.py` fills.
    pub fn open(folder: &Path) -> Result<Self, Trouble> {
        let finder = Finder::new(Net::open(&folder.join("find.onnx"))?);
        let reader = Reader::open(folder, "read.onnx", "letters.txt")?;
        Ok(Self { finder, reader, korean: Korean::new(folder) })
    }

    /// Everything that is written in a picture. `go_on` ends it early.
    pub fn find(&self, picture: &Picture, go_on: GoOn<'_>) -> Result<Reading, Trouble> {
        let (width, height, scale) = (picture.width(), picture.height(), picture.scale());
        let picture = Pixels::from(picture);
        let (lines, codes) = thread::scope(|scope| {
            let codes = scope.spawn(|| codes::find(&picture, go_on));
            let lines = self.lines(&picture, go_on);
            // The text is worth more than the codes, and whatever is wrong with them must not take it away.
            (lines, codes.join().ok().and_then(Result::ok).unwrap_or_default())
        });
        let lines = codes::without_codes(lines?, &codes);
        Ok(Reading { width, height, scale, lines, codes })
    }
}

impl Engine {
    fn lines(&self, picture: &Pixels<'_>, go_on: GoOn<'_>) -> Result<Vec<Line>, Trouble> {
        let areas = self.finder.lines(picture, go_on)?;
        let mut lines = self.reader.read(picture, &areas, go_on)?;
        self.korean.correct(picture, &areas, &mut lines, go_on)?;
        Ok(lines.into_iter().flatten().collect())
    }
}

impl reader::Engine for Engine {
    fn read(&mut self, picture: Picture, urgency: Urgency, waiting: &Waiting<'_>) -> Result<Reading, Problem> {
        give_way(urgency);
        self.find(&picture, &|| waiting.check()).map_err(|trouble| {
            if trouble != Trouble::Stopped {
                eprintln!("{trouble}");
            }
            trouble.into()
        })
    }
}
