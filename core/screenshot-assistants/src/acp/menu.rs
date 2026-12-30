//! What may be chosen in a conversation: the models that there are, and how hard the one in use can think. DSH and Qwen
//! tell it when a conversation begins, and again with every change.

use serde_json::Value;

use crate::Effort;

/// One model, in the words of the assistant.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    /// What the assistant wants to hear if it is chosen.
    pub value: String,
    pub name: String,
    /// Which of its groups it is in, if there are any.
    pub group: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Menu {
    pub offers: Vec<Offer>,
    /// The one in use.
    pub model: String,
    /// The word of the assistant for how hard that one thinks at the moment.
    pub effort: String,
    /// Those of its efforts that have a name here, with its own word for each.
    words: Vec<(Effort, String)>,
}

impl Menu {
    /// `None` if there is no list of models.
    pub fn read(answer: &Value) -> Option<Self> {
        let option = |id: &str| answer["configOptions"].as_array()?.iter().find(|option| option["id"] == id);
        let now = |option: &Value| option["currentValue"].as_str().unwrap_or_default().to_owned();
        let models = option("model")?;
        let efforts = option("reasoning_effort");
        let words = efforts.and_then(|option| option["options"].as_array()).into_iter().flatten();
        let words = words.filter_map(|option| {
            let word = option["value"].as_str()?;
            Some((effort(word)?, word.to_owned()))
        });
        Some(Self {
            offers: offers(&models["options"], None),
            model: now(models),
            effort: efforts.map(now).unwrap_or_default(),
            words: words.collect(),
        })
    }

    /// How hard the model in use can think.
    pub fn efforts(&self) -> Vec<Effort> {
        self.words.iter().map(|(effort, _)| *effort).collect()
    }

    /// How hard it thinks at the moment, if that has a name here.
    pub fn now(&self) -> Option<Effort> {
        effort(&self.effort)
    }

    pub fn word(&self, effort: Effort) -> Option<&str> {
        self.words.iter().find(|(known, _)| *known == effort).map(|(_, word)| &**word)
    }
}

fn offers(list: &Value, group: Option<&str>) -> Vec<Offer> {
    let mut all = Vec::new();
    for option in list.as_array().into_iter().flatten() {
        if let Some(value) = option["value"].as_str() {
            let name = option["name"].as_str().unwrap_or_default().into();
            all.push(Offer { value: value.into(), name, group: group.map(Into::into) });
        } else if group.is_none() {
            all.extend(offers(&option["options"], option["group"].as_str().or(Some(""))));
        }
    }
    all
}

/// DSH calls it `off` when a model does not think, and Qwen `none`.
fn effort(word: &str) -> Option<Effort> {
    if word == "none" { Some(Effort::Off) } else { Effort::named(word) }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Effort::*;

    fn efforts(now: &str, all: &[&str]) -> Value {
        let options: Vec<_> = all.iter().map(|value| json!({"value": value, "name": "…"})).collect();
        json!({"id": "reasoning_effort", "currentValue": now, "options": options})
    }

    #[test]
    fn in_groups_or_without() {
        let models = json!({"id": "model", "currentValue": "[\"a\",\"x\"]", "options": [
            {"group": "a", "name": "A", "options": [{"value": "[\"a\",\"x\"]", "name": "X"}, {"value": "[\"a\",\"y\"]"}]},
            {"group": "b", "name": "B", "options": [{"value": "[\"b\",\"x\"]", "name": "X"}]}]});
        let mode = json!({"id": "mode", "currentValue": "auto"});
        let all = efforts("high", &["off", "low", "high", "max"]);
        let menu = Menu::read(&json!({"configOptions": [mode, models, all]})).unwrap();
        let short: Vec<_> = menu.offers.iter().map(|o| (&*o.value, &*o.name, o.group.as_deref())).collect();
        let wanted =
            [("[\"a\",\"x\"]", "X", Some("a")), ("[\"a\",\"y\"]", "", Some("a")), ("[\"b\",\"x\"]", "X", Some("b"))];
        assert_eq!(short, wanted);
        assert_eq!(
            (&*menu.model, menu.efforts(), menu.now()),
            ("[\"a\",\"x\"]", vec![Off, Low, High, Max], Some(High))
        );

        let models =
            json!({"id": "model", "currentValue": "q(openai)", "options": [{"value": "q(openai)", "name": "q"}]});
        let menu =
            Menu::read(&json!({"configOptions": [models, efforts("none", &["none", "low", "beyond"])]})).unwrap();
        assert_eq!((menu.offers[0].group.clone(), menu.efforts(), menu.now()), (None, vec![Off, Low], Some(Off)));
        assert_eq!([menu.word(Off), menu.word(Low), menu.word(High)], [Some("none"), Some("low"), None]);
    }

    #[test]
    fn a_menu_that_is_none() {
        for answer in [json!(null), json!({"configOptions": 7}), json!({"configOptions": [{"id": "mode"}, 7]})] {
            assert_eq!(Menu::read(&answer), None, "{answer}");
        }
        let odd = json!([7, {"name": "x"}, {"group": 7, "options": [{"options": [{"value": "deep"}]}]}]);
        let menu = Menu::read(&json!({"configOptions": [{"id": "model", "options": odd}]})).unwrap();
        assert_eq!((menu.offers.len(), menu.efforts().len(), menu.now()), (0, 0, None));
    }
}
