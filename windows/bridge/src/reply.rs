//! What comes back: an answer, or the reason why there is none.

use screenshot_store::HistoryError;
use serde::Serialize;

/// Why there is no answer. Says nothing about names of files or what is in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    /// Nobody here understands the question.
    Nonsense,
    /// Something went wrong that should never go wrong.
    Broken,
    /// This cannot be a capture.
    Invalid,
    /// There is no such capture, or not any more.
    Missing,
    /// The disk is full.
    NoSpace,
    /// The system has refused it.
    Failed,
}

/// The bytes that go back.
pub type Answer = Result<Vec<u8>, Problem>;

impl From<HistoryError> for Problem {
    fn from(error: HistoryError) -> Self {
        match error {
            HistoryError::Invalid => Self::Invalid,
            HistoryError::Missing => Self::Missing,
            HistoryError::NoSpace => Self::NoSpace,
            HistoryError::Failed { .. } => Self::Failed,
        }
    }
}

/// The names are those of the JSON.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
enum Reply<T> {
    Answer(T),
    Problem(Problem),
}

/// Anything that can be written as JSON is an answer.
pub fn answer(value: impl Serialize) -> Answer {
    serde_json::to_vec(&Reply::Answer(value)).map_err(|_| Problem::Broken)
}

pub fn refusal(problem: Problem) -> Vec<u8> {
    serde_json::to_vec(&Reply::<()>::Problem(problem)).unwrap_or_else(|_| b"{\"problem\":\"broken\"}".to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_one_of_two_forms() {
        assert_eq!(answer([1, 2]).unwrap(), br#"{"answer":[1,2]}"#);
        assert_eq!(answer(None::<u8>).unwrap(), br#"{"answer":null}"#);
        assert_eq!(refusal(HistoryError::NoSpace.into()), br#"{"problem":"no-space"}"#);
        assert_eq!(refusal(HistoryError::Failed { code: Some(5) }.into()), br#"{"problem":"failed"}"#);
    }
}
