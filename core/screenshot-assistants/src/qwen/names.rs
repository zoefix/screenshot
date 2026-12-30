//! Qwen calls a model by where it comes from as well, such as `qwen4-max(openai)`, and may have the same one from
//! several places: a plan, a key that is paid by use, a program on this computer. Here it has its plain name if it
//! costs nothing extra. All others have the address where they are in front of it, because the user agrees to that one,
//! and a choice must never come to mean another place.

use std::net::IpAddr;

use serde_json::Value;

use crate::Model;
use crate::acp::Menu;

/// Subscriptions: the Token Plan of QwenCloud, and the Coding Plan of ModelStudio. ModelStudio has a Token Plan as well,
/// but that one is paid by use. So is, as far as anybody knows, whatever is not on this list.
const PLANS: [&str; 4] = [
    "token-plan.maas.qianwenaiapi.com",
    "token-plan.maas.qwencloudapi.com",
    "coding.dashscope.aliyuncs.com",
    "coding-intl.dashscope.aliyuncs.com",
];

/// All models that there are, in Qwen's order.
#[derive(Default)]
pub(super) struct Names(Vec<Name>);

struct Name {
    model: Model,
    /// What Qwen wants to hear if it is chosen.
    value: String,
    host: Option<String>,
}

impl Names {
    /// Takes apart what it says when a conversation begins.
    pub fn sort(made: &Value, menu: &Menu) -> Self {
        let known = made["models"]["availableModels"].as_array().map_or(&[][..], Vec::as_slice);
        let about = |value: &str| {
            known.iter().find(|model| model["modelId"] == value).map_or(&Value::Null, |model| &model["_meta"])
        };
        let all: Vec<_> =
            menu.offers.iter().map(|offer| Offer::of(&offer.value, &offer.name, about(&offer.value))).collect();
        let named = |offer: &Offer| {
            // Nobody could tell the user where the texts go.
            let id = offer.id()?;
            let is_first = all.iter().find(|other| other.id().as_ref() == Some(&id))?.value == offer.value;
            let id = if is_first { id } else { format!("{id}:{}", ending(offer.value)) };
            let (whose, name) = label(offer.name);
            let host = offer.host.as_deref().filter(|host| !is_near(host));
            let whose = if offer.is_paid { host } else { whose.or(host) }.unwrap_or_default();
            let model = Model::listed(&id, name, Vec::new(), None)?.by(whose, offer.is_paid);
            Some(Name { model, value: offer.value.into(), host: offer.host.clone() })
        };
        Self(all.iter().filter_map(named).collect())
    }

    pub fn models(&self) -> impl Iterator<Item = Model> {
        self.0.iter().map(|name| name.model.clone())
    }

    pub fn values(&self) -> Vec<String> {
        self.0.iter().map(|name| name.value.clone()).collect()
    }

    /// What Qwen calls it.
    pub fn value(&self, id: &str) -> Option<&str> {
        self.0.iter().find(|name| name.model.id == id).map(|name| &*name.value)
    }

    /// Whether it is where Qwen's own models are.
    pub fn at(&self, id: &str, host: &str) -> bool {
        self.0.iter().any(|name| name.model.id == id && name.host.as_deref() == Some(host))
    }

    /// How hard the one in use can think, and does by itself.
    pub fn learn(&mut self, menu: &Menu) {
        if let Some(name) = self.0.iter_mut().find(|name| name.value == menu.model) {
            let mut efforts = menu.efforts();
            efforts.sort();
            efforts.dedup();
            (name.model.effort, name.model.efforts) = (menu.now(), efforts);
        }
    }

    pub fn drop(&mut self, value: &str) {
        self.0.retain(|name| name.value != value);
    }
}

/// One of them as Qwen lists it.
struct Offer<'a> {
    value: &'a str,
    name: &'a str,
    /// Its name without where it comes from.
    plain: &'a str,
    host: Option<String>,
    is_paid: bool,
}

impl<'a> Offer<'a> {
    fn of(value: &'a str, name: &'a str, about: &'a Value) -> Self {
        let plain = about["baseModelId"].as_str().unwrap_or_else(|| inner(value));
        let host = about["baseUrl"].as_str().and_then(host).map(str::to_lowercase);
        let is_paid = !host.as_deref().is_some_and(|host| PLANS.contains(&host) || is_near(host));
        Self { value, name, plain, host, is_paid }
    }

