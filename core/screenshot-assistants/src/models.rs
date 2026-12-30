//! What an assistant can think with, and what of it is used: what the user has chosen, or else a quick one, because
//! somebody is waiting. The wishes for that are in `wishes.json`. What counts is what the assistant says it has, so a
//! list that has grown old still finds something.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use crate::{Assistant, Effort, Kind, Trouble};

/// Characters that the name of a model may have.
const LONGEST: usize = 80;
/// The same for what tells it from all others, which may begin with the address where it is.
const LONGEST_ID: usize = 200;
/// More than so many is no list to choose from.
const MOST: usize = 100;
/// How hard it thinks as long as nobody has chosen. A translation needs no more, and every step up is a longer wait.
pub(crate) const USUAL: Effort = Effort::Low;

/// One that an assistant has.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Model {
    pub id: String,
    pub name: String,
    /// From little to much. Empty if there is nothing to choose.
    pub efforts: Vec<Effort>,
    /// What it does by itself, as far as anybody knows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<Effort>,
    /// Who offers it, if the assistant has more than one way.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    /// Every word of it costs money, and some of these are not even at the company of the assistant. So only the user
    /// chooses them.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub paid: bool,
    /// It can be shown a picture.
    #[serde(skip)]
    pub(crate) sees: bool,
}

impl Model {
    /// As an assistant lists it. `None` if that is not the name of a model.
    pub(crate) fn listed(id: &str, name: &str, mut efforts: Vec<Effort>, effort: Option<Effort>) -> Option<Self> {
        if !is_name(id) {
            return None;
        }
        efforts.sort();
        efforts.dedup();
        let name = shown(name).unwrap_or_else(|| id.into());
        let effort = effort.filter(|effort| efforts.contains(effort));
        Some(Self { id: id.into(), name, effort, efforts, by: None, paid: false, sees: false })
    }

    pub(crate) fn by(self, whose: &str, paid: bool) -> Self {
        Self { by: shown(whose), paid, ..self }
    }

    pub(crate) fn seeing(self, sees: bool) -> Self {
        Self { sees, ..self }
    }
}

/// What an assistant wrote, as it may be shown.
fn shown(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).take(LONGEST).collect();
    Some(text.trim()).filter(|text| !text.is_empty()).map(Into::into)
}

/// A model and how hard it is to think. Without an effort it does what it does by itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pick {
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    effort: Option<Effort>,
}

impl Pick {
    /// There is no other way to make one, because it may end up on a command line.
    pub fn new(model: &str, effort: Option<Effort>) -> Option<Self> {
        is_name(model).then(|| Self { model: model.into(), effort })
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    pub fn effort(&self) -> Option<Effort> {
        self.effort
    }
}

fn is_name(id: &str) -> bool {
    let is_usual = |byte: u8| byte.is_ascii_alphanumeric() || b"._:/[]-".contains(&byte);
    (1..=LONGEST_ID).contains(&id.len()) && !id.starts_with('-') && id.bytes().all(is_usual)
}

#[derive(Deserialize)]
struct Wishes {
    codex: Vec<Wish>,
    agy: Vec<Wish>,
    dsh: Vec<Wish>,
    qwen: Vec<Wish>,
    /// Parts of names that light models tend to have.
    light: Vec<String>,
}

/// A model, and how hard it is to think if it is used.
#[derive(Deserialize)]
#[serde(from = "Wished")]
struct Wish {
    model: String,
    effort: Effort,
}

/// Mostly just the name.
#[derive(Deserialize)]
#[serde(untagged)]
enum Wished {
    Usual(String),
    Own { model: String, effort: Effort },
}

impl From<Wished> for Wish {
    fn from(wished: Wished) -> Self {
        let (model, effort) = match wished {
            Wished::Usual(model) => (model, USUAL),
            Wished::Own { model, effort } => (model, effort),
        };
        Self { model, effort }
    }
}

static WISHES: LazyLock<Wishes> =
    LazyLock::new(|| serde_json::from_str(include_str!("wishes.json")).expect("wishes.json is checked by a test"));

fn wishes(assistant: Assistant) -> &'static [Wish] {
    match assistant {
        Assistant::Codex => &WISHES.codex,
        Assistant::Agy => &WISHES.agy,
        Assistant::Dsh => &WISHES.dsh,
        Assistant::Qwen => &WISHES.qwen,
    }
}

/// All that an assistant has, as far as anybody knows.
#[derive(Clone, Debug)]
pub(crate) struct Shelf {
    assistant: Assistant,
    models: Vec<Model>,
    /// It has not told, so there may be others, which are taken to know every effort.
    is_guessed: bool,
}

