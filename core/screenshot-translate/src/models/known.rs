//! What is known about models by their names, after the documentation of those who make them. Services that say it
//! themselves know better.

use crate::Effort::{self, High, Low, Max, Medium, Minimal, Off, On, Xhigh};

/// The names of a family begin with the first word. Whatever nobody has written down is missing.
struct Family {
    start: &'static str,
    efforts: Option<&'static [Effort]>,
    sees: Option<bool>,
}

const fn family(start: &'static str, efforts: &'static [Effort], sees: Option<bool>) -> Family {
    Family { start, efforts: Some(efforts), sees }
}

/// These think, but nobody can change how much, or they do not think at all.
const FIXED: &[Effort] = &[];
const SWITCH: &[Effort] = &[Off, On];
const LOW_TO_HIGH: &[Effort] = &[Low, Medium, High];
const LOW_TO_XHIGH: &[Effort] = &[Low, Medium, High, Xhigh];
const LOW_TO_MAX: &[Effort] = &[Low, Medium, High, Xhigh, Max];
const OFF_TO_HIGH: &[Effort] = &[Off, Low, Medium, High];
const OFF_TO_XHIGH: &[Effort] = &[Off, Low, Medium, High, Xhigh];
const OFF_TO_MAX: &[Effort] = &[Off, Low, Medium, High, Xhigh, Max];
const MINIMAL_TO_HIGH: &[Effort] = &[Minimal, Low, Medium, High];
const MINIMAL_TO_XHIGH: &[Effort] = &[Minimal, Low, Medium, High, Xhigh];
const MEDIUM_TO_XHIGH: &[Effort] = &[Medium, High, Xhigh];
const LOW_HIGH_MAX: &[Effort] = &[Low, High, Max];
const OFF_LOW_HIGH_MAX: &[Effort] = &[Off, Low, High, Max];

const BLIND: Option<bool> = Some(false);
const SEES: Option<bool> = Some(true);

