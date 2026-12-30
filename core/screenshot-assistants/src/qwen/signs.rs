//! What Qwen tells about itself, and what to make of it.

use serde_json::Value;

use crate::acp::is_since;
use crate::trouble::by_words;
use crate::{Kind, Trouble};

/// The oldest version that was looked at. What our settings mean to one before that, nobody knows.
const LEAST: [u32; 3] = [0, 31, 0];
/// It tries again after about 3, 6, 12, 24 and then every 30 seconds. Nobody waits for the third time.
const TRIES: u64 = 3;
const PAUSE: u64 = 8000;
/// Where little fits into a model, it makes the talk shorter on its own. It says so first, in the place of the model.
const SHORTENED: &str = "IMPORTANT: This conversation ";

pub(super) fn known(about: &Value) -> Result<(), Trouble> {
    if is_since(about, LEAST) { Ok(()) } else { Err(Trouble::new(Kind::Old, "qwen.old")) }
}

/// One that knows the question gives an answer.
pub(super) fn strange(trouble: Trouble) -> Trouble {
    if trouble.kind == Kind::Other { Trouble { kind: Kind::Strange, ..trouble } } else { trouble }
}

/// There must be nothing in the conversation but our instructions: no tool, and not a word of what the user has written
/// down for Qwen.
pub(super) fn only_talks(holds: &Value) -> Result<(), Trouble> {
    let holds = &holds["usage"];
    let all = |what: &str, is_fine: fn(&Value) -> bool| holds[what].as_array().is_some_and(|l| l.iter().all(is_fine));
    let none = |what| all(what, |_| false);
    let is_ours = |file: &Value| file["path"].as_str().is_some_and(|path| path.ends_with("/qwen/output-language.md"));
    let is_clean = none("builtinTools")
        && none("mcpTools")
        && none("memoryFiles")
        // The one of ours. The user's own would be in `.qwen`.
        && all("instructionFiles", is_ours)
        // They are only names on a list that no model gets to see.
        && all("skills", |skill| skill["tokens"] == 0 && skill["loaded"] == false)
        // When it fails to count, it says that there is nothing at all.
        && holds["contextWindowSize"].as_u64().is_some_and(|size| size > 0);
    if is_clean { Ok(()) } else { Err(Trouble::new(Kind::Strange, "qwen.unsafe")) }
}

/// What a conversation holds is only what the model is told about. Tools that are held back are still there, and could
/// be called by name.
pub(super) fn has_nothing_aside(all: &Value) -> Result<(), Trouble> {
    let is_empty = |what: &str| all[what].as_array().is_none_or(Vec::is_empty);
    let is_told = all["initialized"] == true && all["tools"].is_array();
    if is_told && is_empty("tools") && is_empty("errors") {
        Ok(())
    } else {
        Err(Trouble::new(Kind::Strange, "qwen.aside"))
    }
}

/// Programs of the user that are told every word.
pub(super) fn nobody_listens(hooks: &Value) -> Result<(), Trouble> {
    if hooks["disabled"] == true { Ok(()) } else { Err(Trouble::new(Kind::Strange, "qwen.overheard")) }
}

/// It is still there, but does not want to change over to what it was asked for.
pub(super) fn refused(trouble: &Trouble) -> bool {
    trouble.code.strip_prefix("qwen.model.").is_some_and(|code| code.parse::<i64>().is_ok())
}