impl Shelf {
    /// It has told all there is. `None` when nothing of that may be used.
    pub fn told(assistant: Assistant, models: impl IntoIterator<Item = Model>) -> Option<Self> {
        // AGY also offers models of other companies. The user has agreed to Google, and to nobody else.
        let ours = models.into_iter().filter(|model| assistant != Assistant::Agy || model.id.starts_with("gemini"));
        let models: Vec<_> = ours.take(MOST).collect();
        if models.is_empty() { None } else { Some(Self { assistant, models, is_guessed: false }) }
    }

    /// It has not answered.
    pub fn guessed(assistant: Assistant) -> Self {
        Self { assistant, models: Vec::new(), is_guessed: true }
    }

    pub fn models(&self) -> &[Model] {
        &self.models
    }

    /// What is used: what the user has chosen, or a quick one if that is gone.
    pub fn pick(&self, chosen: Option<&Pick>) -> Result<Pick, Trouble> {
        let found = chosen.and_then(|pick| self.has(pick)).or_else(|| self.quick());
        found.ok_or_else(|| Trouble::new(Kind::Model, "choice"))
    }

    /// Whether a picture may go along. One that is not in the list is not trusted with it.
    pub fn sees(&self, pick: &Pick) -> bool {
        self.find(&pick.model).is_some_and(|model| model.sees)
    }

