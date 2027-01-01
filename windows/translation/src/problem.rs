//! Why something was not translated.

use screenshot_translate::Failure;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum TranslationProblem {
    /// There is no text in the picture.
    NoText,
    /// There is text, but nothing in it that could be translated.
    NothingToDo,
    /// This computer only turns one way of writing Chinese into the other. For everything else somebody has to be asked, and the user
    /// has not chosen anybody.
    NobodyToAsk,
    Failed,
}

/// Why a model has not translated anything, or not everything. Never contains any text of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ModelProblem {
    /// The address is none, or not one that anything may be sent to.
    BadAddress,
    /// There is no key for this address.
    NoKey,
    BadKey,
    /// The account is out of money, or has reached a limit that its owner has set.
    NoCredit,
    /// Seconds to wait, if the service says so.
    TooManyRequests {
        seconds: Option<u32>,
    },
    UnknownModel,
    Overloaded,
    TooLarge,
    Refused,
    /// There was an answer, but no translation in it.
    NoAnswer,
    /// Nobody answers at the address, or there is no network.
    Unreachable,
    /// Only for assistants: it is not installed.
    Missing,
    /// Nobody is signed in to it.
    SignedOut,
    TooOld,
    /// It is not sure that it does nothing but translate.
    Strange,
    Other {
        status: u16,
    },
}

impl From<Failure> for ModelProblem {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::BadKey => Self::BadKey,
            Failure::NoCredit => Self::NoCredit,
            Failure::TooManyRequests { seconds } => Self::TooManyRequests { seconds },
            Failure::UnknownModel => Self::UnknownModel,
            Failure::Overloaded => Self::Overloaded,
            Failure::TooLarge => Self::TooLarge,
            Failure::Refused => Self::Refused,
            Failure::NoAnswer => Self::NoAnswer,
            Failure::Other { status } => Self::Other { status },
        }
    }
}
