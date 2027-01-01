//! The conversations, against a stand-in for each of the assistants.
#![cfg(any(unix, windows))]

mod stage;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use screenshot_assistants::{Assistant, Effort, End, Kind, Picture, Question, Stop, begin, look};
use serde_json::{Value, json};
use stage::{Stage, ask, cut, question};

const ANSWER: &str = r#"{"items":[{"id":1,"text":"開始"}]}"#;

fn answers() -> Value {
    json!({"turns": [[{"say": "{\"items\":[{\"id\":1,"}, {"say": "\"text\":\"開始"}, {"wait": 20}, {"say": "\"}]}"}]]})
}

#[test]
fn all_of_them_answer() {
    for assistant in Assistant::ALL {
        let stage = Stage::new(&answers());
        let mut session = stage.begin(assistant).unwrap();
        for _ in 0..3 {
            assert_eq!(ask(&mut session, "Start"), (ANSWER.into(), Ok(End::Finished)), "{assistant:?}");
        }
        assert_eq!(stage.starts().len(), 1, "{assistant:?} is one process for all questions");
        drop(session);
        assert_eq!(stage.running(), 0);
        assert_eq!(stage.told().last().unwrap(), "left", "{assistant:?} has left by itself");
    }
}

#[test]
fn they_begin_in_an_empty_folder_and_see_little_of_this_computer() {
    let known = "HOME USER LOGNAME SHELL LANG LC_ALL LC_CTYPE TMPDIR PATH HTTP_PROXY HTTPS_PROXY ALL_PROXY NO_PROXY \
        http_proxy https_proxy all_proxy no_proxy CODEX_HOME BROWSER AGY_CLI_DISABLE_AUTO_UPDATE \
        __CF_USER_TEXT_ENCODING DSH_HOME DSH_TELEMETRY_DISABLED SCREENSHOT_SIGN_IN SCREENSHOT_INSTRUCTIONS QWEN_HOME \
        QWEN_RUNTIME_DIR QWEN_CODE_SYSTEM_DEFAULTS_PATH QWEN_CODE_NO_RELAUNCH QWEN_CODE_MODELS_DEV_REFRESH \
        QWEN_SYSTEM_MD QWEN_WRITE_SYSTEM_MD QWEN_TELEMETRY_ENABLED QWEN_USAGE_STATISTICS_ENABLED \
        QWEN_DISABLE_AUTO_TITLE QWEN_DEBUG_LOG_FILE QWEN_CODE_SAFE_MODE QWEN_CODE_SIMPLE QWEN_CODE_ENABLE_OMNI \
        QWEN_CODE_ENABLE_AGENT_TEAM QWEN_CODE_ENABLE_AGENT_COLLABORATION QWEN_CODE_ENABLE_ARTIFACT \
        QWEN_CODE_ENABLE_LSP QWEN_CODE_ENABLE_WORKFLOWS QWEN_SANDBOX QWEN_CODE_UNATTENDED_RETRY DEBUG DEBUG_MODE \
        ENABLE_WEB_SEARCH";
    // Names have no case on Windows, and the system adds some that no program can do without.
    let of_windows = "SYSTEMROOT SYSTEMDRIVE WINDIR COMSPEC PATHEXT OS NUMBER_OF_PROCESSORS PROCESSOR_ARCHITECTURE \
        PROGRAMDATA PROGRAMFILES PROGRAMFILES(X86) PROGRAMW6432 COMMONPROGRAMFILES USERPROFILE HOMEDRIVE HOMEPATH \
        USERNAME APPDATA LOCALAPPDATA TEMP TMP";
    for assistant in Assistant::ALL {
        let stage = Stage::new(&answers());
        let mut session = stage.begin(assistant).unwrap();
        let _ = ask(&mut session, "Start");
        let start = &stage.starts()[0];
        for name in start["env"].as_array().unwrap() {
            let is_fine = known.split_whitespace().any(|known| name == known);
            let name = name.as_str().unwrap().to_uppercase();
            let is_fine = is_fine || (cfg!(windows) && of_windows.split_whitespace().any(|known| name == known));
            assert!(is_fine, "{assistant:?} got {name}");
        }
        let room = Path::new(start["cwd"].as_str().unwrap());
        assert!(room.ends_with("work/room"));
        assert_eq!(fs::read_dir(room).unwrap().count(), 0, "{assistant:?}");
    }
}

