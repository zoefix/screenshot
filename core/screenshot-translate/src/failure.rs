//! Why there is no translation.

use serde_json::Value;

use crate::Way;
use crate::endpoint::Endpoint;
use crate::house::House;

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
const NAMES: [(&[&str], Failure); 9] = [
    // Requests that are still running have used up the budget. Once they are over, it is there again.
    (&["openrouter_in_flight_budget"], Failure::TooManyRequests { seconds: None }),
    (
        &[
            "credit_balance_exhausted",
            "billing_not_active",
            "billing_error",
            "payment_required",
            "insufficient_quota",
            "insufficient_balance",
            "exceeded_current_quota_error",
            "organization_spend_limit_exceeded",
            "organization_usage_limit_exceeded",
            "project_spend_limit_exceeded",
            "api_key_spend_limit_exceeded",
            "enforced_spend_limit_reached",
            "contract_spend_limit_reached",
            "arrearage",
            "allocationquota",
            "openrouter_guardrail_budget",
            "openrouter_workspace_budget",
            "openrouter_key_limit",
            "openrouter_credits",
        ],
        Failure::NoCredit,
    ),
    (
        &[
            "invalid_api_key",
            "invalidapikey",
            "api_key_invalid",
            "incorrect_api_key_error",
            "authentication",
            "authentication_error",
            "invalid_authentication_error",
            "authorized_error",
            "unauthenticated",
            "unauthorized",
            "permission_error",
            "permission_denied",
            "permission_denied_error",
        ],
        Failure::BadKey,
    ),
    (
        &[
            "model_not_found",
            "model_not_exist",
            "modelnotfound",
            "model_not_supported",
            "invalid_model",
            "resource_not_found_error",
        ],
        Failure::UnknownModel,
    ),
    (
        &[
            "request_too_large",
            "payload_too_large",
            "context_length_exceeded",
            "string_above_max_length",
            "string_too_long",
            "model_context_window_exceeded",
        ],
        Failure::TooLarge,
    ),
    (
        &[
            "refusal",
            "content_filter",
            "content_policy_violation",
            "content_blocked",
            "bio_policy",
            "misalignment_policy_violation",
            "image_content_policy_violation",
            "data_inspection_failed",
            "datainspectionfailed",
            "prohibited_content",
            "safety",
            "sensitive",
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
            "rate_limit_reached_error",
            "too_many_requests",
            "resource_exhausted",
            "quota_exceeded",
            "slow_down",
            "throttling",
            "limitrequests",
            "limit_requests",
            "limit_burst_rate",
        ],
        Failure::TooManyRequests { seconds: None },
    ),
    (
        &[
            "overloaded_error",
            "engine_overloaded_error",
            "server_is_overloaded",
            "service_unavailable",
            "server_unavailable",
            "unavailable",
            "server_error",
            "api_error",
            "internal",
            "internal_error",
            "internalerror",
            "timeout",
            "timeout_error",
            "gateway_timeout",
            "deadline_exceeded",
            "provider_overloaded",
            "provider_unavailable",
            "insufficient_system_resource",
            "network_error",
            "aborted",
            "cancelled",
            "failed",
        ],
        Failure::Overloaded,
    ),
    // The model did not get it into the form that was asked for.
    (&["schema_enforcement_failed"], Failure::NoAnswer),
];

impl Failure {
    /// Reads an answer whose status is not 200. `retry_after` is the header of that name.
    pub fn new(way: &Way, status: u16, body: &[u8], retry_after: Option<&str>) -> Self {
        let host = Endpoint::new(way.protocol, &way.endpoint).map(|endpoint| endpoint.host).unwrap_or_default();
        let failure = Self::told(status, body, retry_after);
        // What means an empty account to everybody else only means to wait a moment at Alibaba.
        if status == 429 && failure == Self::NoCredit && House::new(&way.service, &host) == House::Qwen {
            return Self::TooManyRequests { seconds: retry_after.and_then(|text| text.trim().parse().ok()) };
        }
        failure
    }

    fn told(status: u16, body: &[u8], retry_after: Option<&str>) -> Self {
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
        let is_error = |answer: &Value| answer.get("error").is_some_and(|error| !error.is_null());
        let choice = &event["choices"][0];
        // MiniMax has a number in every answer, which is 0 if everything is well.
        if let Some(number) = event["base_resp"]["status_code"].as_u64().filter(|number| *number > 0) {
            return Some(Self::of_minimax(number).unwrap_or(Self::Other { status: 0 }));
        }
        if is_error(event) || event["success"] == false || event["type"] == "error" {
            Some(Self::read(0, event))
        } else {
            is_error(choice).then(|| Self::read(0, choice))
        }
    }

