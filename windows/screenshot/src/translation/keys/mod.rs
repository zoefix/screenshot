//! The keys of models. A key belongs to the address that it was given for: whoever changes the address in the settings
//! does not get it sent there.

#[cfg(windows)]
mod ring;

use screenshot_settings::KeyAction;
use screenshot_translation::{ModelAccess, ModelCheck, ModelProblem, ModelService};
use serde_json::Value;

#[cfg(windows)]
pub use self::ring::KeyRing;

/// No service has longer ones, in bytes. The system keeps no more than this, too.
const LONGEST_KEY: usize = 2560;
/// Of every other text that the settings send along.
const LONGEST: usize = 4096;

/// Whoever looks after them. `place` is a computer and the program on it, such as `localhost:1234`.
pub trait Keys {
    fn key(&self, place: &str) -> Option<String>;
    fn has_key(&self, place: &str) -> bool;
    /// `service` is what people read when they look at their keys. Returns whether that has worked.
    fn keep(&self, place: &str, service: &str, key: &str) -> bool;
    /// Returns whether it is gone.
    fn forget(&self, place: &str) -> bool;
}

/// What comes of it when the settings want something done about a key.
#[derive(Debug)]
pub enum Verdict {
    /// There is nothing else to do.
    Known { is_kept: bool, check: Option<ModelCheck> },
    /// Somebody has to try whether the service can be reached. The key is in there.
    Ask { is_kept: bool, access: Box<ModelAccess> },
}

/// What the settings have sent. None when that makes no sense.
pub fn read(access: Value) -> Option<ModelAccess> {
    let mut access: ModelAccess = serde_json::from_value(access).ok()?;
    let is_short = |text: &String| text.len() <= LONGEST;
    let is_sound = ModelService::named(&access.service).is_some()
        && [&access.endpoint, &access.model.id, &access.model.name, &access.options.extras].into_iter().all(is_short);
    if access.key.trim().len() != access.key.len() {
        let key = access.key.trim().to_owned();
        wipe(std::mem::replace(&mut access.key, key));
    }
    if is_sound {
        return Some(access);
    }
    wipe(access.key);
    None
}

/// Does what the settings want. A key that is kept never comes back.
pub fn obey(keys: &impl Keys, action: KeyAction, mut access: ModelAccess) -> Verdict {
    let known = |is_kept: bool| Verdict::Known { is_kept, check: None };
    let Some(place) = access.place() else {
        wipe(access.key);
        let problem = (action == KeyAction::Check).then_some(ModelProblem::BadAddress);
        return Verdict::Known { is_kept: false, check: problem.map(failed) };
    };
    match action {
        KeyAction::Look => known(keys.has_key(&place)),
        KeyAction::Keep => {
            let is_kept = is_possible(&access.key) && keys.keep(&place, name(&access), &access.key);
            wipe(access.key);
            known(is_kept || keys.has_key(&place))
        }
        KeyAction::Forget => known(!keys.forget(&place)),
        KeyAction::Check => {
            let is_kept = keys.has_key(&place);
            if access.key.is_empty() && is_kept {
                access.key = keys.key(&place).unwrap_or_default();
            }
            let needs_key = ModelService::named(&access.service).is_some_and(ModelService::needs_key);
            let problem = if access.key.is_empty() {
                needs_key.then_some(ModelProblem::NoKey)
            } else {
                (!is_possible(&access.key)).then_some(ModelProblem::BadKey)
            };
            match problem {
                Some(problem) => {
                    wipe(access.key);
                    Verdict::Known { is_kept, check: Some(failed(problem)) }
                }
                None => Verdict::Ask { is_kept, access: Box::new(access) },
            }
        }
    }
}

/// Without any other sign than those that every service uses. A line break could become something else in a request.
fn is_possible(key: &str) -> bool {
    !key.is_empty() && key.len() <= LONGEST_KEY && key.bytes().all(|byte| byte.is_ascii_graphic())
}

fn name(access: &ModelAccess) -> &str {
    ModelService::named(&access.service).and_then(ModelService::name).unwrap_or_default()
}

pub fn failed(problem: ModelProblem) -> ModelCheck {
    ModelCheck { problem: Some(problem), ..ModelCheck::default() }
}

/// Overwrites a key that nobody needs any more, as far as that is possible.
pub fn wipe(key: String) {
    wipe_bytes(&mut key.into_bytes());
}

/// The same for its bytes.
pub fn wipe_bytes(bytes: &mut [u8]) {
    for byte in bytes {
        // SAFETY: Only writes where the slice is. Nobody reads it again, and without this nothing would be written at all.
        unsafe { std::ptr::write_volatile(byte, 0) };
    }
}