#[test]
fn a_picture_goes_only_where_it_can_be_seen() {
    let picture = Picture { base64: "AAAA".into(), media_type: "image/jpeg".into() };
    let question = Question { picture: Some(picture), ..question("Start") };
    for (assistant, script, sees) in [
        (Assistant::Codex, answers(), true),
        (Assistant::Agy, answers(), true),
        (Assistant::Agy, json!({"blind": true, "turns": answers()["turns"]}), false),
        (Assistant::Dsh, answers(), false),
        (Assistant::Qwen, answers(), true),
    ] {
        let stage = Stage::new(&script);
        let mut session = stage.begin(assistant).unwrap();
        assert_eq!(session.sees(), sees, "{assistant:?}");
        session.ask(&question, &Stop::never(), &mut |_| {}).unwrap();
        if assistant == Assistant::Codex {
            let image = &stage.asked("turn/start")[0]["input"][0];
            assert_eq!((&image["type"], &image["url"]), (&json!("image"), &json!("data:image/jpeg;base64,AAAA")));
        } else {
            let parts = &stage.asked("session/prompt")[0]["prompt"];
            let kinds: Vec<_> = parts.as_array().unwrap().iter().map(|part| part["type"].clone()).collect();
            assert_eq!(kinds, if sees { vec!["image", "text"] } else { vec!["text"] }, "{assistant:?}");
        }
    }
}

#[test]
fn codex_gets_a_conversation_without_tools() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Codex).unwrap();
    let _ = ask(&mut session, "Start");
    let wish = &stage.asked("thread/start")[0];
    for (name, wanted) in [
        ("sandbox", json!("read-only")),
        ("approvalPolicy", json!("never")),
        ("ephemeral", json!(true)),
        ("isolatedDynamicTools", json!(true)),
        ("dynamicTools", json!([])),
        ("environments", json!([])),
        ("modelProvider", json!("openai")),
        ("model", json!("gpt-6-luna")),
    ] {
        assert_eq!(wish[name], wanted, "{name}");
    }
    assert!(wish["baseInstructions"].as_str().unwrap().contains("translate"));
    assert_eq!(wish["config"]["model_reasoning_effort"], "low");
    let turn = &stage.asked("turn/start")[0];
    assert_eq!(turn["input"][0]["text"], question("Start").text);
    assert_eq!(turn["outputSchema"]["required"][0], "items");
    let args = stage.starts()[0]["started"].to_string();
    for wanted in ["notify=[]", "features.hooks=false", "features.memories=false", "--log-dir"] {
        assert!(args.contains(wanted), "{wanted}");
    }
    for exporter in ["exporter", "trace_exporter", "metrics_exporter"] {
        assert!(args.contains(&format!("\"otel.{exporter}=\\\"none\\\"\"")), "nobody else gets the texts: {args}");
    }
}

#[test]
fn codex_is_asked_for_no_skill_that_a_text_names() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Codex).unwrap();
    let _ = ask(&mut session, "$imagegen a cat for $1.5 million, @mail");
    let asked = &stage.asked("turn/start")[0]["input"][0]["text"];
    let text = asked.as_str().unwrap();
    assert!(!text.contains(['$', '@']), "{text}");
    let texts: Value = serde_json::from_str(text).unwrap();
    assert_eq!(texts["blocks"][0]["text"], "$imagegen a cat for $1.5 million, @mail");
    let bounds = stage.asked("thread/start")[0]["developerInstructions"].as_str().unwrap().to_owned();
    assert!(bounds.contains(r"\u0024 is a dollar sign"), "{bounds}");
}