/// The first family that fits counts, so a younger one stands before those that it comes from.
const FAMILIES: &[Family] = &[
    // OpenAI
    family("gpt-6-1-terra", OFF_TO_MAX, SEES),
    family("gpt-6-1", LOW_TO_MAX, SEES),
    family("gpt-6-sol", OFF_TO_MAX, SEES),
    family("gpt-6-luna", OFF_TO_MAX, SEES),
    family("gpt-6", LOW_TO_MAX, None),
    family("gpt-5-6", OFF_TO_MAX, SEES),
    family("gpt-5-5-pro", MEDIUM_TO_XHIGH, SEES),
    family("gpt-5-5", OFF_TO_XHIGH, SEES),
    family("gpt-5-4-pro", MEDIUM_TO_XHIGH, SEES),
    family("gpt-5-4", OFF_TO_XHIGH, SEES),
    family("gpt-5-3-codex", LOW_TO_XHIGH, SEES),
    family("gpt-5-2-pro", MEDIUM_TO_XHIGH, SEES),
    family("gpt-5-2-codex", LOW_TO_XHIGH, SEES),
    family("gpt-5-2", OFF_TO_XHIGH, SEES),
    family("gpt-5-1-codex", LOW_TO_HIGH, SEES),
    family("gpt-5-1", OFF_TO_HIGH, SEES),
    family("gpt-5-pro", &[High], SEES),
    family("gpt-5-codex", LOW_TO_HIGH, SEES),
    family("gpt-5", MINIMAL_TO_HIGH, SEES),
    family("gpt-4-1", FIXED, SEES),
    family("gpt-4o", FIXED, SEES),
    family("gpt-4", FIXED, None),
    family("gpt-3-5", FIXED, BLIND),
    family("gpt-oss", LOW_TO_HIGH, BLIND),
    family("chat-latest", FIXED, SEES),
    family("chatgpt", FIXED, SEES),
    family("o1-mini", FIXED, BLIND),
    family("o3-mini", LOW_TO_HIGH, BLIND),
    family("o1", LOW_TO_HIGH, SEES),
    family("o3", LOW_TO_HIGH, SEES),
    family("o4-mini", LOW_TO_HIGH, SEES),
    // Anthropic
    family("claude-opus-5-5", LOW_TO_MAX, SEES),
    family("claude-opus-5-6", LOW_TO_MAX, SEES),
    family("claude-opus-5", OFF_TO_MAX, SEES),
    family("claude-opus-4-8", OFF_TO_MAX, SEES),
    family("claude-opus-4-7", OFF_TO_MAX, SEES),
    family("claude-opus-4-6", &[Off, Low, Medium, High, Max], SEES),
    family("claude-opus-4-5", OFF_TO_HIGH, SEES),
    family("claude-sonnet-5-6", LOW_TO_MAX, SEES),
    family("claude-sonnet-5", OFF_TO_MAX, SEES),
    family("claude-sonnet-4-6", &[Off, Low, Medium, High, Max], SEES),
    family("claude-haiku-5", OFF_TO_MAX, SEES),
    family("claude-opus-4", SWITCH, SEES),
    family("claude-sonnet-4", SWITCH, SEES),
    family("claude-haiku-4", SWITCH, SEES),
    family("claude-mythos-preview", &[Low, Medium, High, Max], SEES),
    family("claude-3-7", SWITCH, SEES),
    family("claude-3", FIXED, SEES),
    family("claude-2", FIXED, BLIND),
    family("claude", LOW_TO_MAX, SEES),
    // Google
    family("gemini-helium", MINIMAL_TO_XHIGH, SEES),
    family("gemini-flash-latest", LOW_TO_HIGH, SEES),
    family("gemini-flash-lite-latest", LOW_TO_HIGH, SEES),
    family("gemini-pro-latest", LOW_TO_HIGH, SEES),
    family("gemini-4-carbon", LOW_TO_HIGH, SEES),
    family("gemini-4-argon", LOW_TO_HIGH, SEES),
    family("gemini-4", LOW_TO_XHIGH, SEES),
    family("gemini-3-8-flash", LOW_TO_HIGH, SEES),
    family("gemini-3-7-flash", LOW_TO_HIGH, SEES),
    family("gemini-3-1-pro", LOW_TO_HIGH, SEES),
    family("gemini-3-pro", &[Low, High], SEES),
    family("gemini-3", MINIMAL_TO_HIGH, SEES),
    family("gemini-2-5-flash-lite", OFF_TO_HIGH, SEES),
    family("gemini-2", FIXED, SEES),
    // DeepSeek
    family("deepseek-flash", OFF_LOW_HIGH_MAX, SEES),
    family("deepseek-v4-1", OFF_LOW_HIGH_MAX, SEES),
    // Whoever made it has a younger one behind this name by now, and others still have the old one.
    family("deepseek-v4-flash", OFF_LOW_HIGH_MAX, None),
    family("deepseek-v4", OFF_LOW_HIGH_MAX, BLIND),
    family("deepseek-v3-2", SWITCH, BLIND),
    family("deepseek-v3-1", SWITCH, BLIND),
    family("deepseek", FIXED, BLIND),
    // Moonshot
    family("kimi-k3-2", LOW_TO_MAX, SEES),
    family("kimi-k3", LOW_HIGH_MAX, SEES),
    family("kimi-k2-7", FIXED, SEES),
    family("kimi-k2-6", SWITCH, SEES),
    family("kimi-k2-5", SWITCH, SEES),
    family("kimi-k2", FIXED, BLIND),
    // Zhipu
    family("glm-5-4", LOW_HIGH_MAX, SEES),
    family("glm-5-3-flash", LOW_HIGH_MAX, SEES),
    family("glm-5-3-flashx", LOW_HIGH_MAX, SEES),
    family("glm-5-3", LOW_HIGH_MAX, BLIND),
    family("glm-5-2", &[Off, High, Max], BLIND),
    family("glm-5", SWITCH, BLIND),
    family("glm-4-6v", SWITCH, SEES),
    family("glm-4-5v", SWITCH, SEES),
    family("glm-4", SWITCH, BLIND),
    // MiniMax
    family("minimax-m4", LOW_TO_MAX, SEES),
    family("minimax-m3-1", LOW_TO_MAX, SEES),
    family("minimax-m3", SWITCH, SEES),
    family("minimax-m2", FIXED, BLIND),
    // Alibaba
    family("qwen4", &[Off, Low, High, Xhigh], SEES),
    family("qwen3-8-2-4t", &[Low, Medium, Xhigh], BLIND),
    family("qwen3-8", &[Off, Low, Medium, Xhigh], SEES),
    family("qwen3-7-max-2026-06-08", SWITCH, SEES),
    family("qwen3-7-max", SWITCH, BLIND),
    family("qwen3-7", SWITCH, SEES),
    family("qwen3-6-flash", &[Off, Low, Medium, Xhigh], SEES),
    family("qwen3-6-max", SWITCH, None),
    family("qwen3-6", SWITCH, SEES),
    family("qwen3-5", SWITCH, SEES),
    family("qwen3-vl", SWITCH, SEES),
    family("qwen3-max", SWITCH, BLIND),
    family("qwen3-coder", FIXED, BLIND),
    family("qwen3", SWITCH, None),
    family("qwen-plus", SWITCH, BLIND),
    family("qwen-flash", SWITCH, BLIND),
    family("qwen-turbo", SWITCH, BLIND),
    family("qwen-max", FIXED, BLIND),
    family("qwen-vl", FIXED, SEES),
    family("qwq", FIXED, BLIND),
    // xAI
    family("grok-4-7", LOW_TO_XHIGH, SEES),
    family("grok-4-6", LOW_TO_XHIGH, SEES),
    family("grok-4-5", LOW_TO_HIGH, SEES),
    family("grok-4-3", &[Off, Low, Medium], SEES),
];

