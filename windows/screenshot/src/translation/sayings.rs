//! What is said about everything that can happen, in the language of the user.

use screenshot_translation::ModelProblem;

use super::command::Mode;
use super::helper::{Helper, joined};
use super::status::{Action, Notice, Status};
use crate::texts::{self, Text};

const CHECK: &str = "\u{E930}";
const COMPUTER: &str = "\u{E977}";
const WARNING: &str = "\u{E7BA}";
const SEARCH: &str = "\u{E721}";
const TICK: &str = "\u{E73E}";
const PERSON: &str = "\u{E77B}";
const CREDIT_CARD: &str = "\u{E8C7}";
const KEY: &str = "\u{E8D7}";
const SHIELD: &str = "\u{EA18}";

impl Helper {
    /// Who does the work: the name of the service or the assistant, or only that it is a model.
    pub fn title(self) -> &'static str {
        self.name().unwrap_or(texts::TRANSLATE_MODEL.get())
    }

    /// Who is to be reached, paid and asked: the same name, or only that it is a service.
    fn company(self) -> &'static str {
        self.name().unwrap_or(texts::TRANSLATE_SERVICE.get())
    }

    /// A text with one of these in it.
    pub fn in_text(self, text: String) -> String {
        if self.name().is_some() { text } else { joined(&joined(&text, self.title()), self.company()) }
    }
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Original => texts::TRANSLATE_ORIGINAL,
            Self::Translation => texts::TRANSLATE_TRANSLATION,
            Self::Both => texts::TRANSLATE_BOTH,
        }
        .get()
    }
}

impl Action {
    pub fn name(self) -> &'static str {
        match self {
            Self::Cover => texts::TRANSLATE_ACTION_COVER,
            Self::Stay => texts::TRANSLATE_ACTION_STAY,
            Self::Settings => texts::TRANSLATE_ACTION_SETTINGS,
            Self::Retry => texts::ACTION_RETRY,
        }
        .get()
    }
}

impl Status {
    pub fn text(self) -> String {
        match self {
            Self::Reading => texts::READ_READING.get().to_owned(),
            Self::Translating => texts::TRANSLATE_BUSY.get().to_owned(),
            Self::Refining(helper) => helper.in_text(texts::TRANSLATE_REFINING.with(helper.title())),
            Self::Waiting(helper, seconds) => {
                helper.in_text(texts::TRANSLATE_WAITING.with_all(&[helper.title(), &seconds.to_string()]))
            }
            Self::Done(Some(helper)) => helper.in_text(texts::TRANSLATE_REFINED.with(helper.title())),
            Self::Done(None) => texts::TRANSLATE_HERE.get().to_owned(),
            Self::Notice(notice) => notice.text(),
        }
    }

    /// The whole story, when the text is only the beginning of it.
    pub fn detail(self) -> Option<&'static str> {
        match self {
            Self::Waiting(..) => Some(texts::TRANSLATE_WAITING_NOTE.get()),
            Self::Notice(notice) => Some(notice.detail()),
            _ => None,
        }
    }

    /// One of the symbols of the system. None while it is under way, because something turns in its place then.
    pub fn symbol(self) -> Option<&'static str> {
        match self {
            Self::Done(Some(_)) => Some(CHECK),
            Self::Done(None) => Some(COMPUTER),
            Self::Notice(notice) => Some(notice.symbol()),
            _ => None,
        }
    }
}

impl Notice {
    /// What has happened, in a few words.
    fn text(self) -> String {
        let text = match self {
            Self::NoText => texts::TRANSLATE_NOTICE_NO_TEXT,
            Self::NothingToDo => texts::TRANSLATE_NOTICE_NOTHING_TO_DO,
            Self::Failed => texts::TRANSLATE_NOTICE_FAILED,
            Self::Nobody => texts::TRANSLATE_NOTICE_NOBODY,
            Self::Secrets(count) => return texts::TRANSLATE_NOTICE_SECRETS.with(&count.to_string()),
            Self::Model(problem, helper) => return helper.in_text(said(problem, helper).0.with(helper.company())),
            Self::Incomplete(helper) => {
                return helper.in_text(texts::TRANSLATE_NOTICE_INCOMPLETE.with(helper.company()));
            }
            Self::Excluded => texts::TRANSLATE_NOTICE_EXCLUDED,
            Self::Unwritten => texts::TRANSLATE_NOTICE_UNWRITTEN,
        };
        text.get().to_owned()
    }

    /// What it means, and what to do.
    fn detail(self) -> &'static str {
        match self {
            Self::NoText => texts::TRANSLATE_NOTICE_NO_TEXT_NOTE,
            Self::NothingToDo => texts::TRANSLATE_NOTICE_NOTHING_TO_DO_NOTE,
            Self::Failed => texts::TRANSLATE_NOTICE_FAILED_NOTE,
            Self::Nobody => texts::TRANSLATE_NOTICE_NOBODY_NOTE,
            Self::Secrets(_) => texts::TRANSLATE_NOTICE_SECRETS_NOTE,
            Self::Model(problem, helper) => said(problem, helper).1,
            Self::Incomplete(_) => texts::TRANSLATE_NOTICE_INCOMPLETE_NOTE,
            Self::Excluded => texts::TRANSLATE_NOTICE_EXCLUDED_NOTE,
            Self::Unwritten => texts::TRANSLATE_NOTICE_UNWRITTEN_NOTE,
        }
        .get()
    }

    fn symbol(self) -> &'static str {
        match self {
            Self::NoText => SEARCH,
            Self::NothingToDo => TICK,
            Self::Nobody => PERSON,
            Self::Secrets(_) => CREDIT_CARD,
            Self::Incomplete(_) => KEY,
            Self::Excluded => SHIELD,
            Self::Failed | Self::Model(..) | Self::Unwritten => WARNING,
        }
    }
}

