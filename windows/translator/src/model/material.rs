//! What a model may get to see.

use screenshot_reading::Area;
use screenshot_translation::{PageBlock, SecretPolicy, TranslationPage};

pub struct Material<'a> {
    /// What is to be translated.
    pub blocks: Vec<&'a PageBlock>,
    /// What has to be covered in the picture.
    pub covered: Vec<Area>,
}

impl<'a> Material<'a> {
    /// `open` are the blocks that somebody has to be asked about. None when there are card numbers or keys and the user
    /// has not agreed yet. Nothing of them leaves this computer either way.
    pub fn new(
        page: &TranslationPage,
        open: &[&'a PageBlock],
        policy: SecretPolicy,
        is_on_this_computer: bool,
    ) -> Option<Self> {
        let secrets = page.secrets.iter().flatten().copied().filter(|_| !is_on_this_computer);
        let mut covered: Vec<Area> = secrets.collect();
        if !covered.is_empty() && policy != SecretPolicy::Cover {
            return None;
        }
        let touches = |area: &Area| covered.iter().any(|secret| secret.shared_with(*area).is_some());
        let is_free = |block: &&&PageBlock| !touches(&block.area) && !block.lines.iter().any(touches);
        let blocks = open.iter().filter(is_free).copied().collect();
        covered.extend(&page.contacts);
        Some(Self { blocks, covered })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{area, block};

    #[test]
    fn card_numbers_stay_here() {
        let (card, contact) = (area(0.0, 90.0, 90.0, 30.0), area(120.0, 0.0, 80.0, 30.0));
        let first = PageBlock { area: area(0.0, 0.0, 200.0, 30.0), ..block(1, "Write to us", "en") };
        let second = PageBlock {
            area: area(100.0, 90.0, 90.0, 30.0),
            lines: vec![area(80.0, 90.0, 110.0, 30.0)],
            ..block(2, "is my card", "en")
        };
        let page = TranslationPage { secrets: vec![vec![card]], contacts: vec![contact], ..TranslationPage::default() };
        let open = [&first, &second];
        let found = |policy, is_here| {
            let material = Material::new(&page, &open, policy, is_here)?;
            Some((material.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), material.covered))
        };
        assert_eq!(found(SecretPolicy::Ask, false), None);
        assert_eq!(found(SecretPolicy::Cover, false), Some((vec![1], vec![card, contact])));
        // Nothing leaves this computer with a model on it, and what it does not have to see it does not see either.
        assert_eq!(found(SecretPolicy::Ask, true), Some((vec![1, 2], vec![contact])));
    }
}
