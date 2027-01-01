//! Tries to reach a service.

use std::collections::HashSet;
use std::time::Instant;

use screenshot_translate::{Block, Inquiry, Kind, Request, inquiry, models, traits};
use screenshot_translation::{ModelAccess, ModelCheck, ModelChoice, ModelProblem, ModelWish};

use super::connection::Connection;
use super::partner::Refusal;
use super::{Asker, Service, Verdict, picture};
use crate::stop::Stop;
use crate::tools::Jpeg;
use crate::web::Web;

/// Pages of a list. Even the longest one has only a few.
const MOST_PAGES: usize = 50;

/// Without a model: whether the service accepts the key, and which models it has. With one: whether that does what it
/// is asked for, and what of it.
pub fn check(access: &ModelAccess, web: &dyn Web, jpeg: Jpeg<'_>, stop: &Stop) -> ModelCheck {
    let Ok(inquiry) = inquiry(&access.way()) else { return failed(ModelProblem::BadAddress) };
    if access.model.is_none() {
        list(&inquiry, Connection { web, access }, stop)
    } else {
        attempt(&inquiry, access.clone(), &Trial { web, jpeg, stop })
    }
}

fn failed(problem: ModelProblem) -> ModelCheck {
    ModelCheck { problem: Some(problem), ..ModelCheck::default() }
}

// The models of a service

fn list(inquiry: &Inquiry, connection: Connection<'_>, stop: &Stop) -> ModelCheck {
    if let Some(Err(refusal)) = inquiry.key.as_ref().map(|key| connection.fetch(key, stop)) {
        return failed(refusal.problem);
    }
    let mut problem = None;
    for first in &inquiry.lists {
        match all_models(first, connection, stop) {
            Ok(models) if models.is_empty() => {}
            Ok(models) => return ModelCheck { models, ..ModelCheck::default() },
            Err(refusal) => match refusal.problem {
                ModelProblem::BadKey | ModelProblem::NoKey | ModelProblem::NoCredit | ModelProblem::Unreachable => {
                    return failed(refusal.problem);
                }
                // Nobody has to have a list of models. The model itself will tell then.
                _ if [404, 405, 501].contains(&refusal.status) => {}
                other => problem = problem.or(Some(other)),
            },
        }
    }
    ModelCheck { problem, ..ModelCheck::default() }
}

fn all_models(first: &Request, connection: Connection<'_>, stop: &Stop) -> Result<Vec<ModelChoice>, Refusal> {
    let way = connection.access.way();
    let (mut found, mut known, mut next) = (Vec::new(), HashSet::new(), Some(first.clone()));
    for _ in 0..MOST_PAGES {
        let Some(request) = next else { break };
        let page = models(&way, &request.url, &connection.fetch(&request, stop)?);
        if let Some(failure) = page.failure {
            return Err(ModelProblem::from(failure).into());
        }
        found.extend(page.models.into_iter().filter(|model| known.insert(model.id.clone())).map(ModelChoice::from));
        next = page.next;
    }
    Ok(found)
}

// The chosen model

struct Trial<'a> {
    web: &'a dyn Web,
    jpeg: Jpeg<'a>,
    stop: &'a Stop,
}

fn attempt(inquiry: &Inquiry, mut access: ModelAccess, trial: &Trial<'_>) -> ModelCheck {
    // What it has refused before may work by now.
    access.model.traits.without = Vec::new();
    if let Some(request) = &inquiry.model
        && let Ok(told) = (Connection { web: trial.web, access: &access }).fetch(request, trial.stop)
    {
        access.model.traits = traits(&access.way(), &told).into();
    }
    let start = Instant::now();
    let verdict = trial.translate(&access);
    let seconds = start.elapsed().as_secs_f64();
    if let Some(problem) = verdict.problem {
        return failed(problem);
    }
    let culprits = trial.culprits(&verdict.suspected, &mut access);
    let mut traits = access.model.traits;
    traits.without = Vec::new();
    traits.refuse(&[verdict.refused, culprits].concat());
    ModelCheck { traits: Some(traits), seconds: Some(seconds), ..ModelCheck::default() }
}

impl Trial<'_> {
    /// Which of these it was, when the service did not say so.
    fn culprits(&self, suspected: &[ModelWish], access: &mut ModelAccess) -> Vec<ModelWish> {
        let mut is_accepted = |wishes: &[ModelWish]| {
            let all = ModelWish::ALL.iter().copied();
            access.model.traits.without = all.filter(|wish| !wishes.contains(wish)).collect();
            self.translate(access) == Verdict::default()
        };
        let culprits: Vec<ModelWish> = suspected.iter().copied().filter(|wish| !is_accepted(&[*wish])).collect();
        if !culprits.is_empty() || suspected.is_empty() {
            return culprits;
        }
        // Each of them is fine by itself, so two of them do not get along. The user has asked for all but the form.
        let others = suspected.iter().copied().filter(|wish| *wish != ModelWish::Form);
        let form = suspected.iter().copied().filter(|wish| *wish == ModelWish::Form);
        for culprit in form.chain(others) {
            let rest: Vec<ModelWish> = suspected.iter().copied().filter(|wish| *wish != culprit).collect();
            if is_accepted(&rest) {
                return vec![culprit];
            }
        }
        suspected.to_vec()
    }

    /// A few words with everything that the user wants.
    fn translate(&self, access: &ModelAccess) -> Verdict {
        let words = Block { id: 1, kind: Kind::Button, text: "Good morning".into(), max_chars: 0 };
        let is_shown = access.options.sends_picture && access.model.traits.may_see();
        let image = is_shown.then(|| picture::blank(self.jpeg)).flatten();
        let asker = Asker {
            partner: &Service::new(self.web, access),
            target: "ja",
            glossary: &[],
            without: &access.model.traits.without,
            stop: self.stop,
            tell: &|_| {},
        };
        asker.translate(&[words], image.as_ref(), &|_| {})
    }
}

