//! What the settings have to know about whoever translates. The facts are those of the core, so that nobody has to write them down a
//! second time.

use screenshot_settings::Settings;
use screenshot_translate::{ExtrasError, check_extras, languages, traits};
use screenshot_translation::{Assistant, Glossary, ModelAccess, ModelEffort, ModelRegion, ModelService, ModelTraits};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::reply::{Answer, Problem, answer};

#[derive(Debug, Deserialize)]
#[serde(tag = "call", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Call {
    /// Everything that stays as it is. `country` is the code of the user's, such as `TW`.
    Facts {
        country: String,
    },
    /// The way to a service that these settings lead, without the key. `settings` are the values of all settings by name.
    Access {
        service: String,
        country: String,
        settings: Map<String, Value>,
    },
    /// What the name of a model says about it. Its service may not have listed it.
    Traits {
        access: Box<ModelAccess>,
    },
    /// Whether this text can be added to every request.
    Extras {
        text: String,
    },
    /// A glossary with one word more, or with something else for a word that it has. Without a translation the word stays as it is.
    GlossaryWith {
        text: String,
        word: String,
        translation: Option<String>,
    },
    GlossaryWithout {
        text: String,
        word: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Facts {
    services: Vec<ServiceFacts>,
    languages: Vec<LanguageFacts>,
    assistants: Vec<AssistantFacts>,
    /// From the quickest to the most thorough one.
    efforts: Vec<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ServiceFacts {
    id: &'static str,
    /// None for the one whose address comes from the user.
    name: Option<&'static str>,
    is_local: bool,
    needs_key: bool,
    usual_region: ModelRegion,
    /// In the order to offer them.
    sites: Vec<SiteFacts>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SiteFacts {
    region: ModelRegion,
    /// Where people get a key. Empty if nobody needs one.
    key_page: &'static str,
    /// The usual one first.
    protocols: Vec<ProtocolFacts>,
}

#[derive(Serialize)]
struct ProtocolFacts {
    protocol: &'static str,
    endpoint: &'static str,
}

#[derive(Serialize)]
struct LanguageFacts {
    tag: String,
    name: String,
}

#[derive(Serialize)]
struct AssistantFacts {
    id: &'static str,
    name: &'static str,
    company: &'static str,
    consent: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct AccessFacts {
    access: ModelAccess,
    /// The computer that gets everything, or None when the address is none.
    host: Option<String>,
    /// The same with the program on it. A key belongs to one of these.
    place: Option<String>,
    is_on_this_computer: bool,
}

#[derive(Serialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
enum ExtrasFacts {
    Fine,
    /// No complete JSON object.
    Malformed,
    /// This one is up to the app.
    Reserved {
        name: String,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GlossaryFacts {
    text: String,
    /// There was room, and something to add.
    is_changed: bool,
}

impl Call {
    pub fn answer(self) -> Answer {
        match self {
            Self::Facts { country } => answer(facts(&country)),
            Self::Access { service, country, settings } => {
                let service = ModelService::named(&service).ok_or(Problem::Missing)?;
                let access = ModelAccess::from_settings(service, &read(&settings), &country);
                let (host, place) = (access.host(), access.place());
                answer(AccessFacts { is_on_this_computer: access.is_on_this_computer(), access, host, place })
            }
            Self::Traits { access } => answer(ModelTraits::from(traits(&access.way(), &[]))),
            Self::Extras { text } => answer(match check_extras(&text) {
                Ok(()) => ExtrasFacts::Fine,
                Err(ExtrasError::Malformed) => ExtrasFacts::Malformed,
                Err(ExtrasError::Reserved { name }) => ExtrasFacts::Reserved { name },
            }),
            Self::GlossaryWith { text, word, translation } => {
                let mut glossary = Glossary::read(&text);
                let is_changed = glossary.set(&word, translation.as_deref());
                answer(GlossaryFacts { text: glossary.text(), is_changed })
            }
            Self::GlossaryWithout { text, word } => {
                let mut glossary = Glossary::read(&text);
                let count = glossary.entries().len();
                glossary.remove(&word);
                answer(GlossaryFacts { is_changed: glossary.entries().len() != count, text: glossary.text() })
            }
        }
    }
}

/// Only what has to do with this, and only what the settings themselves would take.
fn read(values: &Map<String, Value>) -> Settings {
    let mut settings = Settings::default();
    for (name, value) in values.iter().filter(|(name, _)| name.starts_with("translate.")) {
        let _ = settings.change(name, Some(value));
    }
    settings
}

fn facts(country: &str) -> Facts {
    let site = |service: ModelService, region: ModelRegion| {
        let protocols = service.protocols(region).into_iter();
        SiteFacts {
            region,
            key_page: service.key_page(region),
            protocols: protocols
                .map(|protocol| ProtocolFacts {
                    protocol: protocol.text(),
                    endpoint: service.endpoint(region, protocol),
                })
                .collect(),
        }
    };
    let service = |service: ModelService| ServiceFacts {
        id: service.id(),
        name: service.name(),
        is_local: service.is_local(),
        needs_key: service.needs_key(),
        usual_region: service.usual_region(country),
        sites: service.regions().into_iter().map(|region| site(service, region)).collect(),
    };
    let assistant = |assistant: &Assistant| AssistantFacts {
        id: assistant.id(),
        name: assistant.name(),
        company: assistant.company(),
        consent: assistant.consent(),
    };
    let language = |language: screenshot_translate::Language| LanguageFacts { tag: language.tag, name: language.name };
    Facts {
        services: ModelService::all().map(service).collect(),
        languages: languages().into_iter().map(language).collect(),
        assistants: Assistant::ALL.iter().map(assistant).collect(),
        efforts: ModelEffort::ALL.iter().map(|effort| effort.text()).collect(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn ask(question: Value) -> Value {
        let call: Call = serde_json::from_value(question).unwrap();
        serde_json::from_slice::<Value>(&call.answer().unwrap()).unwrap()["answer"].clone()
    }

    #[test]
    fn knows_every_service() {
        let facts = ask(json!({ "call": "facts", "country": "CN" }));
        let service = |id: &str| {
            let all = facts["services"].as_array().unwrap();
            all.iter().find(|service| service["id"] == id).unwrap().clone()
        };
        let kimi = service("kimi");
        assert_eq!(
            (&kimi["name"], &kimi["usualRegion"], &kimi["isLocal"]),
            (&json!("Kimi"), &json!("china"), &json!(false))
        );
        assert_eq!(
            kimi["sites"][0]["protocols"][0],
            json!({ "protocol": "chat", "endpoint": "https://api.moonshot.ai/v1" })
        );
        assert_eq!((&service("custom")["name"], &service("ollama")["needsKey"]), (&Value::Null, &json!(false)));
        assert_eq!(facts["languages"][0], json!({ "tag": "zh-Hant", "name": "繁體中文" }));
        assert_eq!(facts["assistants"][1]["consent"], "assistant/agy");
        assert_eq!(facts["efforts"][0], "off");
    }

    #[test]
    fn leads_to_a_service() {
        let settings = json!({
            "translate.lmstudio.endpoint": "http://127.0.0.1:9000/v1",
            "translate.lmstudio.temperature": "hot",
            "language": "ja",
        });
        let found = ask(json!({ "call": "access", "service": "lmstudio", "country": "TW", "settings": settings }));
        assert_eq!((&found["place"], &found["isOnThisComputer"]), (&json!("127.0.0.1:9000"), &json!(true)));
        assert_eq!((&found["access"]["key"], &found["access"]["options"]["temperature"]), (&json!(""), &Value::Null));
        let call = Call::Access { service: "nobody".into(), country: String::new(), settings: Map::new() };
        assert_eq!(call.answer(), Err(Problem::Missing));
    }

    #[test]
    fn knows_models_by_their_names() {
        let traits = |model: &str| {
            let access = json!({
                "service": "openai", "protocol": "responses", "endpoint": "https://api.openai.com/v1", "key": "",
                "model": { "id": model, "name": model },
                "options": { "effort": null, "temperature": null, "limit": null, "sendsPicture": true, "extras": "" },
            });
            ask(json!({ "call": "traits", "access": access }))
        };
        assert_eq!(traits("gpt-5-mini")["sees"], true);
        assert_eq!(traits("nobody-knows-this-one")["sees"], Value::Null);
    }

    #[test]
    fn looks_at_what_people_type() {
        for (text, state) in
            [("", "fine"), (r#"{"top_p":1}"#, "fine"), ("{", "malformed"), (r#"{"model":"x"}"#, "reserved")]
        {
            assert_eq!(ask(json!({ "call": "extras", "text": text }))["state"], state, "{text}");
        }
    }

    #[test]
    fn changes_a_glossary() {
        let with = ask(json!({ "call": "glossary-with", "text": "[]", "word": " Aurora ", "translation": null }));
        assert_eq!((&with["text"], &with["isChanged"]), (&json!(r#"[{"word":"Aurora"}]"#), &json!(true)));
        let without = ask(json!({ "call": "glossary-without", "text": with["text"], "word": "Aurora" }));
        assert_eq!((&without["text"], &without["isChanged"]), (&json!("[]"), &json!(true)));
        let nothing = ask(json!({ "call": "glossary-with", "text": "[]", "word": "  ", "translation": "x" }));
        assert_eq!(nothing["isChanged"], false);
    }
}
