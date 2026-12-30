//! Code, in the middle of a sentence and in lines of its own.

mod inline;
mod lines;

pub(super) use inline::inline;
pub use lines::code_lengths;
pub(super) use lines::lines;