/// How much a model can be asked to think. Nothing if nobody knows, and empty if there is no choice.
pub(crate) fn efforts(model: &str) -> Option<Vec<Effort>> {
    let name = plain(model);
    let family = find(&name)?;
    // Of some families there is one model for either way.
    let is_fixed = ["-thinking", "-instruct", "-chat"].iter().any(|end| name.contains(end));
    let is_switch = family.efforts == Some(SWITCH) || name.starts_with("gpt-");
    if is_fixed && is_switch { Some(Vec::new()) } else { family.efforts.map(<[Effort]>::to_vec) }
}

/// Whether a model understands images. Nothing if nobody knows.
pub(crate) fn sees(model: &str) -> Option<bool> {
    find(&plain(model))?.sees
}

/// Whether a model of Alibaba can keep to a form while it thinks. The others refuse the whole request.
pub(crate) fn thinks_in_form(model: &str) -> bool {
    let name = plain(model);
    let can = ["qwen4", "qwen3-8", "qwen3-7", "qwen3-coder", "qwen-long"];
    !name.starts_with("qwen") || can.iter().any(|start| name.starts_with(start))
}

/// Whether a model translates as well without thinking, which has been measured with thirty screens. With a little thought
/// it takes half as long again, now and then ten times as long, and shortens what need not be short.
pub(crate) fn needs_no_thought(model: &str) -> bool {
    plain(model).starts_with("deepseek")
}

/// Whether a model is known to be younger than those that can only write a few pages.
pub(crate) fn is_young(model: &str) -> bool {
    find(&plain(model)).is_some_and(|family| family.efforts.is_some_and(|efforts| !efforts.is_empty()))
}

fn find(name: &str) -> Option<&'static Family> {
    let is_start =
        |family: &&Family| name.strip_prefix(family.start).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'));
    FAMILIES.iter().find(is_start)
}

