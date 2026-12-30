//! Whose service it is. All of them speak the same few protocols, and each has its own habits.

/// The company or the program behind an address.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum House {
    OpenAi,
    Anthropic,
    Gemini,
    DeepSeek,
    Kimi,
    Qwen,
    Glm,
    MiniMax,
    Grok,
    Mistral,
    OpenRouter,
    Ollama,
    LmStudio,
    Other,
}

/// What the services are called in the preferences of the user, and the hosts that belong to them.
const HOUSES: [(House, &str, &[&str]); 13] = [
    (House::OpenAi, "openai", &["api.openai.com"]),
    (House::Anthropic, "anthropic", &["api.anthropic.com"]),
    (House::Gemini, "gemini", &["generativelanguage.googleapis.com"]),
    (House::DeepSeek, "deepseek", &["api.deepseek.com"]),
    (House::Kimi, "kimi", &["api.moonshot.ai", "api.moonshot.cn"]),
    (House::Qwen, "qwen", &["aliyuncs.com"]),
    (House::Glm, "glm", &["api.z.ai", "open.bigmodel.cn"]),
    (House::MiniMax, "minimax", &["api.minimax.io", "api-us.minimax.io", "api.minimaxi.com"]),
    (House::Grok, "grok", &["api.x.ai", "api.grok.com"]),
    (House::Mistral, "mistral", &["api.mistral.ai"]),
    (House::OpenRouter, "openrouter", &["openrouter.ai"]),
    (House::Ollama, "ollama", &["ollama.com"]),
    (House::LmStudio, "lmstudio", &[]),
];

impl House {
    /// Goes by what the user has chosen, because there may be a proxy in between, and otherwise by the address.
    pub fn new(service: &str, host: &str) -> Self {
        let is_host = |known: &str| host.strip_suffix(known).is_some_and(|rest| rest.is_empty() || rest.ends_with('.'));
        let chosen = HOUSES.iter().find(|(_, name, _)| *name == service);
        let known = chosen.or_else(|| HOUSES.iter().find(|(_, _, hosts)| hosts.iter().any(|known| is_host(known))));
        known.map_or(Self::Other, |(house, ..)| *house)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_choice_of_the_user_counts_first() {
        assert_eq!(House::new("deepseek", "proxy.example.com"), House::DeepSeek);
        assert_eq!(House::new("custom", "api.deepseek.com"), House::DeepSeek);
        assert_eq!(House::new("custom", "eu.api.openai.com"), House::OpenAi);
        assert_eq!(House::new("", "token-plan.ap-southeast-1.maas.aliyuncs.com"), House::Qwen);
        for host in ["localhost", "notapi.openai.com.example.com", "xaliyuncs.com", ""] {
            assert_eq!(House::new("custom", host), House::Other, "{host}");
        }
    }
}