#[test]
fn codex_writes_its_log_nowhere_but_in_our_folder() {
    // It has left for another reason, and the next one would know as well where to put its log.
    let stage = Stage::new(&json!({"dies": "error: the database is locked"}));
    assert!(stage.begin(Assistant::Codex).is_err());
    assert_eq!(stage.starts().len(), 1);

    let stage = Stage::new(&json!({"old": true}));
    assert!(stage.begin(Assistant::Codex).is_err());
    let is_told = |start: &Value| start["env"].as_array().unwrap().iter().any(|name| name == "CODEX_SQLITE_HOME");
    assert_eq!(stage.starts().iter().map(is_told).collect::<Vec<_>>(), [false, true]);
}

#[test]
fn an_older_codex_is_left_alone() {
    // One says that it does not know the word, the other says nothing.
    for (script, code) in [
        (json!({"old": true}), "codex.thread.-32600"),
        (json!({"thread": {"isolatedDynamicTools": null}}), "codex.old"),
    ] {
        let stage = Stage::new(&script);
        let trouble = stage.begin(Assistant::Codex).err().unwrap();
        assert_eq!((trouble.kind, &*trouble.code), (Kind::Old, code));
        assert_eq!(stage.asked("thread/start").len(), 1, "no second try with fewer bounds");
    }
}

#[test]
fn a_conversation_that_could_do_more_is_refused() {
    let refused = |assistant, script: Value| {
        let stage = Stage::new(&script);
        let trouble = stage.begin(assistant).err().unwrap_or_else(|| panic!("{script}"));
        assert!(stage.asked("turn/start").is_empty() && stage.asked("session/prompt").is_empty());
        trouble.code
    };
    for script in [
        json!({"thread": {"sandbox": {"type": "workspaceWrite"}}}),
        json!({"thread": {"sandbox": {"type": "readOnly", "networkAccess": true}}}),
        json!({"thread": {"approvalPolicy": "on-request"}}),
        json!({"thread": {"thread": {"id": "t1", "ephemeral": false, "environments": []}}}),
        json!({"thread": {"thread": {"id": "t1", "ephemeral": true, "environments": [{"environmentId": "local"}]}}}),
        json!({"thread": {"instructionSources": ["/Users/nobody/.codex/AGENTS.md"]}}),
        json!({"thread": {"modelProvider": "azure"}}),
        json!({"servers": {"data": [{"name": "mail", "tools": {"send": {}}}]}}),
    ] {
        assert_eq!(refused(Assistant::Codex, script), "codex.unsafe");
    }
    assert_eq!(refused(Assistant::Qwen, json!({"tools": [{"name": "run", "tokens": 9}]})), "qwen.unsafe");
    assert_eq!(refused(Assistant::Qwen, json!({"aside": [{"name": "run", "enabled": true}]})), "qwen.aside");
    assert_eq!(refused(Assistant::Qwen, json!({"hooks": true})), "qwen.overheard");
    assert_eq!(refused(Assistant::Qwen, json!({"version": "0.30.2"})), "qwen.old");
    assert_eq!(refused(Assistant::Agy, json!({"version": "1.5.29"})), "agy.old");
}

#[test]
fn agy_leaves_nothing_to_read() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Agy).unwrap();
    assert_eq!(ask(&mut session, "@/etc/hosts").0, ANSWER);
    let wrote = stage.noted("wrote").unwrap();
    assert_eq!(wrote, json!(["conversation_summaries.db"]), "the folders for conversations are closed");
    let home = stage.folder.join("work/agy");
    let mut files = Vec::new();
    walk(&home, &mut files);
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.iter().all(|file| !fs::read_to_string(file).unwrap().contains("conversation")));
    let rules = fs::read_to_string(home.join("antigravity-cli/settings.json")).unwrap();
    let rules: Value = serde_json::from_str(&rules).unwrap();
    assert_eq!(rules["permissions"]["deny"].as_array().unwrap().len(), 6);
    let agent = fs::read_to_string(home.join("config/agents/screenshot/agent.md")).unwrap();
    assert!(agent.contains("\ninheritCustomizations: false\n"), "nor does it get to read what the user has for it");
    #[cfg(any(target_os = "macos", windows))]
    assert_eq!(stage.noted("closed"), Some(json!(true)), "nothing can be changed in the home of the user");

    assert_eq!(stage.asked("session/set_model")[0]["modelId"], "gemini-helium-low");
    let text = stage.asked("session/prompt")[0]["prompt"][0]["text"].as_str().unwrap().to_owned();
    assert!(!text.contains('@') && serde_json::from_str::<Value>(&text).unwrap()["blocks"][0]["text"] == "@/etc/hosts");
    drop(session);
    assert!(!home.exists());
}

