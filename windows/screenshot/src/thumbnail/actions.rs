//! Everything that can be done with a thumbnail: what its menu has, which keys do the same while it has the keyboard,
//! and what an aid finds.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_BACK, VK_C, VK_DELETE, VK_E, VK_ESCAPE, VK_O, VK_P, VK_RETURN, VK_S, VK_SPACE, VK_T, VK_W,
};

use super::Action;
use super::layout::Content;
use crate::texts::{self, Text};

const IMAGE: &[Option<(Action, Text)>] = &[
    Some((Action::Copy, texts::COPY)),
    Some((Action::Read, texts::SELECTION_READ)),
    Some((Action::Translate, texts::SELECTION_TRANSLATE)),
    Some((Action::Save, texts::SAVE)),
    None,
    Some((Action::Pin, texts::SELECTION_PIN)),
    Some((Action::Edit, texts::THUMBNAIL_EDIT)),
    None,
    Some((Action::Share, texts::SHARE)),
    Some((Action::Open, texts::OPEN)),
    Some((Action::Reveal, texts::REVEAL)),
    None,
    Some((Action::Close, texts::CLOSE)),
];
const MOVIE: &[Option<(Action, Text)>] = &[
    Some((Action::Copy, texts::COPY)),
    Some((Action::Trim, texts::THUMBNAIL_TRIM)),
    Some((Action::Share, texts::SHARE)),
    None,
    Some((Action::Open, texts::OPEN)),
    Some((Action::Reveal, texts::REVEAL)),
    None,
    Some((Action::Delete, texts::HISTORY_DELETE)),
    Some((Action::Close, texts::CLOSE)),
];
const UNFINISHED: &[Option<(Action, Text)>] = &[Some((Action::Close, texts::CLOSE))];

/// In the order of the menu, where None is a line between two groups. Without a capture there is nothing that the
/// editor could open.
pub fn entries(content: Content) -> impl Iterator<Item = Option<(Action, Text)>> {
    let (entries, has_capture) = match content {
        Content::Image { has_capture } => (IMAGE, has_capture),
        Content::Movie => (MOVIE, false),
        Content::Unfinished => (UNFINISHED, false),
    };
    let is_possible =
        move |entry: &Option<(Action, Text)>| has_capture || entry.is_none_or(|(action, _)| action != Action::Edit);
    entries.iter().copied().filter(is_possible)
}

/// The key that does the same, as it is written in menus.
pub fn key(action: Action) -> &'static str {
    match action {
        Action::Copy => "C",
        Action::Read => "O",
        Action::Translate => "T",
        Action::Save => "S",
        Action::Pin => "P",
        Action::Edit | Action::Trim => "E",
        Action::Open => texts::KEY_SPACE.get(),
        Action::Close => "Esc",
        Action::Share | Action::Reveal | Action::Delete => "",
    }
}

fn has(content: Content, action: Action) -> bool {
    entries(content).flatten().any(|(known, _)| known == action)
}

/// What most people want to do with it: change it where that is possible, and otherwise look at it.
pub fn main(content: Content) -> Option<Action> {
    [Action::Edit, Action::Trim, Action::Open].into_iter().find(|action| has(content, *action))
}

/// What a key does. Nothing that deletes a file has one.
pub fn for_key(key: VIRTUAL_KEY, is_control: bool, content: Content) -> Option<Action> {
    let action = match key {
        VK_RETURN => return main(content),
        VK_ESCAPE | VK_BACK | VK_DELETE => Action::Close,
        VK_W if is_control => Action::Close,
        VK_SPACE => Action::Open,
        VK_C => Action::Copy,
        VK_E if content == Content::Movie => Action::Trim,
        VK_E => Action::Edit,
        VK_O => Action::Read,
        VK_P => Action::Pin,
        VK_S => Action::Save,
        VK_T => Action::Translate,
        _ => return None,
    };
    has(content, action).then_some(action)
}

#[cfg(test)]
mod tests {
    use super::*;

    const IMAGE: Content = Content::Image { has_capture: true };
    const LOOSE: Content = Content::Image { has_capture: false };

    #[test]
    fn keys_do_what_is_in_the_menu() {
        for (key, action) in [(VK_C, Action::Copy), (VK_S, Action::Save), (VK_P, Action::Pin), (VK_O, Action::Read)] {
            assert_eq!(for_key(key, false, IMAGE), Some(action));
        }
        assert_eq!(
            (for_key(VK_RETURN, false, IMAGE), for_key(VK_RETURN, false, LOOSE)),
            (Some(Action::Edit), Some(Action::Open))
        );
        assert_eq!((for_key(VK_E, false, LOOSE), for_key(VK_W, false, IMAGE)), (None, None));
        assert_eq!(for_key(VK_W, true, IMAGE), Some(Action::Close));
    }

    #[test]
    fn a_movie_has_its_own() {
        assert_eq!(for_key(VK_RETURN, false, Content::Movie), Some(Action::Trim));
        assert_eq!(for_key(VK_S, false, Content::Movie), None, "it is in the folder of the user already");
        assert_eq!(for_key(VK_DELETE, false, Content::Movie), Some(Action::Close), "the file stays");
        assert_eq!(for_key(VK_RETURN, false, Content::Unfinished), None);
        assert_eq!(for_key(VK_ESCAPE, false, Content::Unfinished), Some(Action::Close));
    }

    #[test]
    fn every_key_in_the_menu_works() {
        let letter = |key: &str| VIRTUAL_KEY(key.bytes().next().map_or(0, u16::from));
        for content in [IMAGE, LOOSE, Content::Movie, Content::Unfinished] {
            for (action, _) in entries(content).flatten().filter(|(action, _)| key(*action).len() == 1) {
                assert_eq!(for_key(letter(key(action)), false, content), Some(action), "{content:?}");
            }
        }
    }
}
