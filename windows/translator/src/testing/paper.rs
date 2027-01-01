//! Stands in for whoever writes translations into a picture. Nothing here looks at any pixels.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use screenshot_reading::{Area, Picture, Problem};
use screenshot_translation::{Atlas, Draft, GoOn, Layout, Lettered, Letterer, Scribe, TranslationPage};

/// Every block has room for so many letters. Where there is no room at all, nothing can be written.
#[derive(Clone)]
pub struct Paper {
    rooms: BTreeMap<u32, u32>,
    /// For all others.
    usual: u32,
    /// Which blocks somebody wanted to write.
    wanted: Arc<Mutex<Vec<Option<Vec<u32>>>>>,
}

impl Default for Paper {
    fn default() -> Self {
        Self { rooms: BTreeMap::new(), usual: 99, wanted: Arc::default() }
    }
}

impl Paper {
    /// All others have no room.
    pub fn with<const N: usize>(rooms: [(u32, u32); N]) -> Self {
        Self { rooms: rooms.into(), usual: 0, wanted: Arc::default() }
    }

    pub fn room(mut self, id: u32, letters: u32) -> Self {
        self.rooms.insert(id, letters);
        self
    }

    pub fn wanted(&self) -> Vec<Option<Vec<u32>>> {
        self.wanted.lock().unwrap().clone()
    }

    pub fn scribe(&self) -> Box<dyn Scribe> {
        Box::new(self.clone())
    }
}

impl Letterer for Paper {
    fn measure(
        &self,
        _: &Picture,
        _: &TranslationPage,
        wanted: Option<&[u32]>,
        go_on: GoOn<'_>,
    ) -> Result<Box<dyn Layout>, Problem> {
        go_on()?;
        self.wanted.lock().unwrap().push(wanted.map(<[u32]>::to_vec));
        Ok(Box::new(self.clone()))
    }
}

impl Layout for Paper {
    fn capacity(&self, id: u32) -> u32 {
        self.rooms.get(&id).copied().unwrap_or(self.usual)
    }

    fn erase(&self, _: &Picture, go_on: GoOn<'_>) -> Result<Box<dyn Scribe>, Problem> {
        go_on()?;
        Ok(self.scribe())
    }
}

impl Scribe for Paper {
    fn set(&mut self, texts: &[(u32, &str)]) -> Vec<Draft> {
        let draft = |&(id, text): &(u32, &str)| {
            let room = self.capacity(id);
            let is_truncated = room > 0 && text.chars().count() > room as usize;
            Draft { id, is_truncated, has_place: room > 0 }
        };
        texts.iter().map(draft).collect()
    }

    /// Each picture has a single pixel.
    fn draw(&mut self, ids: &[u32]) -> Vec<Atlas> {
        let pixel = |x: usize, y: u32| Area { x: x as f32, y: y as f32, width: 1.0, height: 1.0 };
        let blocks = ids.iter().enumerate();
        let blocks = blocks.map(|(index, &id)| Lettered { id, area: pixel(0, id), place: pixel(index, 0) }).collect();
        vec![Atlas { width: ids.len() as u32, height: 1, pixels: vec![u8::MAX; ids.len() * 4], blocks }]
    }
}
