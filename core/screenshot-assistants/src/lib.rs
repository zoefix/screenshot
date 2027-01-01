//! Translating with the assistants that the user has installed and signed in to on this computer, such as Codex. In the
//! code of the app they are not called agents, because that is what its resident part is called.
//!
//! An assistant is a process that can touch nothing: it begins in an empty folder, without tools, sees only the few
//! environment variables that it needs, and ends with the translation. It is never asked for anything else.

mod acp;
mod agy;
mod assistant;
mod codex;
mod dsh;
mod effort;
mod look;
mod models;
mod patience;
mod process;
mod qwen;
mod session;
mod speech;
mod stop;
mod trouble;

pub use assistant::Assistant;
pub use effort::Effort;
pub use look::{Seen, look};
pub use models::{Model, Pick};
#[cfg(windows)]
pub use process::keep;
pub use process::{Work, give_up};
pub use session::{End, Picture, Question, Session, Setup, begin};
pub use speech::{answer, answer_trouble, tell, tell_trouble};
pub use stop::Stop;
pub use trouble::{Kind, Trouble};