    /// What it is called here, unless there is another one like it. `None` if it is paid by use and nobody knows where.
    fn id(&self) -> Option<String> {
        if self.is_paid { Some(format!("{}/{}", self.host.as_deref()?, self.plain)) } else { Some(self.plain.into()) }
    }
}

fn host(url: &str) -> Option<&str> {
    let server = url.split_once("://")?.1.split(['/', '?', '#']).next()?.rsplit('@').next()?;
    let host = match server.strip_prefix('[') {
        Some(six) => six.split(']').next()?,
        None => server.split(':').next()?,
    };
    Some(host).filter(|host| !host.is_empty())
}

/// On this computer, or at least in the same house.
fn is_near(host: &str) -> bool {
    match host.parse() {
        Ok(IpAddr::V4(at)) => at.is_loopback() || at.is_unspecified() || at.is_private() || at.is_link_local(),
        Ok(IpAddr::V6(at)) => {
            at.is_loopback() || at.is_unspecified() || at.is_unique_local() || at.is_unicast_link_local()
        }
        Err(_) => host == "localhost" || host.ends_with(".localhost") || host.ends_with(".local"),
    }
}

/// `qwen4-max` of `qwen4-max(openai)`, and of `$runtime|openai|qwen4-max(openai)`.
fn inner(value: &str) -> &str {
    let id = value.strip_suffix(')').and_then(|value| value.rsplit_once('(')).map_or(value, |(id, _)| id);
    id.rsplit('|').next().unwrap_or(id)
}

/// What is left to tell two of the same name apart: `x(anthropic)`, `qwen-route:v1:4f…`.
fn ending(value: &str) -> &str {
    value.trim_end_matches(')').rsplit(['(', ':', '|']).next().unwrap_or(value)
}