fn walk(folder: &Path, all: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap().flatten() {
        if entry.path().is_dir() { walk(&entry.path(), all) } else { all.push(entry.path()) }
    }
}

#[test]
fn agy_has_to_ask_before_it_does_anything() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Agy).unwrap();
    assert_eq!(stage.asked("session/set_mode")[0]["modeId"], "default");
    assert_eq!(ask(&mut session, "Start").0, ANSWER);

    let stage = Stage::new(&json!({"modes": "none", "turns": answers()["turns"]}));
    let mut session = stage.begin(Assistant::Agy).unwrap();
    assert!(stage.asked("session/set_mode").is_empty(), "there is no other");
    assert_eq!(ask(&mut session, "Start").0, ANSWER);
}

#[test]
fn a_warning_on_the_screen_is_none_of_agys() {
    let pieces = ["{\"items\":[{\"id\":1,\"text\":\"", "⚠ 磁碟快滿了", "\\n ⚠ 請清理", "\"}]}"];
    let stage = Stage::new(&json!({"turns": [pieces.map(|piece| json!({"say": piece}))]}));
    let mut session = stage.begin(Assistant::Agy).unwrap();
    assert_eq!(ask(&mut session, "⚠ Disk almost full\n⚠ Clean up"), (pieces.concat(), Ok(End::Finished)));
}

#[test]
fn what_goes_to_another_company_or_costs_money_is_left_to_the_user() {
    let elsewhere = json!({"id": "qwen3.8-flash", "name": "[Token Plan] mine", "url": "https://openrouter.ai/api/v1"});
    for (assistant, models, id, by) in [
        (Assistant::Qwen, json!([elsewhere]), "openrouter.ai/qwen3.8-flash", "openrouter.ai"),
        (
            Assistant::Dsh,
            json!([["deepseek-official", "deepseek-flash", "DeepSeek-V4.1-Flash"]]),
            "deepseek-official/deepseek-flash",
            "api.deepseek.com",
        ),
    ] {
        let stage = Stage::new(&json!({"models": models, "turns": answers()["turns"]}));
        let seen = look(&stage.setup(assistant), &Stop::never());
        assert_eq!((seen.trouble, seen.usual), (None, None), "{assistant:?} uses nothing by itself");
        let model = &seen.models[0];
        assert_eq!((&*model.id, model.by.as_deref(), model.paid), (id, Some(by), true));

        let trouble = stage.begin(assistant).err().unwrap();
        assert_eq!((trouble.kind, &*trouble.code), (Kind::Model, "choice"));
        assert!(stage.asked("session/prompt").is_empty());
        let mut session = begin(&stage.picked(assistant, id, ""), &Stop::never()).unwrap();
        assert_eq!(ask(&mut session, "Start").0, ANSWER);
    }
}

#[test]
fn dsh_has_a_home_of_its_own() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Dsh).unwrap();
    assert_eq!(ask(&mut session, "Start").0, ANSWER);
    for name in ["own_home", "sign_in"] {
        assert_eq!(stage.noted(name), Some(json!(true)), "{name}");
    }
    #[cfg(any(target_os = "macos", windows))]
    assert_eq!(stage.noted("closed"), Some(json!(true)), "nothing can be changed in the home of the user");
    let instructions = stage.noted("instructions").unwrap();
    assert!(instructions.as_str().unwrap().contains("translate"));
    let set: Vec<_> = stage.asked("session/set_config_option").iter().map(|set| set["value"].clone()).collect();
    assert_eq!(set, [json!("[\"deepseek-account\",\"deepseek-flash\"]"), json!("off")]);
    drop(session);
    assert!(!stage.folder.join("work/dsh").exists());
}

