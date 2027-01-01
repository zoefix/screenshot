//! Puts everything together that reads a picture.

use std::fs;
use std::path::Path;
use std::thread;

use screenshot_reading::reader::{self, Waiting};
use screenshot_reading::{Picture, Problem, Reading, Urgency};
use screenshot_translation::GoOn;

use crate::codes;
use crate::finding::Finder;
use crate::lines::Reader;
use crate::net::Net;
use crate::pixels::Pixels;
use crate::system::give_way;
use crate::trouble::Trouble;

/// Of the list of letters, in bytes.
const LONGEST_LIST: u64 = 1 << 20;

/// The open models of PaddleOCR. One finds the lines in a picture, and the other one reads each of them.
pub struct Engine {
    finder: Finder,
    reader: Reader,
}

impl Engine {
    /// From the folder that `windows/scripts/models.py` fills.
    pub fn open(folder: &Path) -> Result<Self, Trouble> {
        let list = folder.join("letters.txt");
        let size = fs::metadata(&list).map_err(Trouble::during("the list of letters"))?.len();
        if size > LONGEST_LIST {
            return Err(Trouble::Failed("the list of letters is too long".into()));
        }
        let letters = fs::read_to_string(&list).map_err(Trouble::during("the list of letters"))?;
        let (finding, reading) = (Net::open(&folder.join("find.onnx"))?, Net::open(&folder.join("read.onnx"))?);
        Ok(Self { finder: Finder::new(finding), reader: Reader::new(reading, &letters) })
    }

    /// Everything that is written in a picture. `go_on` ends it early.
    pub fn find(&self, picture: &Picture, go_on: GoOn<'_>) -> Result<Reading, Trouble> {
        let (width, height, scale) = (picture.width(), picture.height(), picture.scale());
        let picture = Pixels::from(picture);
        let (lines, codes) = thread::scope(|scope| {
            let codes = scope.spawn(|| codes::find(&picture, go_on));
            let areas = self.finder.lines(&picture, go_on);
            let lines = areas.and_then(|areas| self.reader.read(&picture, &areas, go_on));
            // The text is worth more than the codes, and whatever is wrong with them must not take it away.
            (lines, codes.join().ok().and_then(Result::ok).unwrap_or_default())
        });
        let lines = codes::without_codes(lines?, &codes);
        Ok(Reading { width, height, scale, lines, codes })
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
