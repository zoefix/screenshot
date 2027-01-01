//! Small pictures of a movie, for the bar with which people cut it.

use std::path::Path;

use screenshot_media::Graphics;

use super::pictures::Pictures;
use super::shelf::Picture;
use super::stage::{Copier, Stage};
use crate::footage::Footage;
use crate::service::Wish;
use crate::shape::Area;
use crate::strip::{Search, Size, Strip};
use crate::trouble::Trouble;

/// `size` is how many pictures there are going to be, and how large each of them is.
pub fn strip(
    source: &Path,
    footage: &Footage,
    size: Size,
    graphics: &Graphics,
    wish: &Wish<'_>,
) -> Result<Strip, Trouble> {
    let (count, width, height) = size;
    let mut pictures = Pictures::open(source, Area::whole(footage.size), graphics)?;
    let (stage, copier) = (Stage::plain(graphics, (width, height))?, Copier::new(graphics, (width, height))?);
    let search = Search::new(count, footage.length);
    let (mut pixels, mut one) = (Vec::new(), Vec::new());
    let mut last: Option<(Picture, i64)> = None;
    // It has come already, but it is to be seen only later.
    let mut ahead: Option<(Picture, i64)> = None;
    for index in 0..count {
        wish.check()?;
        let place = search.place(index);
        let mut before = None;
        if search.leaps(index, last.as_ref().map(|(_, time)| *time)) {
            pictures.seek(place)?;
            (before, ahead) = (last.take(), None);
        }
        while last.as_ref().is_none_or(|(_, time)| !search.takes(index, *time)) {
            let next = if ahead.is_some() { ahead.take() } else { pictures.next()? };
            let Some(next) = next else { break };
            if next.1 > place && last.is_some() {
                ahead = Some(next);
                break;
            }
            last = Some(next);
        }
        last = last.or(before);
        let Some((picture, _)) = &last else { return Err(Trouble::new("there are no pictures in the movie")) };
        copier.read(stage.draw(&picture.texture)?, &mut one)?;
        pixels.extend_from_slice(&one);
    }
    Ok(Strip { size, pixels })
}