/// A name without its company, its region, its variant and its way of writing versions: `Qwen/Qwen3.8-Max:free` is
/// `qwen3-8-max`.
fn plain(name: &str) -> String {
    let name = name.trim().to_ascii_lowercase();
    let name = name.rsplit('/').next().unwrap_or_default();
    let name = name.split([':', '@']).next().unwrap_or_default().replace(['.', '_', ' '], "-");
    // As in `eu.anthropic.claude-sonnet-5`.
    name.find("claude").map_or(name.clone(), |start| name[start..].to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_written_in_many_ways() {
        for (name, expected) in [
            ("Qwen/Qwen3.8-Max:free", "qwen3-8-max"),
            ("eu.anthropic.claude-sonnet-5@20260101", "claude-sonnet-5"),
            ("models/gemini-3.5-flash", "gemini-3-5-flash"),
            (" GPT-5.5 ", "gpt-5-5"),
            ("", ""),
        ] {
            assert_eq!(plain(name), expected);
        }
    }

    #[test]
    fn every_model_gets_its_own_levels() {
        for (model, levels) in [
            ("gpt-6.3-astra", LOW_TO_MAX),
            ("gpt-6.1-sol", LOW_TO_MAX),
            ("gpt-6.1-terra", OFF_TO_MAX),
            ("gpt-6-luna-2026-09-01", OFF_TO_MAX),
            ("gpt-5.6-terra", OFF_TO_MAX),
            ("gpt-5.5", OFF_TO_XHIGH),
            ("gpt-5.4-mini", OFF_TO_XHIGH),
            ("gpt-5.4-pro", MEDIUM_TO_XHIGH),
            ("gpt-5-mini", MINIMAL_TO_HIGH),
            ("gpt-5-chat-latest", FIXED),
            ("gpt-4.1-mini", FIXED),
            ("gpt-4o-mini", FIXED),
            ("o4-mini", LOW_TO_HIGH),
            ("claude-opus-5-6", LOW_TO_MAX),
            ("anthropic/claude-opus-4.5", OFF_TO_HIGH),
            ("claude-haiku-5-5", OFF_TO_MAX),
            ("claude-haiku-4-5-20251001", SWITCH),
            ("claude-3-5-haiku-20241022", FIXED),
            ("claude-saga-6", LOW_TO_MAX),
            ("gemini-4-neon", LOW_TO_XHIGH),
            ("gemini-3.5-flash-lite", MINIMAL_TO_HIGH),
            ("gemini-3.7-flash", LOW_TO_HIGH),
            ("gemini-4-argon", LOW_TO_HIGH),
            ("gemini-flash-latest", LOW_TO_HIGH),
            ("gemini-2.5-flash", FIXED),
            ("gemini-2.5-flash-lite", OFF_TO_HIGH),
            ("deepseek-flash", OFF_LOW_HIGH_MAX),
            ("deepseek-ai/DeepSeek-V3.2", SWITCH),
            ("deepseek-reasoner", FIXED),
            ("kimi-k3.2-flash", LOW_TO_MAX),
            ("kimi-k3.1-pro-highspeed", LOW_HIGH_MAX),
            ("kimi-k2.6", SWITCH),
            ("kimi-k2-thinking", FIXED),
            ("glm-5.3-flashx", LOW_HIGH_MAX),
            ("glm-4.7", SWITCH),
            ("MiniMax-M4-Highspeed", LOW_TO_MAX),
            ("MiniMax-M3", SWITCH),
            ("qwen3.8-flash", &[Off, Low, Medium, Xhigh]),
            ("qwen3-235b-a22b-thinking-2507", FIXED),
            ("Qwen3-8B", SWITCH),
            ("grok-4.7", LOW_TO_XHIGH),
        ] {
            assert_eq!(efforts(model).as_deref(), Some(levels), "{model}");
        }
        for model in ["llama-4", "gpt-7", "deepseekish", "", "o5", "gemma4"] {
            assert_eq!(efforts(model), None, "{model}");
        }
    }

    #[test]
    fn some_only_read() {
        for (model, expected) in [
            ("deepseek-flash", SEES),
            ("deepseek-v4-pro", BLIND),
            ("glm-5.3", BLIND),
            ("glm-5.3-flash", SEES),
            ("glm-4.6v", SEES),
            ("kimi-k2-0905-preview", BLIND),
            ("qwen3-max", BLIND),
            ("qwen3.8-2.4t-a95b", BLIND),
            ("qwen3.7-max", BLIND),
            ("qwen3.7-max-2026-06-08", SEES),
            ("deepseek-v4-flash", None),
            ("gpt-4", None),
            ("llama-4", None),
        ] {
            assert_eq!(sees(model), expected, "{model}");
        }
    }

    #[test]
    fn no_family_hides_another_one() {
        for (index, family) in FAMILIES.iter().enumerate() {
            let hidden = FAMILIES[..index].iter().find(|earlier| {
                family.start.strip_prefix(earlier.start).is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
            });
            assert!(hidden.is_none(), "{} is never found behind {}", family.start, hidden.unwrap().start);
            let efforts = family.efforts.unwrap_or_default();
            assert!(efforts.is_sorted(), "{}", family.start);
        }
    }
}
