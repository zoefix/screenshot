use std::fmt;

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// The program is not installed.
    Missing,
    /// It is too old to only answer: it would hold the tools of the user.
    Old,
    /// It has not got what the versions have that were tried out, so nobody knows what it would do.
    Strange,
    /// macOS does not let it be started without what the app may do, such as recording the screen.
    Rights,
    /// Nobody is signed in.
    Login,
    /// The allowance is used up.
    Limit,
    /// No connection to the company of the assistant.
    Offline,
    /// There is a connection, but no answer in time.
    Slow,
    /// Too many people at once. It passes by itself.
    Busy,
    /// There is no model of the name that was chosen, or not for this account. Or there is none that may be used before
    /// the user has chosen it.
    Model,
    /// The conversation or its process is gone. Beginning again helps.
    Gone,
    Other,
}

/// What went wrong. `code` comes from a fixed set of names and never from what an assistant wrote, so it can be shown
/// and logged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trouble {
    pub kind: Kind,
    pub code: String,
}

impl Trouble {
    pub(crate) fn new(kind: Kind, code: &str) -> Self {
        let code = code.chars().filter(|c| c.is_ascii_alphanumeric() || "._-".contains(*c)).take(60).collect();
        Self { kind, code }
    }
}

impl fmt::Display for Trouble {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?} ({})", self.kind, self.code)
    }
}

impl std::error::Error for Trouble {}

/// Assistants often explain themselves in words only. The order matters: a used-up allowance is also reported as
/// "429", and a missing sign-in as a broken stream.
pub(crate) fn by_words(text: &str) -> Option<Kind> {
    // Asking too often is not an allowance that is used up, though it sounds like it.
    let text = text.to_lowercase().replace('’', "'").replace("rate limit reached", "rate limit");
    let kinds = [
        (Kind::Limit, &LIMIT[..]),
        (Kind::Login, &LOGIN),
        (Kind::Strange, &STRANGE),
        (Kind::Model, &MODEL),
        (Kind::Gone, &GONE),
        (Kind::Offline, &OFFLINE),
        (Kind::Busy, &BUSY),
    ];
    kinds.into_iter().find(|(_, words)| words.iter().any(|word| text.contains(word))).map(|(kind, _)| kind)
}

