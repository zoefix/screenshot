//! What went wrong, and at which step.

use std::fmt;

/// For reports. Names no files, and nothing that is on the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    step: String,
    cause: String,
}

pub type Outcome<T> = Result<T, Failure>;

impl Failure {
    pub fn new(step: impl Into<String>, cause: impl fmt::Display) -> Self {
        Self { step: step.into(), cause: cause.to_string() }
    }
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.step, self.cause)
    }
}

impl std::error::Error for Failure {}

/// Says at which step something went wrong.
pub trait At<T> {
    fn at(self, step: &str) -> Outcome<T>;
}

impl<T, E: fmt::Display> At<T> for Result<T, E> {
    fn at(self, step: &str) -> Outcome<T> {
        self.map_err(|cause| Failure::new(step, cause))
    }
}

impl<T> At<T> for Option<T> {
    fn at(self, step: &str) -> Outcome<T> {
        self.ok_or_else(|| Failure::new(step, "there is none"))
    }
}