/// Whether there is no point in waiting for the answer any more. If the server does not do as it should, Qwen tries
/// again for minutes and only mentions it.
pub(super) fn hopeless(note: &Value) -> Option<Kind> {
    let (method, params) = (&note["method"], &note["params"]);
    let said = params["update"]["content"]["text"].as_str().unwrap_or_default();
    if said.starts_with(SHORTENED) && said.contains("compressed") {
        return Some(Kind::Gone);
    }
    if method != "qwen/notify/session/retry-status" || params["active"] != true {
        return None;
    }
    let number = |what: &str| params[what].as_u64().unwrap_or(0);
    let kind = by_words(params["errorMessage"].as_str().unwrap_or_default());
    if matches!(kind, Some(Kind::Limit | Kind::Login | Kind::Model)) {
        return kind;
    }
    let server = if params["statusCode"].is_null() { Kind::Offline } else { Kind::Busy };
    (number("attempt") >= TRIES || number("delayMs") > PAUSE).then(|| kind.unwrap_or(server))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn versions() {
        let kind = |version: Value| {
            known(&json!({"agentInfo": {"name": "qwen-code", "version": version}})).err().map(|trouble| trouble.kind)
        };
        assert_eq!(["0.31.0", "0.32.1-nightly.3", "1.0.0"].map(|version| kind(json!(version))), [None; 3]);
        assert_eq!([json!("0.30.9"), json!("0"), json!("x"), json!(null)].map(kind), [Some(Kind::Old); 4]);
    }

    #[test]
    fn a_refusal_is_not_the_end_of_it() {
        let is_refused = |code: &str| refused(&Trouble::new(Kind::Other, code));
        assert!(is_refused("qwen.model.-32602") && is_refused("qwen.model.-32603"));
        let others = ["qwen.model", "qwen.model.late", "qwen.model.ended.9", "qwen.turn.-32603", "stopped"];
        assert!(!others.into_iter().any(is_refused));
    }

    #[test]
    fn what_a_conversation_may_hold() {
        let clean = json!({"contextWindowSize": 200000, "builtinTools": [], "mcpTools": [], "memoryFiles": [],
            "instructionFiles": [{"path": "../qwen/output-language.md", "tokens": 12}],
            "skills": [{"name": "review", "tokens": 0, "loaded": false}]});
        let is_fine = |usage: &Value| only_talks(&json!({"usage": usage})).is_ok();
        assert!(is_fine(&clean));
        for (what, more) in [
            ("builtinTools", json!([{"name": "read_file", "tokens": 594}])),
            ("mcpTools", json!([{"name": "mail"}])),
            ("memoryFiles", json!([{"path": "auto memory", "tokens": 737}])),
            ("instructionFiles", json!([{"path": "~/.qwen/QWEN.md", "tokens": 9}])),
            ("instructionFiles", json!([{"path": "~/.qwen/output-language.md", "tokens": 9}])),
            ("skills", json!([{"name": "review", "tokens": 61, "loaded": false}])),
            ("skills", json!([{"name": "review", "tokens": 0, "loaded": true}])),
            ("contextWindowSize", json!(0)),
            ("builtinTools", json!(null)),
            ("skills", json!(null)),
        ] {
            let mut usage = clean.clone();
            usage[what] = more;
            assert!(!is_fine(&usage), "{usage}");
        }
        assert!(only_talks(&json!(null)).is_err());
        for (told, is_fine) in [
            (json!({"initialized": true, "tools": []}), true),
            (json!({"initialized": true, "tools": [], "errors": []}), true),
            (json!({"initialized": true, "tools": [{"name": "team_create", "enabled": true}]}), false),
            (json!({"initialized": true, "tools": [], "errors": [{"kind": "tools"}]}), false),
            (json!({"initialized": false, "tools": []}), false),
            (json!({"initialized": true}), false),
            (json!(null), false),
        ] {
            assert_eq!(has_nothing_aside(&told).is_ok(), is_fine, "{told}");
        }
        let hooks = [json!({"disabled": true, "hooks": []}), json!({"disabled": false, "hooks": []}), json!({})];
        assert_eq!(hooks.map(|hooks| nobody_listens(&hooks).is_ok()), [true, false, false]);
    }

    #[test]
    fn when_trying_again_does_not_help() {
        let note = |attempt: u64, delay: u64, status: Value, words: &str| {
            hopeless(
                &json!({"method": "qwen/notify/session/retry-status", "params": {"sessionId": "s1", "active": true,
                "attempt": attempt, "maxRetries": 7, "delayMs": delay, "statusCode": status, "errorMessage": words}}),
            )
        };
        for (attempt, delay, status, words, wanted) in [
            (2, 3000, json!(429), "HTTP 429: week allocated quota exceeded.", Some(Kind::Limit)),
            (2, 3000, json!(500), "HTTP 500: Internal server error", None),
            (3, 6000, json!(500), "HTTP 500: Internal server error", Some(Kind::Busy)),
            (3, 6000, json!(429), "HTTP 429: Requests rate limit exceeded, please try again later.", Some(Kind::Busy)),
            (1, 60_000, json!(429), "Throttled", Some(Kind::Busy)),
            (2, 3000, json!(null), "Connection error.", None),
            (3, 6000, json!(null), "Connection error.", Some(Kind::Offline)),
            (3, 6000, json!(null), "something new", Some(Kind::Offline)),
        ] {
            assert_eq!(note(attempt, delay, status, words), wanted, "{words}");
        }
        let says = |text: &str| {
            let update = json!({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": text}});
            hopeless(&json!({"method": "session/update", "params": {"update": update}}))
        };
        let shortened =
            "IMPORTANT: This conversation approached the input token limit. A compressed context will be sent.";
        assert_eq!(says(shortened), Some(Kind::Gone));
        assert_eq!(["IMPORTANT: ", "{", ""].map(says), [None; 3]);
        for (method, active) in [("qwen/notify/session/retry-status", false), ("session/update", true)] {
            assert_eq!(hopeless(&json!({"method": method, "params": {"active": active, "attempt": 7}})), None);
        }
    }
}