    /// What a word such as `content_filter` says, if it is about a failure.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::among(&[name.to_ascii_lowercase()])
    }

    fn among(names: &[String]) -> Option<Self> {
        // Some go into detail behind the name, as in `Throttling.RateQuota` and `unauthenticated:no-credentials`.
        let first = |name: &String| name.split(['.', ':']).next().unwrap_or_default().to_owned();
        NAMES
            .iter()
            .find(|(known, _)| {
                names.iter().any(|name| known.contains(&name.as_str()) || known.contains(&&*first(name)))
            })
            .map(|&(_, failure)| failure)
    }

    pub(crate) fn read(status: u16, answer: &Value) -> Self {
        let error = answer.get("error").filter(|error| !error.is_null()).unwrap_or(answer);
        let sentence = |place: &Value| {
            let names = ["message", "msg", "detail"];
            names.iter().find_map(|name| place[*name].as_str()).or(place.as_str()).map(str::to_lowercase)
        };
        let message = sentence(error).or_else(|| sentence(answer)).unwrap_or_default();
        let details = error.get("details");
        let reasons = details.and_then(Value::as_array).into_iter().flatten().map(|detail| &detail["reason"]);
        // OpenRouter says the same to everybody in one more place, behind what the others would say.
        let metadata = &error["metadata"];
        let names = [
            &metadata["limit_source"],
            &metadata["error_type"],
            &error["error_type"],
            &answer["error_type"],
            &error["code"],
            &error["type"],
            &error["status"],
            &answer["code"],
        ];
        let names = names.into_iter().chain(details.map(|details| &details["error_code"])).chain(reasons);
        let names: Vec<String> = names.filter_map(Value::as_str).map(str::to_ascii_lowercase).collect();
        // In the middle of a stream some send the status along.
        let sent = || error["code"].as_u64().and_then(|code| u16::try_from(code).ok()).filter(|code| *code < 600);
        let status = if status == 0 { sent().unwrap_or(0) } else { status };
        Self::numbered(status, error, answer, &message)
            .or_else(|| Self::described(status, &message))
            .or_else(|| Self::among(&names))
            .unwrap_or_else(|| Self::from_status(status, answer.get("error").is_some_and(Value::is_object)))
    }

    /// Two services have numbers of their own: Zhipu as the code of the error, and MiniMax at the end of the message.
    fn numbered(status: u16, error: &Value, answer: &Value, message: &str) -> Option<Self> {
        let number = |value: &Value| value.as_u64().or_else(|| value.as_str()?.parse().ok());
        let codes = [&error["code"], &error["type"], &answer["code"]];
        // Mistral uses some of these for something else, but then it is its own fault.
        let codes = if status < 500 { &codes[..] } else { &[] };
        match codes.iter().find_map(|code| number(code)).unwrap_or_default() {
            1000..=1005 | 1110..=1112 | 1220 | 1315 => return Some(Self::BadKey),
            1113 | 1304 | 1308..=1310 | 1314 | 1316..=1321 => return Some(Self::NoCredit),
            1211 | 1311 => return Some(Self::UnknownModel),
            1261 | 3059 => return Some(Self::TooLarge),
            1301 => return Some(Self::Refused),
            1302 | 1303 | 1313 => return Some(Self::TooManyRequests { seconds: None }),
            1200 | 1230 | 1234 | 1305 => return Some(Self::Overloaded),
            _ => {}
        }
        let code = message.trim_end_matches(')').rsplit_once('(').filter(|_| message.ends_with(')'))?.1;
        Self::of_minimax(code.parse().ok()?)
    }

    fn of_minimax(number: u64) -> Option<Self> {
        match number {
            1004 | 2049 => Some(Self::BadKey),
            1008 | 2053 | 2056 | 2067 => Some(Self::NoCredit),
            1026 | 1027 => Some(Self::Refused),
            1002 | 1039 | 1041 | 1045 | 2045..=2047 | 2062 => Some(Self::TooManyRequests { seconds: None }),
            2022 | 2061 | 2068 | 2069 => Some(Self::UnknownModel),
            1000 | 1001 | 1013 | 1024 | 1033 | 2064 | 2066 => Some(Self::Overloaded),
            _ => None,
        }
    }

    /// Some errors only have a name for many different things, and a sentence for people.
    fn described(status: u16, message: &str) -> Option<Self> {
        let says = |parts: &[&str]| parts.iter().all(|part| message.contains(part));
        if says(&["credit balance is too low"])
            || says(&["reached your specified", "usage limits"])
            || says(&["insufficient", "balance"])
            || says(&["budget limit exceeded"])
        {
            Some(Self::NoCredit)
        } else if says(&["model", "not exist"]) || says(&["model", "not found"]) || says(&["invalid model"]) {
            Some(Self::UnknownModel)
        } else if says(&["content exists risk"]) {
            Some(Self::Refused)
        } else if says(&["prompt is too long"])
            || says(&["maximum context length"])
            || says(&["input token length too long"])
        {
            Some(Self::TooLarge)
        } else if says(&["country", "not supported"]) || says(&["not available in your region"]) {
            Some(Self::Other { status })
        } else if status == 400 && says(&["incorrect api key"]) {
            // xAI does not say it with the status.
            Some(Self::BadKey)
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
        Failure::told(status, body.to_string().as_bytes(), None)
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
        assert_eq!(failure(400, &json!({ "error": { "message": "Content Exists Risk" } })), Refused);
    }

    /// Whoever reads only the status would tell the user that the key is wrong.
    #[test]
    fn reads_the_errors_of_openrouter() {
        let chat = |status: u16, metadata: Value| {
            failure(status, &json!({ "error": { "code": status, "message": "", "metadata": metadata } }))
        };
        assert_eq!(chat(403, json!({ "error_type": "refusal" })), Refused);
        assert_eq!(chat(403, json!({ "error_type": "content_policy_violation" })), Refused);
        assert_eq!(chat(403, json!({ "limit_source": "openrouter_guardrail_budget" })), NoCredit);
        assert_eq!(chat(403, json!({ "limit_source": "openrouter_key_limit" })), NoCredit);
        assert_eq!(chat(403, json!({ "error_type": "permission_denied" })), BadKey);
        assert_eq!(chat(503, json!({ "error_type": "provider_overloaded" })), Overloaded);
        let running =
            json!({ "error": { "code": 402, "metadata": { "limit_source": "openrouter_in_flight_budget" } } });
        let failure_of = |body: &Value| Failure::told(402, body.to_string().as_bytes(), Some("4"));
        assert_eq!(failure_of(&running), TooManyRequests { seconds: Some(4) });
        let region = json!({ "error": { "code": 403, "message": "This model is not available in your region." } });
        assert_eq!(failure(403, &region), Other { status: 403 });

        let messages = json!({ "type": "invalid_request_error", "message": "", "error_type": "refusal" });
        assert_eq!(failure(403, &json!({ "type": "error", "error": messages })), Refused);
        let response = json!({ "status": "failed", "error": { "code": "invalid_prompt", "message": "" }, "error_type": "refusal" });
        assert_eq!(Failure::read(0, &response), Refused);
    }

    #[test]
    fn reads_the_errors_of_mistral() {
        let error = |status, kind: &str, message: &str, code: &str| {
            failure(status, &json!({ "object": "error", "message": message, "type": kind, "code": code }))
        };
        assert_eq!(error(400, "invalid_model", "Invalid model: x", "1500"), UnknownModel);
        assert_eq!(error(402, "", "Out of credits.", "2308"), NoCredit);
        assert_eq!(error(500, "", "Service unavailable.", "1000"), Overloaded);
        assert_eq!(error(400, "invalid_request_prompt", "", "3059"), TooLarge);
        assert_eq!(failure(401, &json!({ "detail": "Invalid API Key" })), BadKey);
    }

    #[test]
    fn reads_the_errors_of_minimax() {
        let answer =
            |number: u16| json!({ "choices": [], "base_resp": { "status_code": number, "status_msg": "Secret text" } });
        for (number, expected) in [
            (0, None),
            (1002, Some(TooManyRequests { seconds: None })),
            (1004, Some(BadKey)),
            (1008, Some(NoCredit)),
            (1013, Some(Overloaded)),
            (1027, Some(Refused)),
            (2013, Some(Other { status: 0 })),
        ] {
            assert_eq!(Failure::in_stream(&answer(number)), expected, "{number}");
        }
    }

    /// OpenAI has the same words for an account without money.
    #[test]
    fn an_empty_account_is_not_the_same_everywhere() {
        let body = json!({ "error": { "code": "insufficient_quota", "message": "You exceeded your current quota" } });
        let failure = |service: &str, endpoint: &str, status| {
            let way = Way {
                service: service.into(),
                protocol: crate::Protocol::Chat,
                endpoint: endpoint.into(),
                model: "m".into(),
            };
            Failure::new(&way, status, body.to_string().as_bytes(), Some("3"))
        };
        assert_eq!(failure("openai", "https://api.openai.com/v1", 429), NoCredit);
        assert_eq!(failure("qwen", "https://example.com/v1", 429), TooManyRequests { seconds: Some(3) });
        let free = json!({ "error": { "code": "AllocationQuota.FreeTierOnly", "message": "" } });
        assert_eq!(Failure::told(403, free.to_string().as_bytes(), None), NoCredit);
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
                assert_eq!(Failure::told(status, body.as_bytes(), None), expected, "{status} {body}");
            }
        }
        let endless = "[".repeat(1_000_000);
        assert_eq!(Failure::told(400, endless.as_bytes(), None), Other { status: 400 });
        assert_eq!(Failure::told(400, &[0xFF, 0xFE], None), Other { status: 400 });
    }

    #[test]
    fn says_how_long_to_wait() {
        for (header, seconds) in
            [("30", Some(30)), (" 7 ", Some(7)), ("Tue, 29 Dec 2026 08:00:00 GMT", None), ("-1", None), ("", None)]
        {
            assert_eq!(Failure::told(429, b"{}", Some(header)), TooManyRequests { seconds }, "{header}");
        }
        assert_eq!(Failure::told(401, b"{}", Some("30")), BadKey);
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
