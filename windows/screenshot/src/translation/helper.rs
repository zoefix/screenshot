//! Who translates whatever this computer cannot do by itself.

use screenshot_reading::is_dense;
use screenshot_translation::{Assistant, ModelService};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Helper {
    /// Somebody with a model, elsewhere or in a program on this computer.
    Service(ModelService),
    /// A program of the user, which asks its own company.
    Assistant(Assistant),
}

impl Helper {
    /// The same in every language. None for a service that only the user knows.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::Service(service) => service.name(),
            Self::Assistant(assistant) => Some(assistant.name()),
        }
    }
}

/// Unlike a name in Latin letters, a word stands between other Chinese characters without spaces.
pub fn joined(text: &str, around: &str) -> String {
    if around.chars().next().is_some_and(is_dense) {
        text.replace(&format!("{around} "), around).replace(&format!(" {around}"), around)
    } else {
        text.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_word_instead_of_a_name_loses_its_spaces() {
        assert_eq!(joined("用 OpenAI 翻譯", "OpenAI"), "用 OpenAI 翻譯");
        assert_eq!(joined("用 模型 翻譯", "模型"), "用模型翻譯");
        assert_eq!(joined("模型 正在忙", "模型"), "模型正在忙");
        assert_eq!(joined("Improved with your model", "your model"), "Improved with your model");
    }

    #[test]
    fn everybody_but_the_service_of_the_user_has_a_name() {
        for service in ModelService::all() {
            let is_known = Helper::Service(service).name().is_some();
            assert_eq!(is_known, service.id() != ModelService::CUSTOM, "{}", service.id());
        }
        assert_eq!(Helper::Assistant(Assistant::Agy).name(), Some("Antigravity"));
    }
}