const LIMIT: [&str; 20] = [
    "usage limit",
    "usage_limit_reached",
    "limit reached",
    "hit your limit",
    "you've hit your",
    "out of extra usage",
    "credit balance is too low",
    "quota exceeded",
    "quota reached",
    "exhausted your capacity",
    "exhausted your daily quota",
    "insufficient_quota",
    "insufficient quota",
    "insufficient balance",
    "insufficient credit",
    "quota exhausted",
    "exceeded your current quota",
    "account is in good standing",
    "request failed (402)",
    "billing_error",
];
const LOGIN: [&str; 32] = [
    "/login",
    "invalid api key",
    "invalid api-key",
    "incorrect api key",
    "no api-key provided",
    "invalid access token",
    "not logged in",
    "not signed in",
    "please log in",
    "please sign in",
    "sign in again",
    "login required",
    "authentication_error",
    "authentication_failed",
    "not authenticated",
    "authentication required",
    "oauth token has expired",
    "oauth session expired",
    "could not be refreshed",
    "refresh token was already used",
    "codex login",
    "401 unauthorized",
    "status 401",
    "http 401",
    "error: 401",
    "(code 401)",
    "request failed (401)",
    "sign in to deepseek",
    "no api key for",
    "authentication fails",
    "credentials-local:",
    ".credentials.yaml.lock",
];
const STRANGE: [&str; 1] = ["dsh: startup failed"];
const MODEL: [&str; 5] = [
    "model_not_found",
    "model not found",
    "model not exist",
    "does not exist or you do not have access",
    "access to model denied",
];
const GONE: [&str; 4] = ["no rollout found", "session not found", "conversation not found", "no conversation found"];
const OFFLINE: [&str; 19] = [
    "unable to connect",
    "connection refused",
    "connection reset",
    "connection dropped",
    "connection failed",
    "connection error",
    "fetch failed",
    "und_err_",
    "can't reach",
    "no internet",
    "network is unreachable",
    "no such host",
    "dns error",
    "failed to lookup",
    "waiting for network",
    "i/o timeout",
    "plan model not specified",
    "transport failed",
    "could not reach",
];
const BUSY: [&str; 11] = [
    "rate limit",
    "rate_limit",
    "429",
    "resource_exhausted",
    "at capacity",
    "overloaded",
    "unavailable",
    "too busy",
    "(code 5",
    "request failed (5",
    "deadline_exceeded",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_to_kinds() {
        for (text, kind) in [
            ("You are not signed in. Run agy and sign in.", Some(Kind::Login)),
            ("Individual quota reached. Resets in 127h14m10s.", Some(Kind::Limit)),
            ("RESOURCE_EXHAUSTED (code 429): You’ve hit your weekly limit", Some(Kind::Limit)),
            ("RESOURCE_EXHAUSTED (code 429)", Some(Kind::Busy)),
            ("UNAVAILABLE (code 503)", Some(Kind::Busy)),
            ("unexpected status 401 Unauthorized: Missing bearer", Some(Kind::Login)),
            ("stream disconnected: Connection refused (os error 61)", Some(Kind::Offline)),
            ("failed to construct executor: plan model not specified; you", Some(Kind::Offline)),
            ("Session not found", Some(Kind::Gone)),
            ("Internal error: turn failed: Sign in to DeepSeek to use the account provider.", Some(Kind::Login)),
            ("llm-deepseek: no API key for provider route \"deepseek-official\"; store…", Some(Kind::Login)),
            ("Internal error: turn failed: Insufficient Balance", Some(Kind::Limit)),
            ("Internal error: turn failed: DeepSeek Messages request failed (402)", Some(Kind::Limit)),
            ("Internal error: turn failed: Authentication Fails (auth header format should be…", Some(Kind::Login)),
            ("Internal error: turn failed: Model Not Exist", Some(Kind::Model)),
            ("Internal error: turn failed: Rate limit reached for requests", Some(Kind::Busy)),
            ("Internal error: turn failed: DeepSeek Messages request failed (503)", Some(Kind::Busy)),
            ("Internal error: turn failed: DeepSeek Messages transport failed", Some(Kind::Offline)),
            ("404 The model `x` does not exist or you do not have access to it.", Some(Kind::Model)),
            ("403 Access to model denied. Please make sure you are eligible for it.", Some(Kind::Model)),
            ("Internal error\n401 Incorrect API key provided.", Some(Kind::Login)),
            ("HTTP 429: week allocated quota exceeded.", Some(Kind::Limit)),
            ("HTTP 429: You exceeded your current quota, please check your plan.", Some(Kind::Limit)),
            ("400 Access denied, please make sure your account is in good standing.", Some(Kind::Limit)),
            ("Internal error\nConnection error. (cause: fetch failed)", Some(Kind::Offline)),
            ("terminated (cause: UND_ERR_SOCKET: other side closed)", Some(Kind::Offline)),
            ("dsh: startup failed: 3 required plugins did not activate", Some(Kind::Strange)),
            ("dsh: startup failed: Error: credentials-local: invalid document", Some(Kind::Login)),
            ("dsh: startup failed: EPERM, open '/x/.dsh/.credentials.yaml.lock'", Some(Kind::Login)),
            ("something else", None),
        ] {
            assert_eq!(by_words(text), kind, "{text}");
        }
    }

    #[test]
    fn codes_carry_no_text() {
        assert_eq!(Trouble::new(Kind::Other, "codex 我的秘密 a@b.c /Users/x").code, "codexab.cUsersx");
        assert!(Trouble::new(Kind::Other, &"x".repeat(500)).code.len() <= 60);
    }
}
