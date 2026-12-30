//! Why there is no translation.

use serde_json::Value;

/// What is said about an error is short. Anything longer is something else, such as a web page.
const MAX_BODY: usize = 64 * 1024;

/// Why a service has not translated anything, or has stopped in the middle. Never contains any text of the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The service does not accept the key, or not for this.
    BadKey,
    /// The account is out of money, or has reached the limit that its owner has set.
    NoCredit,
    /// Too many requests or too much text in a short time. The seconds are how long to wait, if the service says so.
    TooManyRequests {
        seconds: Option<u32>,
    },
    UnknownModel,
    /// The service has too much to do, or a problem of its own.
    Overloaded,
    /// The image and the texts are more than the model takes.
    TooLarge,
    /// The service does not want to translate this.
    Refused,
    /// There was an answer, but no translation in it.
    NoAnswer,
    /// Anything else, with the status of HTTP. It is 0 if the error came later, in the middle of the stream.
    Other {
        status: u16,
    },
}

/// What the services call their errors, in lowercase. Where an error has several names, the first group counts.
const NAMES: [(&[&str], Failure); 7] = [
    (
        &[
            "credit_balance_exhausted",
            "billing_not_active",
            "billing_error",
            "payment_required",
            "insufficient_quota",
            "insufficient_balance",
            "organization_spend_limit_exceeded",
            "organization_usage_limit_exceeded",
            "project_spend_limit_exceeded",
            "api_key_spend_limit_exceeded",
            "enforced_spend_limit_reached",
            "arrearage",
        ],
        Failure::NoCredit,
    ),
    (
        &[
            "invalid_api_key",
            "invalidapikey",
            "api_key_invalid",
            "authentication",
            "authentication_error",
            "permission_error",
            "permission_denied",
        ],
        Failure::BadKey,
    ),
    (&["model_not_found", "model_not_exist", "modelnotfound"], Failure::UnknownModel),
    (
        &["request_too_large", "context_length_exceeded", "string_above_max_length", "model_context_window_exceeded"],
        Failure::TooLarge,
    ),
    (
        &[
            "refusal",
            "content_filter",
            "content_policy_violation",
            "content_blocked",
            "data_inspection_failed",
            "datainspectionfailed",
            "prohibited_content",
            "safety",
            "recitation",
            "language",
            "spii",
            "blocklist",
        ],
        Failure::Refused,
    ),
    (
        &[
            "rate_limit_exceeded",
            "rate_limit_error",
            "too_many_requests",
            "resource_exhausted",
            "quota_exceeded",
            "slow_down",
        ],
        Failure::TooManyRequests { seconds: None },
    ),
    (
        &[
            "overloaded_error",
            "server_is_overloaded",
            "service_unavailable",
            "unavailable",
            "server_error",
            "api_error",
            "internal",
            "internal_error",
            "timeout_error",
            "deadline_exceeded",
            "insufficient_system_resource",
            "aborted",
            "cancelled",
            "failed",
        ],
        Failure::Overloaded,
    ),
];

impl Failure {
    /// Reads an answer whose status is not 200. `retry_after` is the header of that name.
    pub fn new(status: u16, body: &[u8], retry_after: Option<&str>) -> Self {
        let body = body.get(..MAX_BODY).unwrap_or(body);
        let answer = serde_json::from_slice(body).unwrap_or(Value::Null);
        // The compatible interface of Gemini puts the error into a list.
        let answer = answer.get(0).unwrap_or(&answer);
        match Self::read(status, answer) {
            Self::TooManyRequests { .. } => {
                let seconds = retry_after.and_then(|text| text.trim().parse().ok());
                Self::TooManyRequests { seconds: seconds.or_else(|| delay(answer)) }
            }
            failure => failure,
        }
    }

    /// Reads an event of a stream, or an answer that is an error in spite of its status.
    pub(crate) fn in_stream(event: &Value) -> Option<Self> {
        let is_error = event.get("error").is_some_and(|error| !error.is_null());
        is_error.then(|| Self::read(0, event))
    }