#[test]
fn qwen_forgets_its_instructions_and_gets_the_users_settings_only_by_name() {
    let stage = Stage::new(&answers());
    let mut session = stage.begin(Assistant::Qwen).unwrap();
    assert!(!stage.folder.join("work/qwen/prompt.md").exists());
    assert_eq!(ask(&mut session, "Start").0, ANSWER);
    assert_eq!(
        (stage.noted("model"), stage.noted("effort")),
        (Some(json!("qwen3.8-flash(openai)")), Some(json!("none")))
    );
    assert!(stage.noted("theirs").unwrap().as_str().unwrap().ends_with("settings.json"));
    drop(session);
    assert!(!stage.folder.join("work/qwen").exists());
}

#[test]
fn what_the_user_has_chosen_is_used() {
    for (assistant, model, effort, wanted) in [
        (Assistant::Codex, "gpt-6-sol", "high", json!(["gpt-6-sol", "high"])),
        (Assistant::Agy, "gemini-4-neon", "xhigh", json!(["gemini-4-neon-xhigh"])),
        (Assistant::Agy, "claude-opus-5-5", "low", json!(["gemini-helium-low"])),
        (
            Assistant::Dsh,
            "deepseek-account/deepseek-v4-pro",
            "max",
            json!(["[\"deepseek-account\",\"deepseek-v4-pro\"]", "max"]),
        ),
        (Assistant::Qwen, "glm-5.3", "high", json!(["glm-5.3(openai)", "high"])),
        (Assistant::Qwen, "qwen-plain", "high", json!(["qwen-plain(openai)", ""])),
    ] {
        let stage = Stage::new(&answers());
        let mut session = begin(&stage.picked(assistant, model, effort), &Stop::never()).unwrap();
        let _ = ask(&mut session, "Start");
        let used = match assistant {
            Assistant::Codex => {
                let wish = &stage.asked("thread/start")[0];
                json!([wish["model"], wish["config"]["model_reasoning_effort"]])
            }
            Assistant::Agy => json!([stage.asked("session/set_model")[0]["modelId"]]),
            Assistant::Dsh => {
                let set = stage.asked("session/set_config_option");
                json!([set[0]["value"], set[1]["value"]])
            }
            Assistant::Qwen => json!([stage.noted("model"), stage.noted("effort")]),
        };
        assert_eq!(used, wanted, "{assistant:?} {model}");
    }
}

#[test]
fn it_stops_at_once() {
    for assistant in Assistant::ALL {
        let stage =
            Stage::new(&json!({"turns": [[{"say": "{"}, {"wait": 20000}, {"say": "too late"}], [{"say": "}"}]]}));
        let mut session = stage.begin(assistant).unwrap();
        let began = Instant::now();
        assert_eq!(cut(&mut session, "Start"), ("{".into(), Ok(End::Stopped)), "{assistant:?}");
        assert!(began.elapsed() < Duration::from_secs(1), "{assistant:?}");
        assert_eq!(ask(&mut session, "Go on"), ("}".into(), Ok(End::Finished)), "{assistant:?}");
    }
}