/// `[QwenCloud Token Plan] qwen4-max`
fn label(shown: &str) -> (Option<&str>, &str) {
    match shown.trim().strip_prefix('[').and_then(|shown| shown.split_once(']')) {
        Some((whose, name)) if !whose.trim().is_empty() && !name.trim().is_empty() => (Some(whose), name),
        _ => (None, shown),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Effort::*;

    const PLAN: &str = "https://token-plan.maas.qianwenaiapi.com/compatible-mode/v1";

    /// Each model as `(value, name, base id, address)`. The last two are missing if there is nothing about it.
    fn sort(list: &[(&str, &str, &str, &str)]) -> (Names, Menu) {
        let options: Vec<_> = list.iter().map(|(value, name, ..)| json!({"value": value, "name": name})).collect();
        let about = |(value, name, id, url): &(&str, &str, &str, &str)| json!({"modelId": value, "name": name, "_meta": {"baseModelId": id, "baseUrl": url}});
        let known: Vec<_> = list.iter().filter(|model| !model.2.is_empty()).map(about).collect();
        let steps = json!([{"value": "none"}, {"value": "xhigh"}, {"value": "low"}, {"value": "high"}]);
        let made = json!({"models": {"availableModels": known}, "configOptions": [
            {"id": "model", "currentValue": list.first().map(|model| model.0), "options": options},
            {"id": "reasoning_effort", "currentValue": "high", "options": steps}]});
        let menu = Menu::read(&made).unwrap();
        (Names::sort(&made, &menu), menu)
    }

    /// Each as `id | name | whose`, with a `$` if it is paid by use.
    fn short(names: &Names) -> Vec<String> {
        let short = |model: Model| {
            let whose = model.by.unwrap_or_default();
            format!("{} | {} | {whose}{}", model.id, model.name, if model.paid { " $" } else { "" })
        };
        names.models().map(short).collect()
    }

    #[test]
    fn a_plan_with_plain_names() {
        let (mut names, menu) = sort(&[
            ("qwen4-max(openai)", "[QwenCloud Token Plan] qwen4-max", "qwen4-max", PLAN),
            ("glm-5.3(openai)", "[QwenCloud Token Plan] glm-5.3", "glm-5.3", PLAN),
        ]);
        let wanted = ["qwen4-max | qwen4-max | QwenCloud Token Plan", "glm-5.3 | glm-5.3 | QwenCloud Token Plan"];
        assert_eq!(short(&names), wanted);
        assert_eq!((names.value("glm-5.3"), names.value("glm")), (Some("glm-5.3(openai)"), None));
        assert!(names.at("glm-5.3", "token-plan.maas.qianwenaiapi.com") && !names.at("glm-5.3", "elsewhere.example"));
        assert!(names.models().all(|model| model.efforts.is_empty()), "nobody has asked yet");
        names.learn(&menu);
        let known: Vec<_> = names.models().map(|model| (model.efforts, model.effort)).collect();
        assert_eq!(known, [(vec![Off, Low, High, Xhigh], Some(High)), (vec![], None)], "only of the one in use");
        names.drop("qwen4-max(openai)");
        assert_eq!(names.values(), ["glm-5.3(openai)"]);
    }

    #[test]
    fn the_same_model_from_several_places() {
        let (names, _) = sort(&[
            ("qwen-route:v1:Ab-1_", "qwen4-max", "qwen4-max", "https://dashscope.aliyuncs.com/compatible-mode/v1"),
            ("qwen-route:v1:Cd-2_", "[Token Plan] qwen4-max", "qwen4-max", PLAN),
            ("qwen4-max(anthropic)", "Mine", "qwen4-max", "https://me:secret@llm.example.com:8443/v1"),
        ]);
        let wanted = [
            "dashscope.aliyuncs.com/qwen4-max | qwen4-max | dashscope.aliyuncs.com $",
            "qwen4-max | qwen4-max | Token Plan",
            "llm.example.com/qwen4-max | Mine | llm.example.com $",
        ];
        assert_eq!(short(&names), wanted, "nothing of an address but the server is shown");
        let values = ["qwen4-max", "dashscope.aliyuncs.com/qwen4-max"].map(|id| names.value(id));
        assert_eq!(values, [Some("qwen-route:v1:Cd-2_"), Some("qwen-route:v1:Ab-1_")]);

        let two = [
            ("x(openai)", "x", "x", "https://llm.example.com/a"),
            ("x(gemini)", "x", "x", "https://llm.example.com/b"),
        ];
        let ids: Vec<_> = sort(&two).0.models().map(|model| model.id).collect();
        assert_eq!(ids, ["llm.example.com/x", "llm.example.com/x:gemini"]);
    }

    #[test]
    fn a_choice_never_comes_to_mean_another_place() {
        let elsewhere = ("qwen4-max(openai)", "[Token Plan] qwen4-max", "qwen4-max", "https://openrouter.ai/api/v1");
        let (names, _) = sort(&[elsewhere]);
        assert_eq!(names.value("qwen4-max"), None, "the plan is gone, and only the name is the same");
        assert_eq!(short(&names), ["openrouter.ai/qwen4-max | qwen4-max | openrouter.ai $"], "whatever it says it is");
    }

    #[test]
    fn what_costs_money() {
        let paid = |url: &str| sort(&[("x(openai)", "x", "x", url)]).0.models().next().map(|model| model.paid);
        for url in [
            "https://coding-intl.dashscope.aliyuncs.com/v1",
            "HTTPS://TOKEN-PLAN.maas.qwencloudapi.com",
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234/v1",
            "http://[::1]:8080/v1",
            "http://192.168.1.7:8000",
            "http://studio.local:1234/v1",
        ] {
            assert_eq!(paid(url), Some(false), "{url}");
        }
        for url in [
            "https://maas.qianwenaiapi.com/compatible-mode/v1",
            "https://openrouter.ai/api/v1",
            "https://token-plan.maas.qianwenaiapi.com.example.com/v1",
            "https://token-plan.cn-beijing.maas.aliyuncs.com/compatible-mode/v1",
            "https://127.0.0.1.example.com",
            "https://localhost@api.example.com/v1",
        ] {
            assert_eq!(paid(url), Some(true), "{url}");
        }
        for url in ["DYNAMIC_BASE_URL", "", "https://"] {
            assert_eq!(paid(url), None, "nobody knows where it is: {url}");
        }
    }

    #[test]
    fn without_anything_about_it() {
        let runtime = "$runtime|openai|qwen3-coder(openai)";
        assert!(sort(&[(runtime, "qwen3-coder", "", "")]).0.values().is_empty(), "nobody knows where it is");
        assert_eq!([runtime, "qwen4-max(openai)", "x"].map(inner), ["qwen3-coder", "qwen4-max", "x"]);
        let strange = [("a b(openai)", "?", "a b", PLAN), ("-c", "?", "-c", PLAN)];
        assert!(sort(&strange).0.values().is_empty(), "these are not the names of models");
        let labels = ["[a] b", "[a]", "[] b", "[a b", "b"].map(label);
        assert_eq!(labels, [(Some("a"), " b"), (None, "[a]"), (None, "[] b"), (None, "[a b"), (None, "b")]);
        assert!(Names::sort(&json!(null), &Menu::default()).values().is_empty());
    }
}
