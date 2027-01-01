//! Everything that somebody gets to hear.

use std::collections::BTreeMap;
use std::sync::Mutex;

use screenshot_translation::{Answer, LetteredBlock};

#[derive(Default)]
pub struct Notes(Mutex<Vec<(Answer, Vec<u8>)>>);

impl Notes {
    pub fn say(&self) -> impl Fn(&Answer, &[u8]) + Sync {
        move |answer: &Answer, pixels: &[u8]| self.0.lock().unwrap().push((answer.clone(), pixels.to_vec()))
    }

    /// Without those that only say that the work goes on.
    pub fn news(&self) -> Vec<Answer> {
        self.answers().into_iter().filter(|answer| !matches!(answer, Answer::Busy { .. })).collect()
    }

    pub fn answers(&self) -> Vec<Answer> {
        self.0.lock().unwrap().iter().map(|(answer, _)| answer.clone()).collect()
    }

    /// The blocks that came together.
    pub fn lettered(&self) -> Vec<Vec<LetteredBlock>> {
        let blocks = |answer: Answer| if let Answer::Lettered { blocks, .. } = answer { Some(blocks) } else { None };
        self.answers().into_iter().filter_map(blocks).collect()
    }

    /// The last words for each block, in the order of their numbers.
    pub fn texts(&self) -> Vec<(u32, String)> {
        let all = self.lettered().into_iter().flatten().map(|block| (block.id, block.text));
        all.collect::<BTreeMap<_, _>>().into_iter().collect()
    }
}
