//! What a service did not like about a request.

use serde_json::Value;

use crate::Wish::{self, Effort, Extras, Form, Image, Limit, Stream, Temperature};

const MAX_BODY: usize = 64 * 1024;

/// Words that only occur when it is about this part. An earlier one counts more: whoever refuses a form together with
/// thoughts had better leave out the form, because the user has asked for the thoughts.
const WORDS: [(Wish, &[&str]); 6] = [
    (
        Form,
        &[
            "response_format",
            "json_schema",
            "json_object",
            "text.format",
            "output_config.format",
            "output_format",
            "structured output",
            "json mode",
        ],
    ),
    (Image, &["image", "vision", "multimodal", "modalit"]),
    (Limit, &["max_tokens", "max_completion_tokens", "max_output_tokens"]),
    // Without any temperature, Mistral wants something else to be changed as well.
    (Temperature, &["temperature", "greedy sampling"]),
    (Effort, &["effort", "thinking", "reasoning"]),
    (Stream, &["stream"]),
];

/// The part of a request that a service has refused with status 400 or 422, if it says so. This is a guess, and only
/// good for deciding what to leave out first.
pub fn complaint(body: &[u8]) -> Option<Wish> {
    let answer: Value = serde_json::from_slice(body.get(..MAX_BODY).unwrap_or(body)).ok()?;
    let answer = answer.get(0).unwrap_or(&answer);
    let error = answer.get("error").filter(|error| !error.is_null()).unwrap_or(answer);
    // The name of the field says more than the sentence about it. Mistral has a list of what is wrong, with the way to it.
    let detail = &error["detail"][0];
    let path = detail["loc"].as_array().into_iter().flatten().filter_map(Value::as_str).find_map(find);
    let field = error["param"].as_str().and_then(find).or(path);
    let error = if detail.is_object() { detail } else { error };
    let sentence = ["message", "msg", "detail"].iter().find_map(|name| error[*name].as_str()).or(error.as_str());
    field.or_else(|| find(sentence?)).or_else(|| {
        let is_unknown =
            |text: &str| text.contains("unknown") || text.contains("extra inputs") || text.contains("unrecognized");
        is_unknown(&sentence?.to_lowercase()).then_some(Extras)
    })
}

fn find(text: &str) -> Option<Wish> {
    let text = text.to_lowercase();
    WORDS.iter().find(|(_, words)| words.iter().any(|word| begins_with(&text, word))).map(|(wish, _)| *wish)
}

/// Whether a word of the text begins like this: "stream" is in "upstream" as well, and "vision" in "revision".
fn begins_with(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(place, _)| !text[..place].ends_with(char::is_alphabetic))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn about(error: &Value) -> Option<Wish> {
        complaint(json!({ "error": error }).to_string().as_bytes())
    }

    #[test]
    fn the_field_says_what_is_wrong() {
        for (field, wish) in [
            ("reasoning_effort", Effort),
            ("reasoning.effort", Effort),
            ("text.format.schema", Form),
            ("response_format", Form),
            ("stream", Stream),
            ("temperature", Temperature),
            ("max_output_tokens", Limit),
            ("input[0].content[0].image_url", Image),
        ] {
            assert_eq!(about(&json!({ "param": field, "message": "Something else" })), Some(wish), "{field}");
        }
    }

    #[test]
    fn a_sentence_may_say_it_too() {
        for (sentence, wish) in [
            ("Your organization must be verified to stream this model.", Stream),
            ("Failed to deserialize the JSON body: messages[1]: unknown variant `image_url`, expected `text`", Image),
            ("Json mode response is not supported when enable_thinking is true", Form),
            ("top_p must be 1 when using greedy sampling.", Temperature),
            ("\"thinking.type.disabled\" is not supported for this model.", Effort),
            ("This model does not support effort level 'xhigh'.", Effort),
            ("max_tokens: 64000 > 8192, which is the maximum allowed number of output tokens", Limit),
            ("`temperature` is deprecated for this model.", Temperature),
            ("`temperature` may only be set to 1 when thinking is enabled.", Temperature),
            ("speed: Extra inputs are not permitted", Extras),
        ] {
            assert_eq!(
                about(&json!({ "type": "invalid_request_error", "message": sentence })),
                Some(wish),
                "{sentence}"
            );
        }
        assert_eq!(about(&json!("this model does not support images")), Some(Image));
        assert_eq!(complaint(b"[{\"error\":{\"message\":\"Invalid thinking_level\"}}]"), Some(Effort));
        assert_eq!(complaint(b"{\"detail\":\"Invalid temperature\"}"), Some(Temperature));
        let detail = json!([{ "loc": ["body", "temperature"], "msg": "Input should be less than or equal to 1.5" }]);
        assert_eq!(complaint(json!({ "detail": detail }).to_string().as_bytes()), Some(Temperature));
        let detail = json!([{ "loc": ["body", "speed"], "msg": "Extra inputs are not permitted" }]);
        assert_eq!(complaint(json!({ "detail": detail }).to_string().as_bytes()), Some(Extras));
    }

    #[test]
    fn some_say_nothing() {
        assert_eq!(about(&json!({ "message": "Bad request", "param": null })), None);
        for sentence in ["Error from the upstream provider", "This revision of the model is gone"] {
            assert_eq!(about(&json!({ "message": sentence })), None, "{sentence}");
        }
        for body in ["", "<html>", "null", "[]", "{}", "7"] {
            assert_eq!(complaint(body.as_bytes()), None, "{body}");
        }
    }
}
