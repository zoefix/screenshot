use serde::{Deserialize, Serialize};

/// Those that can be asked. Claude is not among them and must not be: accounts have been suspended for being used by
/// other programs like this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Assistant {
    /// Codex, by OpenAI.
    Codex,
    /// The command line of Antigravity, by Google.
    Agy,
    /// DeepSeek Harness, by DeepSeek.
    Dsh,
    /// Qwen Code, by Alibaba.
    Qwen,
}

impl Assistant {
    pub const ALL: [Self; 4] = [Self::Codex, Self::Agy, Self::Dsh, Self::Qwen];

    /// The name of its program, which is also what the app calls it.
    pub fn command(self) -> &'static str {
        match self {
            Self::Codex => "codex",
            Self::Agy => "agy",
            Self::Dsh => "dsh",
            Self::Qwen => "qwen",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|assistant| assistant.command() == name)
    }

    /// The address that it talks to.
    pub(crate) fn host(self) -> &'static str {
        match self {
            Self::Codex => "chatgpt.com",
            Self::Agy => "daily-cloudcode-pa.googleapis.com",
            Self::Dsh => "api.deepseek.com",
            Self::Qwen => "token-plan.maas.qianwenaiapi.com",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_go_both_ways() {
        for assistant in Assistant::ALL {
            assert_eq!(Assistant::named(assistant.command()), Some(assistant));
            assert_eq!(serde_json::to_value(assistant).unwrap(), assistant.command());
        }
        assert_eq!(["claude", "cm", "", "Codex"].map(Assistant::named), [None; 4]);
    }
}