#[cfg(test)]
mod tests {
    use screenshot_translation::{ModelEffort, ModelOptions, ModelProtocol, ModelTraits};

    use super::*;
    use crate::pretend::speech::stream;
    use crate::testing::{FakeService, Question, Reply, access};

    fn ask(service: &FakeService, access: &ModelAccess) -> ModelCheck {
        check(access, service, &|_, _, _| None, &Stop::default())
    }

    /// Nobody has chosen a model yet.
    fn without_model(service: &str) -> ModelAccess {
        let mut access = access("https://example.com/v1");
        access.service = service.into();
        access.model = ModelChoice::default();
        access
    }

    fn with(options: ModelOptions) -> ModelAccess {
        ModelAccess { options, ..access("https://example.com/v1") }
    }

    fn answer(status: u16, body: &str) -> Reply {
        Reply { status, body: body.into(), ..Reply::default() }
    }

    fn done() -> Reply {
        answer(200, &stream(ModelProtocol::Chat, &[(1, "おはようございます")], true))
    }

    fn ids(check: &ModelCheck) -> Vec<&str> {
        check.models.iter().map(|model| model.id.as_str()).collect()
    }

    fn paths(service: &FakeService) -> Vec<String> {
        service.questions().into_iter().map(|question| question.path).collect()
    }

    #[test]
    fn lists_models_with_what_they_can_do() {
        let service = FakeService::new(|question, _| match question.path.as_str() {
            "/v1/models" => answer(
                200,
                r#"{"data":[{"id":"deepseek-flash","name":"Flash","input_modalities":["text","image"]},{"id":"own"}]}"#,
            ),
            _ => answer(500, ""),
        });
        let check = ask(&service, &without_model("custom"));
        assert_eq!((check.problem, ids(&check)), (None, vec!["deepseek-flash", "own"]));
        let efforts = vec![ModelEffort::Off, ModelEffort::Low, ModelEffort::High, ModelEffort::Max];
        let traits = ModelTraits { sees: Some(true), efforts: Some(efforts), without: Vec::new() };
        assert_eq!((check.models[0].name.as_str(), &check.models[0].traits), ("Flash", &traits));
        assert_eq!(check.models[1].traits, ModelTraits::default());
        assert!(paths(&service) == ["/v1/models"] && service.questions()[0].body.is_empty());
    }