    /// What a word such as `content_filter` says, if it is about a failure.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::among(&[name.to_ascii_lowercase()])
    }

    fn among(names: &[String]) -> Option<Self> {
        NAMES
            .iter()
            .find(|(known, _)| names.iter().any(|name| known.contains(&name.as_str())))
            .map(|&(_, failure)| failure)
    }

    fn read(status: u16, answer: &Value) -> Self {
        let error = answer.get("error").unwrap_or(answer);
        let message = error.get("message").unwrap_or(error).as_str().unwrap_or_default().to_lowercase();
        let details = error.get("details");
        let reasons = details.and_then(Value::as_array).into_iter().flatten().map(|detail| &detail["reason"]);
        let names = [&error["code"], &error["type"], &error["status"]];
        let names = names.into_iter().chain(details.map(|details| &details["error_code"])).chain(reasons);
        let names: Vec<String> = names.filter_map(Value::as_str).map(str::to_ascii_lowercase).collect();
        Self::described(status, &message)
            .or_else(|| Self::among(&names))
            .unwrap_or_else(|| Self::from_status(status, answer.get("error").is_some_and(Value::is_object)))
    }

    /// Some errors only have a name for many different things, and a sentence for people.
    fn described(status: u16, message: &str) -> Option<Self> {
        let says = |parts: &[&str]| parts.iter().all(|part| message.contains(part));
        if says(&["credit balance is too low"]) || says(&["reached your specified", "usage limits"]) {
            Some(Self::NoCredit)
        } else if says(&["model", "not exist"]) || says(&["model", "not found"]) {
            Some(Self::UnknownModel)
        } else if says(&["prompt is too long"]) || says(&["maximum context length"]) {
            Some(Self::TooLarge)
        } else if says(&["country", "not supported"]) {
            Some(Self::Other { status })
        } else {
            None
        }
    }

    fn from_status(status: u16, is_explained: bool) -> Self {
        match status {
            401 | 403 => Self::BadKey,
            402 => Self::NoCredit,
            // Without an explanation it is the address that does not exist.
            404 if is_explained => Self::UnknownModel,
            413 => Self::TooLarge,
            429 => Self::TooManyRequests { seconds: None },
            500.. => Self::Overloaded,
            _ => Self::Other { status },
        }
    }
}

/// How long to wait, the way Google says it: `"retryDelay": "34s"`.
fn delay(answer: &Value) -> Option<u32> {
    let details = answer.get("error")?.get("details")?.as_array()?;
    let delay = details.iter().find_map(|detail| detail.get("retryDelay")?.as_str())?;
    let seconds: f64 = delay.strip_suffix('s')?.parse().ok()?;
    Some(seconds.ceil() as u32)
}

#[cfg(test)]
mod tests {
    use super::Failure::{BadKey, NoCredit, Other, Overloaded, Refused, TooLarge, TooManyRequests, UnknownModel};
    use super::*;
    use serde_json::json;

    fn failure(status: u16, body: &Value) -> Failure {
        Failure::new(status, body.to_string().as_bytes(), None)
    }

    #[test]
    fn reads_the_errors_of_openai() {
        let error = |status, kind: &str, code: Value| {
            failure(
                status,
                &json!({ "error": { "message": "Secret text", "type": kind, "param": null, "code": code } }),
            )
        };
        let busy = TooManyRequests { seconds: None };
        assert_eq!(error(401, "invalid_request_error", json!("invalid_api_key")), BadKey);
        assert_eq!(error(403, "invalid_request_error", Value::Null), BadKey);
        assert_eq!(error(429, "insufficient_quota", json!("credit_balance_exhausted")), NoCredit);
        assert_eq!(error(429, "insufficient_quota", json!("insufficient_quota")), NoCredit);
        assert_eq!(error(429, "tokens", json!("rate_limit_exceeded")), busy);
        assert_eq!(error(404, "invalid_request_error", json!("model_not_found")), UnknownModel);
        assert_eq!(error(400, "invalid_request_error", json!("context_length_exceeded")), TooLarge);
        assert_eq!(error(400, "image_generation_user_error", json!("content_policy_violation")), Refused);
        assert_eq!(error(400, "invalid_request_error", Value::Null), Other { status: 400 });
        assert_eq!(error(503, "service_unavailable_error", json!("server_is_overloaded")), Overloaded);
        assert_eq!(error(500, "server_error", Value::Null), Overloaded);
        let region = json!({ "error": { "message": "Country, region, or territory not supported" } });
        assert_eq!(failure(403, &region), Other { status: 403 });
    }

