//! What can go wrong.

use std::fmt;

use screenshot_reading::Problem;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody waits any more.
    Stopped,
    /// The words are for those who look for the reason. Nothing that is written in a picture is among them.
    Failed(String),
}

impl Trouble {
    /// `step` says what was being done.
    pub fn during<E: fmt::Display>(step: &str) -> impl Fn(E) -> Self {
        move |error| Self::Failed(format!("{step}: {error}"))
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Stopped => write!(formatter, "nobody waits any more"),
            Self::Failed(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<Problem> for Trouble {
    fn from(problem: Problem) -> Self {
        match problem {
            Problem::Stopped => Self::Stopped,
            other => Self::Failed(format!("{other:?}")),
        }
    }
}

impl From<Trouble> for Problem {
    fn from(trouble: Trouble) -> Self {
        match trouble {
            Trouble::Stopped => Self::Stopped,
            Trouble::Failed(_) => Self::Failed,
        }
    }
}
