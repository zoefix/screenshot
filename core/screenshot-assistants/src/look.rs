use serde::Serialize;

use crate::agy::Agy;
use crate::codex::Codex;
use crate::dsh::Dsh;
use crate::models::Shelf;
use crate::qwen::Qwen;
use crate::session::Voice;
use crate::{Assistant, Kind, Model, Pick, Setup, Stop, Trouble};

/// What there is to know about an assistant without asking it anything.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Seen {
    pub assistant: Assistant,
    /// Why it cannot be used right now. `None` means that it can.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trouble: Option<Kind>,
    /// All that it may think with, in its own order. Empty as long as it cannot be used.
    pub models: Vec<Model>,
    /// What it thinks with as long as the user has not chosen. `None` if it does nothing before that.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub usual: Option<Pick>,
}

/// Takes a few seconds, and costs nothing of what the user has paid for.
pub fn look(setup: &Setup, stop: &Stop) -> Seen {
    let shelf = match setup.assistant {
        Assistant::Codex => shelf::<Codex>(setup, stop),
        Assistant::Agy => shelf::<Agy>(setup, stop),
        Assistant::Dsh => shelf::<Dsh>(setup, stop),
        Assistant::Qwen => shelf::<Qwen>(setup, stop),
    };
    let assistant = setup.assistant;
    match shelf {
        Ok(shelf) => Seen { assistant, trouble: None, models: shelf.models().to_vec(), usual: shelf.quick() },
        Err(trouble) => Seen { assistant, trouble: Some(trouble.kind), models: Vec::new(), usual: None },
    }
}

fn shelf<V: Voice>(setup: &Setup, stop: &Stop) -> Result<Shelf, Trouble> {
    V::new(setup.clone(), setup.find()?).start(stop)
}
