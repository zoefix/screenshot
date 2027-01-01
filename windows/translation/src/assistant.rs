//! Programs such as Codex that the user has installed on this computer and signed in to. They translate with the plan that the user
//! has there. In the code these are assistants, because the agent is the program that stays open. Claude is left out on purpose:
//! accounts have been suspended for being used by other programs like this.

use serde::{Deserialize, Serialize};

use crate::ModelProblem;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Assistant {
    Codex,
    Agy,
    Dsh,
    Qwen,
}

/// An assistant, and what it is to think with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssistantChoice {
    pub assistant: Assistant,
    /// Empty for the usual one.
    pub model: String,
    /// Empty for how hard the model thinks by itself.
    pub effort: String,
}

/// Why an assistant cannot translate, in the words of the program that asks it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssistantTrouble {
    Missing,
    Old,
    Strange,
    /// The system does not let it be started without what this app may do.
    Rights,
    Login,
    Limit,
    Offline,
    Slow,
    Busy,
    Model,
    Gone,
    Other,
}

/// What there is to know about an assistant without asking it anything.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantReport {
    pub assistant: Assistant,
    /// None when it can be used.
    #[serde(default)]
    pub trouble: Option<AssistantTrouble>,
    #[serde(default)]
    pub models: Vec<AssistantModel>,
    /// What it thinks with as long as the user has not chosen. None if it does nothing before that.
    #[serde(default)]
    pub usual: Option<AssistantPick>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantModel {
    pub id: String,
    pub name: String,
    /// From little to much, empty if there is nothing to choose.
    #[serde(default)]
    pub efforts: Vec<String>,
    /// How hard it thinks by itself, as far as anybody knows.
    #[serde(default)]
    pub effort: Option<String>,
    /// Who offers it, if there is more than one way to it. The server that gets the texts if it is paid.
    #[serde(default)]
    pub by: Option<String>,
    /// Every word of it costs money. It is not used before the user has chosen it.
    #[serde(default)]
    pub paid: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AssistantPick {
    pub model: String,
    #[serde(default)]
    pub effort: Option<String>,
}

impl Assistant {
    pub const ALL: &[Self] = &[Self::Codex, Self::Agy, Self::Dsh, Self::Qwen];

    /// What the settings and `screenshot-assistants` call it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Agy => "agy",
            Self::Dsh => "dsh",
            Self::Qwen => "qwen",
        }
    }

    pub fn named(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|assistant| assistant.id() == id)
    }

    /// The same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Agy => "Antigravity",
            Self::Dsh => "DeepSeek Harness",
            Self::Qwen => "Qwen Code",
        }
    }

    /// Who gets the texts and the picture.
    pub fn company(self) -> &'static str {
        match self {
            Self::Codex => "OpenAI",
            Self::Agy => "Google",
            Self::Dsh => "DeepSeek",
            Self::Qwen => "Alibaba Cloud",
        }
    }

    /// How `Consent` remembers that the user has agreed. No computer has a name like this.
    pub fn consent(self) -> String {
        format!("assistant/{}", self.id())
    }
}

impl AssistantChoice {
    /// For `screenshot-assistants`, which looks at them closely.
    pub fn arguments(&self) -> Vec<&str> {
        let mut arguments = vec!["translate", self.assistant.id()];
        if !self.model.is_empty() {
            arguments.push(&self.model);
            if !self.effort.is_empty() {
                arguments.push(&self.effort);
            }
        }
        arguments
    }
}

impl AssistantTrouble {
    pub fn problem(self) -> ModelProblem {
        match self {
            Self::Missing => ModelProblem::Missing,
            Self::Old => ModelProblem::TooOld,
            Self::Strange | Self::Rights => ModelProblem::Strange,
            Self::Login => ModelProblem::SignedOut,
            Self::Limit => ModelProblem::NoCredit,
            Self::Offline => ModelProblem::Unreachable,
            Self::Slow | Self::Gone => ModelProblem::NoAnswer,
            Self::Busy => ModelProblem::Overloaded,
            Self::Model => ModelProblem::UnknownModel,
            Self::Other => ModelProblem::Other { status: 0 },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_the_names_of_the_program_that_asks_them() {
        for assistant in Assistant::ALL {
            assert_eq!(serde_json::to_string(assistant).unwrap(), format!("\"{}\"", assistant.id()));
            assert_eq!(Assistant::named(assistant.id()), Some(*assistant));
        }
    }

    #[test]
    fn says_what_to_think_with() {
        let choice = |model: &str, effort: &str| AssistantChoice {
            assistant: Assistant::Codex,
            model: model.into(),
            effort: effort.into(),
        };
        assert_eq!(choice("", "high").arguments(), ["translate", "codex"]);
        assert_eq!(choice("gpt", "").arguments(), ["translate", "codex", "gpt"]);
        assert_eq!(choice("gpt", "high").arguments(), ["translate", "codex", "gpt", "high"]);
    }
}