    fn find(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|model| model.id == id)
    }

    fn has(&self, wanted: &Pick) -> Option<Pick> {
        let effort = match self.find(&wanted.model) {
            Some(model) => wanted.effort.map_or(model.effort, |effort| effort.among(&model.efforts)),
            // It has not said that it can do without thinking.
            None if self.is_guessed => Some(wanted.effort.unwrap_or(USUAL).max(Effort::Minimal)),
            None => return None,
        };
        Some(Pick { model: wanted.model.clone(), effort })
    }

    /// What somebody has wished for, or else what sounds light, or else the first one. `None` if all of them cost
    /// money.
    pub fn quick(&self) -> Option<Pick> {
        let wishes = wishes(self.assistant);
        // One that nobody has wished for thinks as hard as the first of those that somebody has.
        let usual = wishes.first().map_or(USUAL, |wish| wish.effort);
        if self.is_guessed {
            return Some(Pick { model: wishes.first()?.model.clone(), effort: Some(usual) });
        }
        let (model, effort) = self.best(wishes)?;
        Some(Pick { model: model.id.clone(), effort: effort.unwrap_or(usual).among(&model.efforts) })
    }

    /// Also returns how hard somebody has wished it to think.
    fn best(&self, wishes: &[Wish]) -> Option<(&Model, Option<Effort>)> {
        let mut free = self.models.iter().filter(|model| !model.paid);
        let wished = |wish: &Wish| Some((free.clone().find(|model| model.id == wish.model)?, Some(wish.effort)));
        let is_light = |model: &&Model| WISHES.light.iter().any(|part| model.id.contains(part.as_str()));
        wishes
            .iter()
            .find_map(wished)
            .or_else(|| Some((free.clone().find(is_light)?, None)))
            .or_else(|| Some((free.next()?, None)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Effort::*;

    const STEPS: [Effort; 4] = [Low, Medium, High, Max];

    fn shelf(assistant: Assistant, ids: &[&str]) -> Option<Shelf> {
        let all = ids.iter().filter_map(|id| Model::listed(id, &id.to_uppercase(), STEPS.to_vec(), Some(Medium)));
        Shelf::told(assistant, all)
    }

    fn quick(assistant: Assistant, ids: &[&str]) -> Option<String> {
        shelf(assistant, ids).map(|shelf| shelf.pick(None).unwrap().model)
    }

    fn pick(model: &str, effort: Option<Effort>) -> Pick {
        Pick::new(model, effort).unwrap()
    }

    #[test]
    fn wishes_first_then_what_there_is() {
        for (ids, wanted) in [
            (&["gpt-6.3-astra", "gpt-6-luna"][..], Some("gpt-6-luna")),
            (&["gpt-9-big", "gpt-9-luna"], Some("gpt-9-luna")),
            (&["gpt-9-big", "gpt-9-large"], Some("gpt-9-big")),
            (&[], None),
        ] {
            assert_eq!(quick(Assistant::Codex, ids).as_deref(), wanted);
        }
    }

    #[test]
    fn agy_never_picks_another_company() {
        let ids = ["claude-opus-5-5", "gemini-9-fast"];
        assert_eq!(quick(Assistant::Agy, &ids).unwrap(), "gemini-9-fast");
        assert_eq!(shelf(Assistant::Agy, &ids).unwrap().models().len(), 1);
        assert_eq!(quick(Assistant::Agy, &["claude-opus-5-5", "gpt-9-mini"]), None);
        let chosen = pick("claude-opus-5-5", Some(High));
        let used = shelf(Assistant::Agy, &ids).unwrap().pick(Some(&chosen)).unwrap();
        assert_eq!(used.model(), "gemini-9-fast", "not even when asked to");
    }

    /// DSH as it lists them: the first word says who pays.
    fn dsh(ids: &[&str]) -> Shelf {
        let all = ids.iter().filter_map(|id| {
            let model = Model::listed(id, "", vec![High, Off, Low, Max], Some(High))?;
            Some(model.by("…", id.starts_with("deepseek-official")))
        });
        Shelf::told(Assistant::Dsh, all).unwrap()
    }

    #[test]
    fn a_wish_may_say_how_hard_to_think() {
        let shelf = dsh(&["deepseek-official/deepseek-flash", "deepseek-account/deepseek-flash"]);
        assert_eq!(shelf.quick(), Some(pick("deepseek-account/deepseek-flash", Some(Off))));
        let later = dsh(&["deepseek-account/deepseek-v9-pro", "deepseek-account/deepseek-v9-flash"]).quick();
        assert_eq!(later, Some(pick("deepseek-account/deepseek-v9-flash", Some(Off))), "one that nobody knows yet");
        let plain = Model::listed("gpt-6-luna", "", vec![], None);
        let plain = Shelf::told(Assistant::Codex, plain).unwrap().quick();
        assert_eq!(plain, Some(pick("gpt-6-luna", None)), "there is nothing to choose");
    }

    #[test]
    fn what_costs_money_is_only_chosen_by_the_user() {
        let paid = ["deepseek-official/deepseek-flash", "deepseek-official/deepseek-v4-pro"];
        let shelf = dsh(&[paid[0], paid[1], "deepseek-account/deepseek-v4-pro"]);
        let free = pick("deepseek-account/deepseek-v4-pro", Some(Off));
        assert_eq!(shelf.quick(), Some(free), "even if a wish costs money");
        assert_eq!(shelf.pick(Some(&pick(paid[0], Some(Max)))), Ok(pick(paid[0], Some(Max))));
        for chosen in [None, Some(pick("deepseek-account/deepseek-flash", Some(Off)))] {
            let trouble = dsh(&paid).pick(chosen.as_ref()).unwrap_err();
            assert_eq!((trouble.kind, &*trouble.code), (Kind::Model, "choice"), "there is nothing else");
        }
    }

    #[test]
    fn what_was_chosen_holds() {
        let shelf = shelf(Assistant::Codex, &["gpt-6.3-astra", "gpt-6-luna", "gpt-6-sol"]).unwrap();
        let uses = |model, effort| shelf.pick(Some(&pick(model, effort))).unwrap();
        assert_eq!(uses("gpt-6-sol", Some(High)), pick("gpt-6-sol", Some(High)));
        assert_eq!(uses("gpt-6-sol", Some(Xhigh)).effort(), Some(High), "the next lower one");
        assert_eq!(uses("gpt-6-sol", Some(Minimal)).effort(), Some(Low), "or the lowest");
        assert_eq!(uses("gpt-6-sol", None).effort(), Some(Medium), "what it does by itself");
        assert_eq!(uses("gpt-5-gone", Some(Max)), pick("gpt-6-luna", Some(Low)), "one that is gone");
    }

    #[test]
    fn one_that_did_not_answer_is_taken_at_its_word() {
        let shelf = Shelf::guessed(Assistant::Codex);
        assert!(shelf.models().is_empty());
        assert_eq!(shelf.quick(), Some(pick("gpt-6-luna", Some(Low))));
        assert_eq!(shelf.pick(Some(&pick("gpt-7", Some(Xhigh)))), Ok(pick("gpt-7", Some(Xhigh))));
        assert_eq!(shelf.pick(Some(&pick("gpt-7", Some(Off)))), Ok(pick("gpt-7", Some(Minimal))));
    }

    #[test]
    fn only_what_can_be_a_name() {
        for good in ["gpt-6.3-astra", "a/b:0", "x[1m]", "a_b", "7", &"x".repeat(LONGEST_ID)] {
            assert!(Pick::new(good, None).is_some(), "{good}");
        }
        let long = "x".repeat(LONGEST_ID + 1);
        for bad in ["", "-m", "--model", "a b", "a\nb", "a;b", "$(x)", "`x`", "模型", "a'b", "a=b", &long] {
            assert!(Pick::new(bad, None).is_none() && Model::listed(bad, "x", vec![], None).is_none(), "{bad:?}");
        }
    }

    #[test]
    fn names_are_shown_without_anything_strange() {
        let name = |name: &str| Model::listed("a", name, vec![], None).unwrap().name;
        assert_eq!([name(" A\u{7} b\n"), name("\n"), name("")], ["A b", "a", "a"]);
        assert_eq!(name(&"長".repeat(500)).chars().count(), LONGEST);
    }

    #[test]
    fn every_wish_can_be_a_name() {
        for assistant in Assistant::ALL {
            assert!(!wishes(assistant).is_empty());
            assert!(wishes(assistant).iter().all(|wish| is_name(&wish.model)));
        }
    }
}
