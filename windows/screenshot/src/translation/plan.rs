//! How a picture is going to be translated, as the settings have it at this moment.

use screenshot_settings::{Settings, TranslationEngine, key};
use screenshot_translation::{
    Assistant, AssistantChoice, Consent, Glossary, ModelAccess, ModelService, ModelWish, SecretPolicy, TranslateJob,
    second_language, target_language,
};

use super::helper::Helper;
use super::keys::Keys;
use super::privacy::is_private;
use super::status::Role;

/// What is known about the user besides their settings.
#[derive(Debug, Clone, Default)]
pub struct User {
    /// BCP 47: the language of the app.
    pub language: String,
    /// Those of Windows, the most important one first.
    pub preferred: Vec<String>,
    /// Two letters such as `TW`.
    pub country: String,
}

/// A job must not be kept any longer than it takes to hand it over, because the key of the model is in it.
#[derive(Debug)]
pub struct Plan {
    pub job: TranslateJob,
    pub role: Role,
}

#[derive(Debug)]
pub struct Planner<'a, K: Keys> {
    pub settings: &'a Settings,
    pub user: &'a User,
    pub keys: &'a K,
}

/// Who is asked.
enum Way {
    Nobody(Role),
    Service(Box<ModelAccess>, Helper),
    Assistant(AssistantChoice),
}

impl<K: Keys> Planner<'_, K> {
    /// `scale` is how many pixels of the picture make a point, and `programs` are those that it shows. A single one that is
    /// nobody's business is enough to keep the picture here. Unknown ones count as harmless: pictures from the clipboard
    /// and from files come from nowhere.
    pub fn plan(&self, scale: f64, programs: &[String]) -> Plan {
        let mut job = TranslateJob {
            scale,
            target: self.target(),
            second: self.second(),
            source: None,
            model: None,
            assistant: None,
            secrets: SecretPolicy::Ask,
            lettered: None,
            finished: Vec::new(),
            glossary: Glossary::read(&self.settings.get(&key::GLOSSARY)),
            page: None,
        };
        let role = match self.way(programs) {
            Way::Nobody(role) => role,
            Way::Service(access, helper) => {
                job.model = Some(*access);
                Role::Used(helper)
            }
            Way::Assistant(choice) => {
                let helper = Helper::Assistant(choice.assistant);
                job.assistant = Some(choice);
                Role::Used(helper)
            }
        };
        Plan { job, role }
    }

    /// BCP 47: what the user wants to read.
    pub fn target(&self) -> String {
        target_language(self.settings, &self.user.language)
    }

    pub fn second(&self) -> String {
        second_language(self.settings, &self.user.language, &self.user.preferred)
    }

    /// The assistant that would translate a picture of any harmless program, if one would.
    pub fn assistant(&self) -> Option<AssistantChoice> {
        if self.settings.get(&key::TRANSLATE_ENGINE) != TranslationEngine::Assistant {
            return None;
        }
        if let Way::Assistant(choice) = self.way(&[]) { Some(choice) } else { None }
    }

    /// Whoever would get to see a picture about which nothing is known, unless it stays on this computer.
    pub fn outsider(&self) -> Option<Helper> {
        match self.way(&[]) {
            Way::Service(access, helper) => (!access.is_on_this_computer()).then_some(helper),
            Way::Assistant(choice) => Some(Helper::Assistant(choice.assistant)),
            Way::Nobody(_) => None,
        }
    }

    fn way(&self, programs: &[String]) -> Way {
        let excluded = self.settings.get(&key::MODEL_EXCLUDED_APPS);
        let is_private = programs.iter().any(|program| is_private(program, &excluded));
        match self.settings.get(&key::TRANSLATE_ENGINE) {
            TranslationEngine::System => Way::Nobody(Role::Unwanted),
            TranslationEngine::Cloud => self.service(&self.settings.get(&key::CLOUD_SERVICE), is_private),
            TranslationEngine::Local => self.service(&self.settings.get(&key::LOCAL_SERVICE), is_private),
            TranslationEngine::Assistant => self.ask_assistant(&self.settings.get(&key::ASSISTANT), is_private),
        }
    }

    fn service(&self, id: &str, is_private: bool) -> Way {
        let Some(service) = ModelService::named(id) else { return Way::Nobody(Role::Unwanted) };
        let helper = Helper::Service(service);
        let incomplete = Way::Nobody(Role::Incomplete(helper));
        let mut access = ModelAccess::from_settings(service, self.settings, &self.user.country);
        let Some((host, place)) = access.host().zip(access.place()) else { return incomplete };
        if access.model.is_none() {
            return incomplete;
        }
        if !access.is_on_this_computer() {
            if is_private {
                return Way::Nobody(Role::Excluded);
            }
            if !Consent::read(self.settings).includes(&host) {
                return incomplete;
            }
        }
        access.key = self.keys.key(&place).unwrap_or_default();
        if access.key.is_empty() && service.needs_key() {
            return incomplete;
        }
        Way::Service(Box::new(access), helper)
    }

    /// It runs on this computer, but thinks at its company.
    fn ask_assistant(&self, id: &str, is_private: bool) -> Way {
        let Some(assistant) = Assistant::named(id) else { return Way::Nobody(Role::Unwanted) };
        if is_private {
            return Way::Nobody(Role::Excluded);
        }
        if !Consent::read(self.settings).includes(&assistant.consent()) {
            return Way::Nobody(Role::Incomplete(Helper::Assistant(assistant)));
        }
        let (model, effort) = (key::assistant_model(id), key::assistant_effort(id));
        Way::Assistant(AssistantChoice {
            assistant,
            model: self.settings.get(&model),
            effort: self.settings.get(&effort),
        })
    }
}

