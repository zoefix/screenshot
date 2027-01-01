//! What the programs of Screenshot for Windows tell each other about translations.
//!
//! The program that stays open decides how something is translated (`TranslateJob`) and shows the result. The one that
//! reads pictures does the work, in a process of its own for every translation, and says what it has (`Answer`). Nobody
//! else gets to see a key.

mod access;
mod assistant;
mod client;
mod consent;
mod glossary;
mod job;
mod languages;
mod lettering;
mod page;
mod problem;
mod service;
mod wire;

pub use self::access::{ModelAccess, ModelCheck, ModelChoice, ModelOptions, ModelTraits};
pub use self::assistant::{
    Assistant, AssistantChoice, AssistantModel, AssistantPick, AssistantReport, AssistantTrouble,
};
pub use self::client::{ARGUMENT, Said, Translator};
pub use self::consent::Consent;
pub use self::glossary::{Entry, Glossary};
pub use self::job::{LetterJob, Outcome, SecretPolicy, TranslateJob};
pub use self::languages::{name_of, second_language, target_language};
pub use self::lettering::{Atlas, Draft, GoOn, Layout, Lettered, Letterer, Scribe};
pub use self::page::{LetteredBlock, Origin, PageBlock, TranslationPage};
pub use self::problem::{ModelProblem, TranslationProblem};
pub use self::service::{ModelEffort, ModelProtocol, ModelRegion, ModelService, ModelWish};
pub use self::wire::{Answer, LARGEST_PICTURE, Request, hear, listen, send};
