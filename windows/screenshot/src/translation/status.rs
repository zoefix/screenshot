//! Who translates, how far that is, and what is in the way.

use screenshot_translation::{ModelProblem, Outcome, TranslationProblem};

use super::helper::Helper;

/// Whether anybody is asked for a translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The user has chosen nobody.
    Unwanted,
    Used(Helper),
    /// The key, the name of the model or the consent of the user is missing.
    Incomplete(Helper),
    /// The picture shows a program that is none of their business.
    Excluded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Reading,
    Translating,
    Refining(Helper),
    /// The service wants to be left alone for so many seconds, and goes on by itself after that.
    Waiting(Helper, u32),
    /// None stands for this computer.
    Done(Option<Helper>),
    Notice(Notice),
}

/// Something that stands in the way of a translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    NoText,
    NothingToDo,
    Failed,
    /// This computer cannot do it, and the user has not chosen anybody.
    Nobody,
    /// There are so many card numbers and keys that nobody has got anything.
    Secrets(u32),
    Model(ModelProblem, Helper),
    Incomplete(Helper),
    Excluded,
    /// What the user has typed did not get into the picture.
    Unwritten,
}

/// What the user can do about a notice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Whoever translates gets everything but the card numbers and keys.
    Cover,
    /// Nobody gets anything.
    Stay,
    Settings,
    Retry,
}

impl Status {
    pub fn is_busy(self) -> bool {
        !matches!(self, Self::Done(_) | Self::Notice(_))
    }

    pub fn actions(self) -> &'static [Action] {
        if let Self::Notice(notice) = self { notice.actions() } else { &[] }
    }

    /// How a translation has ended. What is translated stays in any case.
    pub fn ended(outcome: &Outcome, role: Role) -> Self {
        match outcome.problem {
            Some(TranslationProblem::NoText) => return Self::Notice(Notice::NoText),
            Some(TranslationProblem::NothingToDo) => return Self::Notice(Notice::NothingToDo),
            _ => {}
        }
        if let Role::Used(helper) = role {
            if outcome.is_refined {
                return Self::Done(Some(helper));
            }
            if outcome.secrets > 0 {
                return Self::Notice(Notice::Secrets(outcome.secrets));
            }
            if let Some(problem) = outcome.model_problem {
                return Self::Notice(Notice::Model(problem, helper));
            }
        }
        match (&outcome.problem, role) {
            // Everything that had to be done was something that this computer can do.
            (None, _) => Self::Done(None),
            (Some(TranslationProblem::NobodyToAsk), Role::Incomplete(helper)) => {
                Self::Notice(Notice::Incomplete(helper))
            }
            (Some(TranslationProblem::NobodyToAsk), Role::Excluded) => Self::Notice(Notice::Excluded),
            (Some(TranslationProblem::NobodyToAsk), Role::Unwanted) => Self::Notice(Notice::Nobody),
            (Some(_), _) => Self::Notice(Notice::Failed),
        }
    }
}

impl Notice {
    /// Whether something went wrong, unlike what is only good to know.
    pub fn is_warning(self) -> bool {
        matches!(self, Self::Failed | Self::Model(..) | Self::Unwritten | Self::Secrets(_))
    }

    fn actions(self) -> &'static [Action] {
        match self {
            Self::NoText | Self::NothingToDo | Self::Unwritten => &[],
            Self::Secrets(_) => &[Action::Cover, Action::Stay],
            Self::Nobody | Self::Incomplete(_) | Self::Excluded => &[Action::Settings],
            Self::Failed => &[Action::Retry],
            Self::Model(problem, _) => remedies(problem),
        }
    }
}

fn remedies(problem: ModelProblem) -> &'static [Action] {
    use ModelProblem::*;
    match problem {
        BadAddress | NoKey | BadKey | NoCredit | UnknownModel | Missing | TooOld | Strange => &[Action::Settings],
        SignedOut => &[Action::Retry, Action::Settings],
        TooManyRequests { .. } | Overloaded | NoAnswer | Unreachable | Other { .. } => &[Action::Retry],
        // Nothing but another picture would help.
        TooLarge | Refused => &[],
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translation::{Assistant, ModelService};

    use super::*;

    fn gemini() -> Helper {
        Helper::Service(ModelService::named("gemini").unwrap())
    }

    fn because(problem: TranslationProblem) -> Outcome {
        Outcome { problem: Some(problem), ..Outcome::default() }
    }

    #[test]
    fn the_model_is_named_once_it_has_translated_everything() {
        let used = Role::Used(gemini());
        let refined = Outcome { is_refined: true, ..Outcome::default() };
        assert_eq!(Status::ended(&refined, used), Status::Done(Some(gemini())));
        // There was nothing but the other way to write Chinese, for which nobody was asked.
        for role in [used, Role::Unwanted, Role::Excluded, Role::Incomplete(gemini())] {
            assert_eq!(Status::ended(&Outcome::default(), role), Status::Done(None), "{role:?}");
        }
    }

    #[test]
    fn what_is_in_the_way_comes_in_order() {
        let used = Role::Used(gemini());
        let everything =
            Outcome { model_problem: Some(ModelProblem::BadKey), secrets: 3, ..because(TranslationProblem::NoText) };
        assert_eq!(Status::ended(&everything, used), Status::Notice(Notice::NoText));
        let secrets = Outcome { problem: Some(TranslationProblem::Failed), ..everything };
        assert_eq!(Status::ended(&secrets, used), Status::Notice(Notice::Secrets(3)));
        let both = Outcome { secrets: 0, ..secrets };
        assert_eq!(Status::ended(&both, used), Status::Notice(Notice::Model(ModelProblem::BadKey, gemini())));
        assert_eq!(Status::ended(&both, Role::Excluded), Status::Notice(Notice::Failed));
    }

    #[test]
    fn without_anybody_to_ask_the_reason_is_said() {
        let nobody = because(TranslationProblem::NobodyToAsk);
        for (role, notice) in [
            (Role::Unwanted, Notice::Nobody),
            (Role::Excluded, Notice::Excluded),
            (Role::Incomplete(gemini()), Notice::Incomplete(gemini())),
        ] {
            let status = Status::ended(&nobody, role);
            assert_eq!(status, Status::Notice(notice));
            assert_eq!((status.actions(), notice.is_warning()), (&[Action::Settings][..], false), "{notice:?}");
        }
    }

    #[test]
    fn there_is_always_something_to_do_about_what_can_be_repaired() {
        use ModelProblem::*;
        let repairable = [
            BadAddress,
            NoKey,
            BadKey,
            NoCredit,
            TooManyRequests { seconds: None },
            UnknownModel,
            Overloaded,
            NoAnswer,
            Unreachable,
            Missing,
            SignedOut,
            TooOld,
            Strange,
            Other { status: 500 },
        ];
        for problem in repairable {
            let status = Status::Notice(Notice::Model(problem, Helper::Assistant(Assistant::Codex)));
            assert!(!status.actions().is_empty() && !status.is_busy(), "{problem:?}");
        }
        assert_eq!(Status::Notice(Notice::Secrets(1)).actions(), [Action::Cover, Action::Stay]);
        assert!(Status::Waiting(gemini(), 5).is_busy() && Status::Waiting(gemini(), 5).actions().is_empty());
    }
}
