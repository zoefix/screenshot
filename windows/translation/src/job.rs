//! What is to be translated, and how.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{AssistantChoice, Glossary, ModelAccess, ModelProblem, ModelWish, TranslationPage, TranslationProblem};

/// What to do when a model elsewhere would get to see card numbers or keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SecretPolicy {
    /// The model gets nothing at all, and the outcome says so.
    #[default]
    Ask,
    /// They are covered in the picture and left out of the text.
    Cover,
}

/// What it takes to translate a picture.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateJob {
    /// Pixels per point.
    pub scale: f64,
    /// BCP 47: what the user wants to read.
    pub target: String,
    /// BCP 47: for a picture whose text is in the wanted language already. The same as `target` translates only what is in other
    /// languages.
    pub second: String,
    /// BCP 47: when the user knows better. None recognizes the language.
    pub source: Option<String>,
    /// Who is asked. Without one, and without an assistant, only one way of writing Chinese is turned into the other.
    pub model: Option<ModelAccess>,
    /// Is asked in place of a model. The program that stays open starts it, and passes on what the two say to each other.
    pub assistant: Option<AssistantChoice>,
    pub secrets: SecretPolicy,
    /// The blocks whose complete words are in the picture already. A model that is asked once more leaves those alone unless it has
    /// better ones. None when nothing was translated before.
    pub lettered: Option<Vec<u32>>,
    /// The blocks that a model has translated before, or the user. Nobody is asked about them again.
    pub finished: Vec<u32>,
    pub glossary: Glossary,
    /// From an earlier job for the same picture, so that nobody has to read it again.
    pub page: Option<TranslationPage>,
}

impl TranslateJob {
    /// Whether anybody is asked.
    pub fn is_refined(&self) -> bool {
        self.model.is_some() || self.assistant.is_some()
    }
}

/// Texts of the user to write in place of the original.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LetterJob {
    pub scale: f64,
    /// With all of its blocks, because they limit the room of each other.
    pub page: TranslationPage,
    /// By the identifier of the block.
    #[serde(with = "pairs")]
    pub texts: BTreeMap<u32, String>,
}

/// As a list, because the names in JSON are texts, and nobody turns those back into numbers inside of a message.
mod pairs {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(texts: &BTreeMap<u32, String>, serializer: S) -> Result<S::Ok, S::Error> {
        texts.iter().collect::<Vec<_>>().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<u32, String>, D::Error> {
        Ok(Vec::<(u32, String)>::deserialize(deserializer)?.into_iter().collect())
    }
}

/// How a translation has ended. There may be a problem although much was translated.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    /// The model has translated everything it was asked for.
    pub is_refined: bool,
    /// Why this computer has not translated everything.
    pub problem: Option<TranslationProblem>,
    /// Why the model has not.
    pub model_problem: Option<ModelProblem>,
    /// There are so many card numbers and keys that nothing was sent to the model. 0 when that was no reason.
    pub secrets: u32,
    /// What the model has refused, so that nobody has to try it again.
    pub refused: Vec<ModelWish>,
}
