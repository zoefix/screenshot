//! Why something did not work.

use std::fmt;
use std::io::{self, ErrorKind};

use screenshot_image::InvalidArgument;
use screenshot_recording::{FromExport, Problem};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// Nobody waits for it any more.
    Unwanted,
    /// It cannot get as small as it was asked to be, only as small as this.
    TooLarge(u64),
    Other(Problem),
}

impl Trouble {
    /// `detail` is for reports. It names no file, and nothing that is on the screen.
    pub fn new(detail: impl fmt::Display) -> Self {
        Self::Other(Problem::Other { detail: detail.to_string() })
    }

    pub fn answer(self) -> FromExport {
        let (problem, smallest) = match self {
            Self::Unwanted => (Problem::Nothing, None),
            Self::TooLarge(smallest) => {
                (Problem::Other { detail: "the movie cannot get that small".to_owned() }, Some(smallest))
            }
            Self::Other(problem) => (problem, None),
        };
        FromExport::Failed { problem, smallest }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unwanted => formatter.write_str("nobody wants it any more"),
            Self::TooLarge(smallest) => write!(formatter, "it cannot get smaller than {smallest} bytes"),
            Self::Other(Problem::Other { detail }) => formatter.write_str(detail),
            Self::Other(problem) => write!(formatter, "{problem:?}"),
        }
    }
}

impl std::error::Error for Trouble {}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::Other(Problem::DiskFull),
            kind => match error.raw_os_error() {
                Some(code) => Self::new(format_args!("a file: {kind} ({code})")),
                None => Self::new(format_args!("a file: {kind}")),
            },
        }
    }
}

impl From<InvalidArgument> for Trouble {
    fn from(_: InvalidArgument) -> Self {
        Self::new("the look cannot be drawn in this size")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_has_an_answer() {
        let unwanted = FromExport::Failed { problem: Problem::Nothing, smallest: None };
        assert_eq!(Trouble::Unwanted.answer(), unwanted);
        let FromExport::Failed { smallest, .. } = Trouble::TooLarge(5).answer() else { unreachable!() };
        assert_eq!(smallest, Some(5));
        assert_eq!(Trouble::from(io::Error::from(ErrorKind::StorageFull)), Trouble::Other(Problem::DiskFull));
        let other = Trouble::from(io::Error::new(ErrorKind::NotFound, "secret.mp4"));
        assert!(!other.to_string().contains("secret"), "{other}");
    }
}
