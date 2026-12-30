//! AGY has no word for how hard a model is to think: every step is a model of its own, with the step at the end of its
//! name, such as `gemini-4-neon-xhigh`. Here they become one model with several efforts, and one of those a whole name
//! again.

use serde_json::Value;

use crate::models::USUAL;
use crate::{Effort, Model, Pick};

/// The model, its step, and what AGY calls the two together.
type Whole = (String, Option<Effort>, String);

#[derive(Default)]
pub(super) struct Names(Vec<Whole>);

impl Names {
    /// Takes the list apart. Also returns the models.
    pub fn sort(models: &Value) -> (Self, Vec<Model>) {
        let listed = |model: &Value| {
            Some((model["modelId"].as_str()?.to_owned(), model["name"].as_str().unwrap_or_default().to_owned()))
        };
        let listed: Vec<_> = models["availableModels"].as_array().into_iter().flatten().filter_map(listed).collect();
        let steps =
            |family: &str| listed.iter().filter(|(id, _)| ending(id).is_some_and(|(other, _)| other == family)).count();
        let whole = |id: &str| match ending(id) {
            // These two are also names that models have. Only beside other steps are they one.
            Some((family, Effort::Max | Effort::Ultra)) if steps(family) < 2 => (id.to_owned(), None),
            Some((family, step)) => (family.to_owned(), Some(step)),
            None => (id.to_owned(), None),
        };
        let current = models["currentModelId"].as_str();
        let (mut names, mut all, mut own) = (Vec::<Whole>::new(), Vec::<Model>::new(), None);
        for (id, shown) in &listed {
            let (family, step) = whole(id);
            if names.iter().any(|(other, known, _)| *other == family && *known == step) {
                continue;
            }
            let known = names.iter().filter(|(other, ..)| *other == family).filter_map(|(_, step, _)| *step);
            let steps: Vec<_> = known.chain(step).collect();
            if current == Some(id) {
                own = Some((family.clone(), step));
            }
            let name = if step.is_some() { without(shown) } else { shown };
            let name = all.iter().find(|model| model.id == family).map_or(name, |model| &model.name).to_owned();
            // Without a step at the end it does what it does by itself, and nobody knows what that is.
            let is_plain = step.is_none() || names.iter().any(|(other, step, _)| *other == family && step.is_none());
            let usual = if is_plain { None } else { USUAL.among(&steps) };
            names.push((family.clone(), step, id.clone()));
            let Some(model) = Model::listed(&family, &name, steps, usual) else { continue };
            match all.iter_mut().find(|known| known.id == family) {
                Some(known) => *known = model,
                None => all.push(model),
            }
        }
        if let Some((family, Some(step))) = own
            && let Some(model) = all.iter_mut().find(|model| model.id == family)
        {
            model.effort = Some(step);
        }
        (Self(names), all)
    }

    /// `None` if AGY has not listed exactly this.
    pub fn whole(&self, pick: &Pick) -> Option<&str> {
        let is_it = |(family, step, _): &&Whole| family == pick.model() && *step == pick.effort();
        self.0.iter().find(is_it).map(|(.., id)| &**id)
    }
}

fn ending(id: &str) -> Option<(&str, Effort)> {
    let (family, last) = id.rsplit_once('-').filter(|(family, _)| !family.is_empty())?;
    Some((family, step(last)?))
}

/// The name of a step without the step: `Gemini 4 Neon (Low)`, `Gemini 4 Neon Low`, `gemini-4-neon-low`.
fn without(shown: &str) -> &str {
    let shown = shown.trim();
    if let Some((name, _)) = shown.strip_suffix(')').and_then(|shown| shown.rsplit_once('(')) {
        return name.trim_end();
    }
    match shown.rsplit_once([' ', '-']) {
        Some((name, last)) if step(&last.to_lowercase()).is_some() => name.trim_end(),
        _ => shown,
    }
}