    #[test]
    fn reads_the_errors_of_anthropic() {
        let error = |status, kind: &str, message: &str, details: Value| {
            let error = json!({ "type": kind, "message": message, "details": details });
            failure(status, &json!({ "type": "error", "error": error, "request_id": "req_1" }))
        };
        let limit = "You have reached your specified API usage limits. You will regain access on 2027-01-01.";
        let long = "prompt is too long: 210000 tokens > 200000 maximum";
        let spent = json!({ "error_code": "enforced_spend_limit_reached" });
        assert_eq!(error(401, "authentication_error", "invalid x-api-key", Value::Null), BadKey);
        assert_eq!(error(403, "permission_error", "", Value::Null), BadKey);
        assert_eq!(error(402, "billing_error", "", Value::Null), NoCredit);
        assert_eq!(error(400, "invalid_request_error", limit, Value::Null), NoCredit);
        assert_eq!(error(429, "rate_limit_error", "", spent), NoCredit);
        assert_eq!(error(429, "rate_limit_error", "", Value::Null), TooManyRequests { seconds: None });
        assert_eq!(error(404, "not_found_error", "model: claude-x", Value::Null), UnknownModel);
        assert_eq!(error(413, "request_too_large", "", Value::Null), TooLarge);
        assert_eq!(error(400, "invalid_request_error", long, Value::Null), TooLarge);
        assert_eq!(error(504, "timeout_error", "", Value::Null), Overloaded);
        assert_eq!(error(529, "overloaded_error", "", Value::Null), Overloaded);
    }

    #[test]
    fn reads_the_errors_of_gemini() {
        let named = |status, code: &str| failure(status, &json!({ "error": { "code": code, "message": "" } }));
        assert_eq!(named(401, "authentication"), BadKey);
        assert_eq!(named(402, "payment_required"), NoCredit);
        assert_eq!(named(404, "model_not_found"), UnknownModel);
        assert_eq!(named(400, "prohibited_content"), Refused);
        assert_eq!(named(503, "service_unavailable"), Overloaded);

        let detail = json!({ "@type": "type.googleapis.com/google.rpc.ErrorInfo", "reason": "API_KEY_INVALID" });
        let error = json!({ "code": 400, "message": "", "status": "INVALID_ARGUMENT", "details": [detail] });
        assert_eq!(failure(400, &json!({ "error": error })), BadKey);
        let retry = json!({ "@type": "type.googleapis.com/google.rpc.RetryInfo", "retryDelay": "34.07s" });
        let error = json!({ "code": 429, "message": "", "status": "RESOURCE_EXHAUSTED", "details": [retry] });
        assert_eq!(failure(429, &json!([{ "error": error }])), TooManyRequests { seconds: Some(35) });
    }

    #[test]
    fn reads_the_errors_of_other_services() {
        assert_eq!(failure(402, &json!({ "error": { "message": "Insufficient Balance" } })), NoCredit);
        assert_eq!(failure(400, &json!({ "error": { "message": "Model Not Exist" } })), UnknownModel);
        assert_eq!(failure(404, &json!({ "error": "model 'x' not found" })), UnknownModel);
        assert_eq!(failure(400, &json!({ "error": { "code": "Arrearage", "message": "" } })), NoCredit);
        assert_eq!(failure(422, &json!({ "error": { "message": "" } })), Other { status: 422 });
    }

    #[test]
    fn does_without_an_explanation() {
        for (status, expected) in [
            (401, BadKey),
            (402, NoCredit),
            (404, Other { status: 404 }),
            (413, TooLarge),
            (429, TooManyRequests { seconds: None }),
            (502, Overloaded),
            (599, Overloaded),
            (302, Other { status: 302 }),
            (0, Other { status: 0 }),
        ] {
            for body in ["", "<html>Not Found</html>", "{", "null", "[]", "{}", "7", "\"\"", "{\"error\":null}"] {
                assert_eq!(Failure::new(status, body.as_bytes(), None), expected, "{status} {body}");
            }
        }
        let endless = "[".repeat(1_000_000);
        assert_eq!(Failure::new(400, endless.as_bytes(), None), Other { status: 400 });
        assert_eq!(Failure::new(400, &[0xFF, 0xFE], None), Other { status: 400 });
    }

    #[test]
    fn says_how_long_to_wait() {
        for (header, seconds) in
            [("30", Some(30)), (" 7 ", Some(7)), ("Tue, 29 Dec 2026 08:00:00 GMT", None), ("-1", None), ("", None)]
        {
            assert_eq!(Failure::new(429, b"{}", Some(header)), TooManyRequests { seconds }, "{header}");
        }
        assert_eq!(Failure::new(401, b"{}", Some("30")), BadKey);
    }

    #[test]
    fn finds_errors_in_a_stream() {
        let event = json!({ "type": "error", "error": { "type": "overloaded_error", "message": "Overloaded" } });
        assert_eq!(Failure::in_stream(&event), Some(Overloaded));
        assert_eq!(Failure::in_stream(&json!({ "error": { "message": "x" } })), Some(Other { status: 0 }));
        assert_eq!(Failure::in_stream(&json!({ "error": null, "choices": [] })), None);
        assert_eq!(Failure::in_stream(&json!({ "choices": [] })), None);
        assert_eq!((Failure::named("SAFETY"), Failure::named("stop")), (Some(Refused), None));
    }
}