/// Remembers what a model does not accept together with the model. `asked` is the way that the job has gone. Returns the
/// name of the setting that has changed.
pub fn remember_refused(
    settings: &mut Settings,
    country: &str,
    asked: &ModelAccess,
    refused: &[ModelWish],
) -> Option<&'static str> {
    let service = ModelService::named(&asked.service)?;
    let mut now = ModelAccess::from_settings(service, settings, country);
    // The user may have chosen something else in the meantime, of which nobody knows yet.
    if now.way() != asked.way() || now.options != asked.options {
        return None;
    }
    now.model.traits.refuse(refused);
    let setting = key::model(service.id());
    settings.set(&setting, serde_json::to_string(&now.model).ok()?);
    Some(setting.name)
}

#[cfg(test)]
mod tests {
    use screenshot_translation::ModelChoice;
    use serde_json::json;

    use super::*;
    use crate::translation::keys::tests::Pocket;

    const PLACE: &str = "api.openai.com";

    fn plan(pocket: &Pocket, program: &str, change: impl FnOnce(&mut Settings)) -> Plan {
        let (mut settings, user) = (Settings::default(), User { language: "ja".into(), ..User::default() });
        change(&mut settings);
        let programs = if program.is_empty() { Vec::new() } else { vec!["notepad.exe".to_owned(), program.to_owned()] };
        Planner { settings: &settings, user: &user, keys: pocket }.plan(2.0, &programs)
    }

    fn model() -> String {
        json!({ "id": "m", "name": "M" }).to_string()
    }

    fn cloud(settings: &mut Settings) {
        settings.set(&key::TRANSLATE_ENGINE, TranslationEngine::Cloud);
        settings.set(&key::model("openai"), model());
        allow(settings, PLACE);
    }

    fn allow(settings: &mut Settings, host: &str) {
        let mut consent = Consent::read(settings);
        consent.add(host);
        consent.keep(settings);
    }

    fn open_ai() -> Helper {
        Helper::Service(ModelService::named("openai").unwrap())
    }

