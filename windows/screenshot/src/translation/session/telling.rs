//! A translation for those who cannot see it: every block with its words, and the original of it.

use screenshot_access::{Deed, Item, Role, Scene};
use screenshot_translation::PageBlock;
use windows::core::Result;

use super::{Around, Session};
use crate::access::{kind_of, number, place};
use crate::geometry::{Area, Point};
use crate::texts;
use crate::translation::card::BlockCard;
use crate::translation::status::Status;

const PICTURE: u8 = 1;
const BLOCK: u8 = 2;

/// How it is going, in words. What else there is to know about it comes only in the end.
pub fn words_about(status: Status) -> String {
    let detail = status.detail().filter(|_| !status.is_busy()).map(str::to_owned);
    [status.text()].into_iter().chain(detail).collect::<Vec<_>>().join(" ")
}

impl Session {
    /// Tells whoever listens what is in all of its windows.
    pub fn describe(&self) {
        self.stage.tell(|| self.scene());
        self.bar.describe();
        self.card.iter().for_each(BlockCard::describe);
    }

    fn scene(&self) -> Scene {
        let at = |area: Area| place(area, Point::default());
        let whole = self.pair.map_or(self.place, |pair| pair.translation);
        // How it is going is said as soon as it changes.
        let picture = Item::new(number(PICTURE, 0), Role::Group, texts::TRANSLATE_NAME.get(), at(whole));
        let picture = picture.with_value(self.work.status().text()).quiet();
        let block = |block: &PageBlock| {
            let (words, spot) = (self.work.words_for(block), self.area_of(block.id).unwrap_or(whole));
            let item = Item::new(number(BLOCK, block.id as usize), Role::Button, words, at(spot));
            if words == block.text { item } else { item.with_help(block.text.as_str()) }
        };
        let items = [picture].into_iter().chain(self.work.blocks().iter().map(block)).collect();
        let block = self.focused.filter(|_| self.is_walking);
        let focus = block.map_or(number(PICTURE, 0), |id| number(BLOCK, id as usize));
        Scene::new(items, self.stage.has_keyboard().then_some(focus))
    }

    /// Opens a block like a click, or goes there like Tab.
    pub(super) fn answer(&mut self, around: &mut Around<'_>, (number, deed): (u32, Deed)) -> Result<()> {
        let (kind, index) = kind_of(number);
        let block = self.work.blocks().iter().map(|block| block.id).find(|id| kind == BLOCK && *id as usize == index);
        match (deed, block) {
            (Deed::Press, Some(id)) => self.open_card(around.easel, id),
            (Deed::Focus, _) => {
                self.come_forward();
                match block {
                    Some(id) => self.go_to(around.easel, id),
                    None => {
                        self.is_walking = false;
                        self.mark(around.easel)
                    }
                }
            }
            _ => Ok(()),
        }
    }
}