fn step(word: &str) -> Option<Effort> {
    Effort::steps().find(|effort| effort.name() == word)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::Effort::*;

    fn sort(list: &[(&str, &str)], current: &str) -> (Names, Vec<Model>) {
        let all: Vec<_> = list.iter().map(|(id, name)| json!({"modelId": id, "name": name})).collect();
        Names::sort(&json!({"currentModelId": current, "availableModels": all}))
    }

    const LIST: [(&str, &str); 6] = [
        ("gemini-4-neon-low", "Gemini 4 Neon (Low)"),
        ("gemini-4-neon-xhigh", "Gemini 4 Neon (Extra High)"),
        ("gemini-helium-low", "Gemini Helium Low"),
        ("claude-opus-5-5-low", "Claude Opus 5.5 (Low)"),
        ("gemini-4-neon-medium", "Gemini 4 Neon (Medium)"),
        ("gemini-5-flash", "Gemini 5 Flash"),
    ];

    #[test]
    fn one_model_for_all_its_steps() {
        let (names, all) = sort(&LIST, "gemini-4-neon-xhigh");
        let short: Vec<_> = all.iter().map(|m| (&*m.id, &*m.name, &*m.efforts, m.effort)).collect();
        let wanted = [
            ("gemini-4-neon", "Gemini 4 Neon", &[Low, Medium, Xhigh][..], Some(Xhigh)),
            ("gemini-helium", "Gemini Helium", &[Low], Some(Low)),
            ("claude-opus-5-5", "Claude Opus 5.5", &[Low], Some(Low)),
            ("gemini-5-flash", "Gemini 5 Flash", &[], None),
        ];
        assert_eq!(short, wanted);
        let whole = |model, effort| names.whole(&Pick::new(model, effort).unwrap()).map(String::from);
        for (family, efforts) in short.iter().map(|(id, _, efforts, _)| (id, efforts)) {
            for effort in *efforts {
                assert_eq!(whole(family, Some(*effort)), Some(format!("{family}-{}", effort.name())));
            }
        }
        assert_eq!(whole("gemini-5-flash", None).as_deref(), Some("gemini-5-flash"));
        assert_eq!([whole("gemini-4-neon", Some(High)), whole("gemini-4-neon", None)], [None, None]);
    }

    #[test]
    fn a_name_may_end_like_a_step() {
        let short = |list: &[(&str, &str)]| {
            let (names, all) = sort(list, "");
            let whole: Vec<_> = names.0.iter().map(|(_, _, id)| id.clone()).collect();
            let wanted: Vec<_> = list.iter().map(|(id, _)| *id).collect();
            assert_eq!(whole, wanted, "nothing is lost or made up");
            all.into_iter().map(|m| (m.id, m.name, m.efforts.len())).collect::<Vec<_>>()
        };
        let one = |id: &str, name: &str, count| [(id.to_owned(), name.to_owned(), count)];
        assert_eq!(short(&[("gemini-5-ultra", "Gemini 5 Ultra")]), one("gemini-5-ultra", "Gemini 5 Ultra", 0));
        let two = [("gemini-5-ultra-low", "Gemini 5 Ultra (Low)"), ("gemini-5-ultra-max", "")];
        assert_eq!(short(&two), one("gemini-5-ultra", "Gemini 5 Ultra", 2));
        let two = [("gemini-5-low", "Gemini 5 (Low)"), ("gemini-5-max", "Gemini 5 (Max)")];
        assert_eq!(short(&two), one("gemini-5", "Gemini 5", 2));
        assert_eq!(short(&[("gemini-low", "gemini-low")]), one("gemini", "gemini", 1));
        assert_eq!(short(&[("gemini-5-off", "Gemini 5 Off")]), one("gemini-5-off", "Gemini 5 Off", 0));
    }

    #[test]
    fn a_model_with_and_without_a_step() {
        let (plain, high) = (("gemini-5", "Gemini 5"), ("gemini-5-high", "Gemini 5 (High)"));
        for list in [[plain, high], [high, plain]] {
            let (names, all) = sort(&list, "gemini-5");
            assert_eq!((all.len(), &*all[0].efforts, all[0].effort), (1, &[High][..], None));
            assert_eq!(names.whole(&Pick::new("gemini-5", None).unwrap()), Some("gemini-5"));
            assert_eq!(names.whole(&Pick::new("gemini-5", Some(High)).unwrap()), Some("gemini-5-high"));
        }
    }

    #[test]
    fn a_list_that_is_none() {
        let odd = json!({"availableModels": [7, {"name": "x"}, {"modelId": "-low"}, {"modelId": "a b"}]});
        for list in [json!(null), json!({"availableModels": 7}), odd] {
            assert!(Names::sort(&list).1.is_empty(), "{list}");
        }
    }
}