#[cfg(test)]
pub mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use screenshot_translation::{ModelChoice, ModelOptions, ModelProtocol};
    use serde_json::json;

    use super::*;

    /// Keys in memory: tests never touch those of the user.
    #[derive(Debug, Default)]
    pub struct Pocket(RefCell<BTreeMap<String, String>>);

    impl Pocket {
        pub fn with(place: &str, key: &str) -> Self {
            Self(RefCell::new(BTreeMap::from([(place.to_owned(), key.to_owned())])))
        }
    }

    impl Keys for Pocket {
        fn key(&self, place: &str) -> Option<String> {
            self.0.borrow().get(place).cloned()
        }

        fn has_key(&self, place: &str) -> bool {
            self.0.borrow().contains_key(place)
        }

        fn keep(&self, place: &str, _: &str, key: &str) -> bool {
            self.0.borrow_mut().insert(place.to_owned(), key.to_owned());
            true
        }

        fn forget(&self, place: &str) -> bool {
            self.0.borrow_mut().remove(place);
            true
        }
    }

    fn access(endpoint: &str, key: &str) -> ModelAccess {
        ModelAccess {
            service: "openai".into(),
            protocol: ModelProtocol::Responses,
            endpoint: endpoint.into(),
            model: ModelChoice { id: "m".into(), ..ModelChoice::default() },
            options: ModelOptions::default(),
            key: key.into(),
        }
    }

    const OWN: &str = "https://api.openai.com/v1";

    /// Whether there is a key afterwards, what the answer is, and the key that somebody is asked with.
    fn answer(pocket: &Pocket, action: KeyAction, access: ModelAccess) -> (bool, Option<ModelCheck>, Option<String>) {
        match obey(pocket, action, access) {
            Verdict::Known { is_kept, check } => (is_kept, check, None),
            Verdict::Ask { is_kept, access } => (is_kept, None, Some(access.key)),
        }
    }

    #[test]
    fn a_key_only_goes_to_its_own_address() {
        let pocket = Pocket::with("api.openai.com", "sk-1");
        assert_eq!(answer(&pocket, KeyAction::Check, access(OWN, "")), (true, None, Some("sk-1".into())));
        for endpoint in [
            "https://evil.example/v1",
            "https://api.openai.com.evil.example/v1",
            "https://api.openai.com:8443/v1",
            "https://api.openai.com@evil.example/v1",
        ] {
            let (is_kept, check, asked) = answer(&pocket, KeyAction::Check, access(endpoint, ""));
            let problem = check.and_then(|check| check.problem);
            assert!(!is_kept && asked.is_none(), "{endpoint}");
            assert!(matches!(problem, Some(ModelProblem::NoKey | ModelProblem::BadAddress)), "{endpoint}");
        }
    }

    #[test]
    fn a_new_key_is_tried_before_it_is_kept() {
        let pocket = Pocket::default();
        assert_eq!(answer(&pocket, KeyAction::Check, access(OWN, "sk-2")), (false, None, Some("sk-2".into())));
        assert!(pocket.0.borrow().is_empty());
        assert_eq!(answer(&pocket, KeyAction::Keep, access(OWN, "sk-2")), (true, None, None));
        assert_eq!(pocket.key("api.openai.com").as_deref(), Some("sk-2"));
        assert_eq!(answer(&pocket, KeyAction::Look, access(OWN, "")), (true, None, None));
        assert_eq!(answer(&pocket, KeyAction::Forget, access(OWN, "")), (false, None, None));
        assert!(pocket.0.borrow().is_empty());
    }

    #[test]
    fn nothing_strange_is_taken_for_a_key() {
        let pocket = Pocket::with("api.openai.com", "sk-1");
        for key in ["sk 2", "sk-2\r\nHost: evil.example", "金鑰", &"k".repeat(3000)] {
            let (is_kept, check, asked) = answer(&pocket, KeyAction::Check, access(OWN, key));
            assert!(is_kept && asked.is_none());
            assert_eq!(check.unwrap().problem, Some(ModelProblem::BadKey));
            // The one before is still there.
            assert_eq!(answer(&pocket, KeyAction::Keep, access(OWN, key)), (true, None, None));
            assert_eq!(pocket.key("api.openai.com").as_deref(), Some("sk-1"));
        }
    }

    #[test]
    fn what_the_settings_send_is_checked() {
        let sent = |change: &dyn Fn(&mut Value)| {
            let mut value = serde_json::to_value(access(OWN, "  sk-3\n")).unwrap();
            change(&mut value);
            read(value)
        };
        assert_eq!(sent(&|_| {}).unwrap().key, "sk-3");
        assert!(sent(&|value| value["service"] = json!("nobody")).is_none());
        assert!(sent(&|value| value["endpoint"] = json!("x".repeat(5000))).is_none());
        assert!(sent(&|value| value["protocol"] = json!("gopher")).is_none());
        assert!(read(json!({ "service": "openai" })).is_none() && read(Value::Null).is_none());
    }

    #[test]
    fn nothing_is_left_of_a_key() {
        let mut bytes = *b"sk-secret";
        wipe_bytes(&mut bytes);
        assert_eq!(bytes, [0; 9]);
    }
}