/// What a problem is called, and what there is to know about it.
fn said(problem: ModelProblem, helper: Helper) -> (Text, Text) {
    let is_assistant = matches!(helper, Helper::Assistant(_));
    let is_here = matches!(helper, Helper::Service(service) if service.is_local());
    match problem {
        ModelProblem::BadAddress => (texts::TRANSLATE_PROBLEM_ADDRESS, texts::TRANSLATE_PROBLEM_ADDRESS_NOTE),
        ModelProblem::NoKey => (texts::TRANSLATE_PROBLEM_NO_KEY, texts::TRANSLATE_PROBLEM_NO_KEY_NOTE),
        ModelProblem::BadKey => (texts::TRANSLATE_PROBLEM_BAD_KEY, texts::TRANSLATE_PROBLEM_BAD_KEY_NOTE),
        // A plan is not refilled with money, but by waiting.
        ModelProblem::NoCredit if is_assistant => {
            (texts::TRANSLATE_PROBLEM_USED_UP, texts::TRANSLATE_PROBLEM_USED_UP_NOTE)
        }
        ModelProblem::NoCredit => (texts::TRANSLATE_PROBLEM_NO_CREDIT, texts::TRANSLATE_PROBLEM_NO_CREDIT_NOTE),
        ModelProblem::TooManyRequests { .. } => {
            (texts::TRANSLATE_PROBLEM_TOO_MANY, texts::TRANSLATE_PROBLEM_TOO_MANY_NOTE)
        }
        ModelProblem::UnknownModel => {
            (texts::TRANSLATE_PROBLEM_UNKNOWN_MODEL, texts::TRANSLATE_PROBLEM_UNKNOWN_MODEL_NOTE)
        }
        ModelProblem::Overloaded => (texts::TRANSLATE_PROBLEM_OVERLOADED, texts::TRANSLATE_PROBLEM_OVERLOADED_NOTE),
        ModelProblem::TooLarge => (texts::TRANSLATE_PROBLEM_TOO_LARGE, texts::TRANSLATE_PROBLEM_TOO_LARGE_NOTE),
        ModelProblem::Refused => (texts::TRANSLATE_PROBLEM_REFUSED, texts::TRANSLATE_PROBLEM_REFUSED_NOTE),
        ModelProblem::NoAnswer => (texts::TRANSLATE_PROBLEM_NO_ANSWER, texts::TRANSLATE_PROBLEM_NO_ANSWER_NOTE),
        ModelProblem::Unreachable if is_here => {
            (texts::TRANSLATE_PROBLEM_NOT_RUNNING, texts::TRANSLATE_PROBLEM_NOT_RUNNING_NOTE)
        }
        ModelProblem::Unreachable => (texts::TRANSLATE_PROBLEM_UNREACHABLE, texts::TRANSLATE_PROBLEM_UNREACHABLE_NOTE),
        ModelProblem::Missing => (texts::TRANSLATE_PROBLEM_MISSING, texts::TRANSLATE_PROBLEM_MISSING_NOTE),
        ModelProblem::SignedOut => (texts::TRANSLATE_PROBLEM_SIGNED_OUT, texts::TRANSLATE_PROBLEM_SIGNED_OUT_NOTE),
        ModelProblem::TooOld => (texts::TRANSLATE_PROBLEM_TOO_OLD, texts::TRANSLATE_PROBLEM_TOO_OLD_NOTE),
        ModelProblem::Strange => (texts::TRANSLATE_PROBLEM_STRANGE, texts::TRANSLATE_PROBLEM_STRANGE_NOTE),
        ModelProblem::Other { .. } => (texts::TRANSLATE_PROBLEM_OTHER, texts::TRANSLATE_PROBLEM_OTHER_NOTE),
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translation::{Assistant, ModelService};

    use super::*;

    fn service(id: &str) -> Helper {
        Helper::Service(ModelService::named(id).unwrap())
    }

    /// Tests show the texts in English.
    #[test]
    fn whoever_is_meant_is_named() {
        for helper in [service("openai"), service("ollama"), service("custom"), Helper::Assistant(Assistant::Codex)] {
            for status in [
                Status::Refining(helper),
                Status::Waiting(helper, 5),
                Status::Done(Some(helper)),
                Status::Notice(Notice::Incomplete(helper)),
                Status::Notice(Notice::Model(ModelProblem::BadKey, helper)),
                Status::Notice(Notice::Model(ModelProblem::Unreachable, helper)),
                Status::Notice(Notice::Model(ModelProblem::NoCredit, helper)),
            ] {
                let text = status.text();
                let is_named = text.contains(helper.title()) || text.contains(helper.company());
                assert!(is_named && !text.contains('%'), "{status:?}: {text}");
            }
        }
    }

    #[test]
    fn the_same_problem_is_not_the_same_for_everybody() {
        let said = |problem, helper| Status::Notice(Notice::Model(problem, helper)).detail();
        let codex = Helper::Assistant(Assistant::Codex);
        assert_ne!(said(ModelProblem::NoCredit, service("openai")), said(ModelProblem::NoCredit, codex));
        assert_ne!(
            said(ModelProblem::Unreachable, service("openai")),
            said(ModelProblem::Unreachable, service("ollama"))
        );
    }

    #[test]
    fn something_turns_as_long_as_it_is_under_way() {
        for status in [Status::Reading, Status::Translating, Status::Done(None), Status::Notice(Notice::Nobody)] {
            assert_eq!(status.symbol().is_none(), status.is_busy(), "{status:?}");
            assert!(!status.text().is_empty());
        }
    }
}