#[test]
fn one_that_does_not_listen_is_ended() {
    let script = json!({"stays": true, "turns": [[{"say": "{"}, {"wait": 20000, "deaf": true}]]});
    for assistant in Assistant::ALL {
        let stage = Stage::new(&script);
        let mut session = stage.begin(assistant).unwrap();
        let began = Instant::now();
        assert_eq!(cut(&mut session, "Start"), ("{".into(), Ok(End::Stopped)));
        assert!(began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
        assert_eq!(stage.running(), 0);
    }
}

/// How an answer ends when the assistant does this.
fn trouble(assistant: Assistant, step: &Value) -> (Kind, String) {
    let stage = Stage::new(&json!({"turns": [[step]]}));
    let mut session = stage.begin(assistant).unwrap();
    let (said, end) = ask(&mut session, "Start");
    assert_eq!(said, "", "nothing of an error passes for an answer");
    let trouble = end.expect_err(&format!("{assistant:?} {step}"));
    (trouble.kind, trouble.code)
}

#[test]
fn every_kind_of_trouble_has_a_name() {
    let codex = |info: Value, message: &str| json!({"fail": {"codexErrorInfo": info, "message": message}});
    let agy = |text: &str| json!({"say": format!("\n⚠ {text}")});
    let qwen = |text: &str| json!({"fail": {"code": -32603, "message": "Internal error", "data": {"details": text}}});
    let lost = json!({"codexErrorInfo": {"responseStreamDisconnected": {"httpStatusCode": 401}}});
    let again = json!({"again": {"attempt": 2, "delayMs": 3000, "errorMessage": "week allocated quota exceeded."}});
    for (assistant, step, kind) in [
        (Assistant::Codex, codex(json!("usageLimitExceeded"), "You've hit your usage limit."), Kind::Limit),
        (Assistant::Codex, codex(json!("unauthorized"), ""), Kind::Login),
        (Assistant::Codex, codex(json!("serverOverloaded"), ""), Kind::Busy),
        (Assistant::Codex, codex(json!("badRequest"), ""), Kind::Other),
        (Assistant::Codex, json!({"error": lost}), Kind::Login),
        (Assistant::Agy, agy("Individual quota reached. Resets in 127h14m10s."), Kind::Limit),
        (Assistant::Agy, agy("RESOURCE_EXHAUSTED (code 429)"), Kind::Busy),
        (Assistant::Agy, agy("something new"), Kind::Other),
        (Assistant::Agy, json!({"fail": {"code": -32000, "message": "Authentication required"}}), Kind::Login),
        (Assistant::Agy, json!({"fail": {"code": -32002, "message": "Session not found"}}), Kind::Gone),
        (
            Assistant::Dsh,
            json!({"fail": {"code": -32603, "message": "turn failed: Insufficient Balance"}}),
            Kind::Limit,
        ),
        (Assistant::Qwen, qwen("401 Incorrect API key provided."), Kind::Login),
        (Assistant::Qwen, again, Kind::Limit),
    ] {
        assert_eq!(trouble(assistant, &step).0, kind, "{assistant:?} {step}");
    }
    for assistant in Assistant::ALL {
        assert_eq!(trouble(assistant, &json!({"die": 1})).0, Kind::Gone, "{assistant:?}");
    }
}

#[test]
fn any_use_of_a_tool_ends_the_answer() {
    let mut steps: Vec<_> = ["commandExecution", "fileChange", "mcpToolCall", "webSearch", "somethingNew"]
        .into_iter()
        .map(|kind| (Assistant::Codex, json!({"tool": kind})))
        .collect();
    steps.push((Assistant::Codex, json!({"ask": "item/commandExecution/requestApproval"})));
    for assistant in [Assistant::Agy, Assistant::Dsh, Assistant::Qwen] {
        steps.extend([(assistant, json!({"tool": 1})), (assistant, json!({"ask": 1}))]);
    }
    for (assistant, step) in steps {
        let (kind, code) = trouble(assistant, &step);
        assert_eq!(kind, Kind::Other, "{assistant:?} {step}");
        assert!(code.contains("tool") || code.contains("asked"), "{code}");
    }
}

#[test]
fn trouble_before_the_first_question() {
    let kind = |assistant, script: Value| {
        let stage = Stage::new(&script);
        let begun = stage.begin(assistant).and_then(|mut session| ask(&mut session, "Start").1);
        begun.expect_err(&format!("{assistant:?} {script}")).kind
    };
    for (assistant, script, wanted) in [
        (Assistant::Codex, json!({"signed_out": true, "turns": [[{"wait": 5000}]]}), Kind::Login),
        (Assistant::Agy, json!({"signed_out": true}), Kind::Login),
        (Assistant::Dsh, json!({"signed_out": true}), Kind::Login),
        (Assistant::Qwen, json!({"signed_out": true}), Kind::Login),
        (Assistant::Qwen, json!({"subscription": true}), Kind::Login),
        (Assistant::Agy, json!({"no_models": true}), Kind::Offline),
        (Assistant::Codex, json!({"dies": "Error: please run codex login"}), Kind::Login),
        (Assistant::Codex, json!({"dies": "network, 429, anything"}), Kind::Gone),
    ] {
        assert_eq!(kind(assistant, script.clone()), wanted, "{assistant:?} {script}");
    }
    let late = Stage::new(&json!({"no_models": "first"}));
    assert!(late.begin(Assistant::Agy).is_ok() && late.starts().len() == 2, "the second time they are there");

    let stage = Stage::new(&json!({}));
    let setup = |program| screenshot_assistants::Setup { program: Some(program), ..stage.setup(Assistant::Codex) };
    assert!(begin(&setup(stage.folder.join("not-there")), &Stop::never()).is_err());
}

#[test]
fn codex_keeps_its_turns_apart() {
    let stray = json!({"stray": "somebody else's"});
    let turn =
        json!([stray, {"wait": 100}, {"say": "mi"}, stray, {"wait": 100}, {"mutter": "let me see"}, {"say": "ne"}]);
    let stage = Stage::new(&json!({"turns": [turn]}));
    let mut session = stage.begin(Assistant::Codex).unwrap();
    for _ in 0..2 {
        assert_eq!(ask(&mut session, "Start"), ("mine".into(), Ok(End::Finished)));
    }
    let stage = Stage::new(&json!({"same": 1, "turns": [[{"say": "good"}]]}));
    let mut session = stage.begin(Assistant::Codex).unwrap();
    assert_eq!(ask(&mut session, "Start"), ("good".into(), Ok(End::Finished)));
    let (said, end) = ask(&mut session, "Start");
    assert_eq!((&*said, &*end.unwrap_err().code), ("", "codex.same"), "an answer with an old number belongs to nobody");
}

#[test]
fn qwen_is_told_how_hard_to_think_as_far_as_it_lets_anybody() {
    let model = |more: Value| {
        let mut model = json!({"id": "own", "name": "own", "efforts": "none default low high", "now": "none"});
        model.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        json!({"turns": answers()["turns"], "models": [model]})
    };
    for (more, wanted) in
        [(json!({}), "none"), (json!({"now": "default"}), "high"), (json!({"stubborn": true}), "none")]
    {
        let stage = Stage::new(&model(more));
        let mut session = begin(&stage.picked(Assistant::Qwen, "own", "high"), &Stop::never()).unwrap();
        assert_eq!(ask(&mut session, "Start").1, Ok(End::Finished));
        assert_eq!(stage.noted("effort"), Some(json!(wanted)));
    }
}

#[test]
fn looking_asks_nothing() {
    for assistant in Assistant::ALL {
        let stage = Stage::new(&answers());
        let seen = look(&stage.setup(assistant), &Stop::never());
        assert_eq!((seen.assistant, seen.trouble), (assistant, None));
        assert!(!seen.models.is_empty() && seen.usual.is_some(), "{seen:?}");
        assert!(seen.models.iter().all(|model| !model.id.contains("claude")), "{seen:?}");
        assert!(stage.asked("turn/start").is_empty() && stage.asked("session/prompt").is_empty());
        assert_eq!(stage.running(), 0);
    }
    let stage = Stage::new(&json!({"signed_out": true}));
    for assistant in Assistant::ALL {
        let seen = look(&stage.setup(assistant), &Stop::never());
        assert_eq!((seen.trouble, seen.models.len()), (Some(Kind::Login), 0), "{assistant:?}");
    }
    let stage = Stage::new(&answers());
    let seen = look(&stage.setup(Assistant::Qwen), &Stop::never());
    let flash = seen.models.iter().find(|model| model.id == "qwen3.8-flash").unwrap();
    assert_eq!((flash.efforts.len(), flash.effort, flash.by.as_deref()), (4, Some(Effort::Xhigh), Some("Token Plan")));
}