    #[test]
    fn reads_a_list_to_the_end() {
        let service = FakeService::new(|_, number| {
            let more = number < 2;
            answer(
                200,
                &format!(r#"{{"has_more":{more},"last_id":"m{number}","data":[{{"id":"m{number}"}},{{"id":"m0"}}]}}"#),
            )
        });
        assert_eq!(ids(&ask(&service, &without_model("custom"))), ["m0", "m1", "m2"]);
        assert_eq!(service.questions().len(), 3);
    }

    /// Whoever never comes to an end is not listened to for ever.
    #[test]
    fn an_endless_list_ends() {
        let service = FakeService::new(|_, number| {
            answer(200, &format!(r#"{{"has_more":true,"last_id":"m{number}","data":[{{"id":"m{number}"}}]}}"#))
        });
        assert_eq!(ask(&service, &without_model("custom")).models.len(), MOST_PAGES);
    }

    #[test]
    fn tries_the_next_list_when_there_is_none() {
        let service = FakeService::new(|question, _| match question.path.as_str() {
            "/api/v1/models" => answer(404, ""),
            _ => answer(200, r#"{"data":[{"id":"local"}]}"#),
        });
        let check = ask(&service, &ModelAccess { key: String::new(), ..without_model("lmstudio") });
        assert_eq!((check.problem, ids(&check)), (None, vec!["local"]));
        assert_eq!(paths(&service), ["/api/v1/models", "/v1/models"]);
        assert!(service.questions().iter().all(|question| question.header("Authorization").is_none()));
    }

    #[test]
    fn nobody_has_to_have_a_list() {
        let service = FakeService::new(|_, _| answer(404, ""));
        assert_eq!(ask(&service, &without_model("custom")), ModelCheck::default());
    }

    #[test]
    fn tells_that_a_key_is_wrong() {
        for (status, body) in [(401, "{}"), (200, r#"{"code":1001,"msg":"Authentication failed","success":false}"#)] {
            let service = FakeService::new(move |_, _| answer(status, body));
            assert_eq!(ask(&service, &without_model("custom")), failed(ModelProblem::BadKey));
        }
    }

    /// OpenRouter shows its models to everybody.
    #[test]
    fn a_list_is_no_proof_for_a_key() {
        let service = FakeService::new(|question, _| match question.path.as_str() {
            "/v1/key" => answer(401, "{}"),
            _ => answer(200, r#"{"data":[{"id":"a"}]}"#),
        });
        assert_eq!(ask(&service, &without_model("openrouter")), failed(ModelProblem::BadKey));
        assert_eq!(paths(&service), ["/v1/key"]);
    }

    #[test]
    fn an_address_that_is_none_is_known_at_once() {
        let service = FakeService::new(|_, _| Reply::default());
        for address in ["http://example.com/v1", "nonsense", ""] {
            assert_eq!(ask(&service, &access(address)), failed(ModelProblem::BadAddress));
        }
        assert!(service.questions().is_empty());
    }

    #[test]
    fn tries_the_chosen_model_with_everything() {
        let service = FakeService::new(|_, _| done());
        let low = ModelOptions { effort: Some(ModelEffort::Low), ..ModelOptions::default() };
        let check = ask(&service, &with(low.clone()));
        assert_eq!((check.problem, check.traits), (None, Some(ModelTraits::default())));
        assert!(check.seconds.is_some_and(|seconds| seconds >= 0.0));
        assert_eq!(paths(&service), ["/v1/chat/completions"]);
        let has_picture = |question: &Question| question.body.contains("image/png");
        assert!(has_picture(&service.questions()[0]) && service.questions()[0].body.contains("reasoning_effort"));
        let blind = FakeService::new(|_, _| done());
        ask(&blind, &with(ModelOptions { sends_picture: false, ..low }));
        assert!(!has_picture(&blind.questions()[0]));
    }

    #[test]
    fn finds_out_what_the_model_does_not_accept() {
        let service = FakeService::new(|question, _| {
            if question.body.contains("temperature") {
                answer(400, r#"{"error":{"message":"Unsupported parameter: temperature"}}"#)
            } else {
                done()
            }
        });
        let mut access = with(ModelOptions { temperature: Some(0.5), ..ModelOptions::default() });
        // This has been true once, and is not any more.
        access.model.traits.without = vec![ModelWish::Image];
        assert_eq!(ask(&service, &access).traits.unwrap().without, [ModelWish::Temperature]);
    }

    /// The service only says that something is wrong.
    #[test]
    fn finds_out_even_when_nobody_says_what_it_is() {
        let service = FakeService::new(|question, _| {
            let is_wrong = question.body.contains("temperature") || question.body.contains("image_url");
            if is_wrong { answer(400, "{}") } else { done() }
        });
        let options =
            ModelOptions { effort: Some(ModelEffort::Low), temperature: Some(0.5), ..ModelOptions::default() };
        let check = ask(&service, &with(options));
        assert_eq!(check.traits.unwrap().without, [ModelWish::Image, ModelWish::Temperature]);
        assert!(check.problem.is_none() && service.questions().len() <= 9);
    }

    /// Neither of them is wrong by itself, but both together are.
    #[test]
    fn some_things_do_not_get_along() {
        let service = FakeService::new(|question, _| {
            let has_both = question.body.contains("response_format") && question.body.contains("reasoning_effort");
            if has_both { answer(400, "{}") } else { done() }
        });
        let low = ModelOptions { effort: Some(ModelEffort::Low), ..ModelOptions::default() };
        // The user has asked for the effort, and nobody for the form.
        assert_eq!(ask(&service, &with(low)).traits.unwrap().without, [ModelWish::Form]);
        assert!(service.questions().len() <= 8);
    }

    #[test]
    fn ollama_knows_its_models() {
        let service = FakeService::new(|question, _| match question.path.as_str() {
            "/api/show" => {
                answer(200, r#"{"capabilities":["completion","thinking"],"thinking":{"values":[false,true]}}"#)
            }
            _ => done(),
        });
        let mut access = access("https://example.com/v1");
        (access.service, access.model.id, access.key) = ("ollama".into(), "gemma4".into(), String::new());
        let efforts = Some(vec![ModelEffort::Off, ModelEffort::On]);
        let traits = ModelTraits { sees: Some(false), efforts, without: Vec::new() };
        assert_eq!(ask(&service, &access).traits, Some(traits));
        assert_eq!(paths(&service), ["/api/show", "/v1/chat/completions"]);
        assert!(!service.questions()[1].body.contains("image/png"));
    }

    #[test]
    fn tells_that_there_is_no_such_model() {
        let service = FakeService::new(|_, _| answer(404, r#"{"error":{"code":"model_not_found"}}"#));
        assert_eq!(ask(&service, &access("https://example.com/v1")), failed(ModelProblem::UnknownModel));
    }
}
