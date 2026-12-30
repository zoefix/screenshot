//! Which models can be asked not to think for long, because a translation only comes later that way. Any other model
//! would refuse the whole request.

use super::openai::is_openai;

/// `reasoning_effort` of OpenAI and of the compatible services that have it too.
pub(super) fn openai(host: &str, model: &str) -> bool {
    match host {
        _ if is_openai(host) => {
            let is_thinking = ["gpt-5", "gpt-6", "o3", "o4"].iter().any(|start| model.starts_with(start));
            is_thinking && !model.contains("-pro") && !model.contains("-chat")
        }
        "api.deepseek.com" => true,
        "generativelanguage.googleapis.com" => gemini(model.strip_prefix("models/").unwrap_or(model)),
        _ => false,
    }
}

/// `effort` of Claude, since version 4.5 of Opus and since version 4.6 of the others.
pub(super) fn anthropic(model: &str) -> bool {
    let Some((_, name)) = model.split_once("claude-") else { return false };
    let mut parts = name.split('-');
    let family = parts.next().unwrap_or_default();
    // Some names go on with a date instead of the second number.
    let mut number = || parts.next().filter(|part| part.len() < 3).and_then(|part| part.parse::<u32>().ok());
    let version = (number().unwrap_or(0), number().unwrap_or(0));
    let first = if family == "opus" { (4, 5) } else { (4, 6) };
    // The names of old versions start with the number, as in claude-3-5-haiku.
    family.starts_with(|letter: char| letter.is_ascii_alphabetic()) && version >= first
}

/// `thinking_level` of Gemini, since version 3.
pub(super) fn gemini(model: &str) -> bool {
    let is_old = ["gemini-1", "gemini-2"].iter().any(|start| model.starts_with(start));
    model.starts_with("gemini-") && !is_old && !model.contains("-lite")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_models_of_openai() {
        for model in ["gpt-5", "gpt-5.4-mini", "gpt-6-luna", "o4-mini"] {
            assert!(openai("api.openai.com", model), "{model}");
        }
        for model in ["gpt-4.1", "gpt-4o", "gpt-6-pro", "gpt-5-chat-latest", ""] {
            assert!(!openai("api.openai.com", model), "{model}");
        }
        assert!(openai("api.deepseek.com", "deepseek-flash"));
        assert!(openai("generativelanguage.googleapis.com", "models/gemini-3.5-flash"));
        assert!(openai("eu.api.openai.com", "gpt-5"));
        assert!(!openai("localhost", "gpt-5") && !openai("api.openai.com.example.com", "gpt-5"));
    }

    #[test]
    fn knows_the_models_of_anthropic() {
        for model in
            ["claude-opus-4-5-20251101", "claude-sonnet-4-6", "claude-haiku-5-5", "claude-opus-5", "eu.claude-sonnet-5"]
        {
            assert!(anthropic(model), "{model}");
        }
        for model in [
            "claude-opus-4-1",
            "claude-sonnet-4-5",
            "claude-haiku-4-5-20251001",
            "claude-sonnet-4-20250514",
            "claude-3-5-haiku-20241022",
            "claude-2.1",
            "claude-",
            "gpt-5",
            "",
        ] {
            assert!(!anthropic(model), "{model}");
        }
    }

    #[test]
    fn knows_the_models_of_gemini() {
        assert!(gemini("gemini-3.5-flash") && gemini("gemini-3-pro") && gemini("gemini-flash-latest"));
        assert!(!gemini("gemini-2.5-flash") && !gemini("gemini-3.5-flash-lite") && !gemini("gemma-4"));
    }
}