    #[test]
    fn nobody_is_asked_unless_the_user_wants_it() {
        let plan = plan(&Pocket::with(PLACE, "sk-1"), "chrome.exe", |_| {});
        assert!(plan.role == Role::Unwanted && !plan.job.is_refined());
        assert_eq!((plan.job.target.as_str(), plan.job.second.as_str(), plan.job.scale), ("ja", "en", 2.0));
        assert_eq!(plan.job.secrets, SecretPolicy::Ask);
    }

    #[test]
    fn a_model_needs_a_key_a_name_and_the_consent() {
        let pocket = Pocket::with(PLACE, "sk-1");
        let used = plan(&pocket, "", cloud);
        assert!(used.role == Role::Used(open_ai()) && used.job.model.unwrap().key == "sk-1");
        assert_eq!(plan(&Pocket::default(), "", cloud).role, Role::Incomplete(open_ai()));
        let without_consent = plan(&pocket, "", |settings| {
            cloud(settings);
            settings.set(&key::MODEL_CONSENT, String::new());
        });
        assert_eq!(without_consent.role, Role::Incomplete(open_ai()));
        let without_model = plan(&pocket, "", |settings| {
            cloud(settings);
            settings.set(&key::model("openai"), String::new());
        });
        assert_eq!(without_model.role, Role::Incomplete(open_ai()));
        // Whoever changes the address gets neither the consent nor the key.
        let elsewhere = plan(&pocket, "", |settings| {
            cloud(settings);
            settings.set(&key::model_endpoint("openai"), "https://evil.example/v1".into());
        });
        assert!(elsewhere.role == Role::Incomplete(open_ai()) && elsewhere.job.model.is_none());
    }

    #[test]
    fn a_key_belongs_to_the_program_at_an_address() {
        let pocket = Pocket::with(PLACE, "sk-1");
        for endpoint in ["https://api.openai.com:8443/v1", "https://api.openai.com.evil.example/v1"] {
            let plan = plan(&pocket, "", |settings| {
                cloud(settings);
                settings.set(&key::model_endpoint("openai"), endpoint.into());
                allow(settings, "api.openai.com.evil.example");
            });
            assert!(plan.role == Role::Incomplete(open_ai()) && plan.job.model.is_none(), "{endpoint}");
        }
    }

    #[test]
    fn some_programs_stay_here() {
        let pocket = Pocket::with(PLACE, "sk-1");
        for program in ["keepass.exe", "1Password.exe", "bank.exe"] {
            let plan = plan(&pocket, program, |settings| {
                cloud(settings);
                settings.set(&key::MODEL_EXCLUDED_APPS, "Bank.exe".into());
            });
            assert!(plan.role == Role::Excluded && !plan.job.is_refined(), "{program}");
        }
    }

    #[test]
    fn a_model_on_this_computer_may_see_everything() {
        let plan = plan(&Pocket::default(), "keepass.exe", |settings| {
            settings.set(&key::TRANSLATE_ENGINE, TranslationEngine::Local);
            settings.set(&key::model("ollama"), model());
        });
        let access = plan.job.model.unwrap();
        assert_eq!(plan.role, Role::Used(Helper::Service(ModelService::named("ollama").unwrap())));
        assert!(access.is_on_this_computer() && access.key.is_empty());
    }

    #[test]
    fn everybody_knows_who_would_see_a_picture() {
        let outsider = |pocket: &Pocket, change: &dyn Fn(&mut Settings)| {
            let (mut settings, user) = (Settings::default(), User::default());
            change(&mut settings);
            Planner { settings: &settings, user: &user, keys: pocket }.outsider()
        };
        let pocket = Pocket::with(PLACE, "sk-1");
        assert_eq!(outsider(&pocket, &|_| {}), None, "the reader of this computer does it alone");
        assert_eq!(outsider(&pocket, &cloud), Some(open_ai()));
        // Nobody is asked without a key, so nobody sees anything.
        assert_eq!(outsider(&Pocket::default(), &cloud), None);
        assert_eq!(outsider(&pocket, &assistant), Some(Helper::Assistant(Assistant::Dsh)));
        let local = |settings: &mut Settings| {
            settings.set(&key::TRANSLATE_ENGINE, TranslationEngine::Local);
            settings.set(&key::model("ollama"), model());
        };
        assert_eq!(outsider(&pocket, &local), None);
    }

