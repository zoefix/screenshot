//! What the user adds to every request, for everything that the app knows nothing about.

use std::fmt;

use serde_json::{Map, Value};

/// Far more than anybody types in.
const MAX_LENGTH: usize = 8 * 1024;
/// Without these, or with others, there would be no translation.
const RESERVED: [&str; 7] = ["model", "messages", "input", "instructions", "system", "system_instruction", "stream"];

/// Why nothing can be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExtrasError {
    /// This is no object in JSON.
    Malformed,
    /// The app needs this field for itself.
    Reserved { name: String },
}

impl fmt::Display for ExtrasError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed => formatter.write_str("this is no object in JSON"),
            Self::Reserved { name } => write!(formatter, "the app needs `{name}` for itself"),
        }
    }
}

impl std::error::Error for ExtrasError {}

/// Whether the text can be added to a request. An empty one adds nothing.
pub fn check_extras(text: &str) -> Result<(), ExtrasError> {
    parse(text).map(|_| ())
}

fn parse(text: &str) -> Result<Map<String, Value>, ExtrasError> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    let is_short = text.len() <= MAX_LENGTH;
    let fields: Map<String, Value> =
        serde_json::from_str(if is_short { text } else { "" }).map_err(|_| ExtrasError::Malformed)?;
    match RESERVED.iter().find(|name| fields.contains_key(**name)) {
        Some(name) => Err(ExtrasError::Reserved { name: (*name).to_owned() }),
        None => Ok(fields),
    }
}

/// Adds the fields to the body the way a JSON Merge Patch does: objects are merged, `null` removes a field, and anything
/// else replaces what was there. Returns whether there was anything to add.
pub(super) fn add(body: &mut Map<String, Value>, text: &str) -> bool {
    let fields = parse(text).unwrap_or_default();
    let has_fields = !fields.is_empty();
    merge(body, fields);
    has_fields
}

fn merge(target: &mut Map<String, Value>, patch: Map<String, Value>) {
    for (name, value) in patch {
        match value {
            Value::Null => {
                target.remove(&name);
            }
            Value::Object(patch) => {
                let field = target.entry(name).or_insert_with(|| Value::Object(Map::new()));
                if !field.is_object() {
                    *field = Value::Object(Map::new());
                }
                if let Value::Object(field) = field {
                    merge(field, patch);
                }
            }
            value => {
                target.insert(name, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn added(body: Value, text: &str) -> Value {
        let Value::Object(mut body) = body else { panic!("no object") };
        add(&mut body, text);
        Value::Object(body)
    }

    #[test]
    fn fields_are_merged() {
        let body = json!({ "store": false, "reasoning": { "effort": "low" }, "limit": 5 });
        let extras = r#"{ "store": null, "reasoning": { "summary": "auto" }, "limit": { "a": 1 }, "tier": "flex" }"#;
        let expected =
            json!({ "reasoning": { "effort": "low", "summary": "auto" }, "limit": { "a": 1 }, "tier": "flex" });
        assert_eq!(added(body.clone(), extras), expected);
        assert_eq!(added(body.clone(), " \n"), body);
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let body = json!({ "model": "m", "stream": true });
        for text in ["{", "[]", "7", "null", "{\"a\":1} {}", "'a': 1"] {
            assert_eq!(check_extras(text), Err(ExtrasError::Malformed), "{text}");
            assert_eq!(added(body.clone(), text), body, "{text}");
        }
        let model = r#"{ "temperature": 1, "model": "other" }"#;
        assert_eq!(check_extras(model), Err(ExtrasError::Reserved { name: "model".into() }));
        assert_eq!(added(body.clone(), model), body);
        assert_eq!(check_extras(&format!("{{\"a\":\"{}\"}}", "x".repeat(MAX_LENGTH))), Err(ExtrasError::Malformed));
        assert_eq!((check_extras(""), check_extras("{}")), (Ok(()), Ok(())));
    }
}