    fn assistant(settings: &mut Settings) {
        settings.set(&key::TRANSLATE_ENGINE, TranslationEngine::Assistant);
        settings.set(&key::ASSISTANT, "dsh".into());
        allow(settings, &Assistant::Dsh.consent());
    }

    #[test]
    fn an_assistant_needs_only_the_consent() {
        let used = plan(&Pocket::default(), "", assistant);
        assert_eq!(used.role, Role::Used(Helper::Assistant(Assistant::Dsh)));
        assert!(used.job.model.is_none() && used.job.assistant.unwrap().model.is_empty());
        let chosen = plan(&Pocket::default(), "", |settings| {
            assistant(settings);
            settings.set(&key::assistant_model("dsh"), "deepseek-account/deepseek-v4-pro".into());
            settings.set(&key::assistant_effort("dsh"), "low".into());
            // What was chosen for another one does not matter.
            settings.set(&key::assistant_model("codex"), "gpt-6-sol".into());
        });
        let expected = ["translate", "dsh", "deepseek-account/deepseek-v4-pro", "low"];
        assert_eq!(chosen.job.assistant.unwrap().arguments(), expected);
        // The consent is for one of them, not for all.
        let other = plan(&Pocket::default(), "", |settings| {
            assistant(settings);
            settings.set(&key::ASSISTANT, "codex".into());
        });
        assert!(other.role == Role::Incomplete(Helper::Assistant(Assistant::Codex)) && other.job.assistant.is_none());
    }

    #[test]
    fn some_programs_stay_here_with_an_assistant_as_well() {
        let plan = plan(&Pocket::default(), "bitwarden.exe", assistant);
        assert!(plan.role == Role::Excluded && plan.job.assistant.is_none());
    }

    /// The user goes to the settings while a translation is under way.
    #[test]
    fn only_the_model_that_has_refused_something_is_remembered() {
        let refused = |change: &dyn Fn(&mut Settings)| {
            let mut settings = Settings::default();
            cloud(&mut settings);
            settings.set(&key::model_temperature("openai"), Some(1.8));
            let asked = ModelAccess::from_settings(ModelService::named("openai").unwrap(), &settings, "TW");
            change(&mut settings);
            let name = remember_refused(&mut settings, "TW", &asked, &[ModelWish::Temperature]);
            let model: ModelChoice = serde_json::from_str(&settings.get(&key::model("openai"))).unwrap();
            (name, model.traits.without)
        };
        assert_eq!(refused(&|_| {}), (Some("translate.openai.model"), vec![ModelWish::Temperature]));
        let other = json!({ "id": "other", "name": "Other" }).to_string();
        assert_eq!(refused(&|settings| settings.set(&key::model("openai"), other.clone())), (None, Vec::new()));
        let warmer = |settings: &mut Settings| settings.set(&key::model_temperature("openai"), Some(0.3));
        assert_eq!(refused(&warmer), (None, Vec::new()));
    }

    #[test]
    fn only_an_assistant_that_will_be_asked_gets_ready() {
        let (mut settings, user) = (Settings::default(), User::default());
        cloud(&mut settings);
        let pocket = Pocket::with(PLACE, "sk-1");
        let next = |settings: &Settings| Planner { settings, user: &user, keys: &pocket }.assistant();
        assert_eq!(next(&settings), None);
        assistant(&mut settings);
        assert_eq!(next(&settings).map(|choice| choice.assistant), Some(Assistant::Dsh));
    }
}
