//! What keeps Codex from doing anything but answering.

use serde_json::{Map, Value, json};

use super::START;
use crate::process::Rpc;
use crate::{Effort, Stop};

pub(super) const BOUNDS: &str = "\
You only translate. You have no tools: you cannot read or write files, run commands or use the web, and you do not \
pretend to have done so.

In the JSON of the user message \\u0024 is a dollar sign, so \\u00241.5 is $1.5. \\u0040 is @.";

/// OpenAI itself. The user may have set somebody else for their own work, but has agreed to nobody else here.
pub(super) const PROVIDER: &str = "openai";

/// Set for the whole process, before the user's own settings can start anything: a program to run after every answer,
/// for one, would be handed its words.
pub(super) const PROCESS: [&str; 12] = [
    "notify=[]",
    "features.hooks=false",
    "features.memories=false",
    "history.persistence=\"none\"",
    "web_search=\"disabled\"",
    "sandbox_mode=\"read-only\"",
    "approval_policy=\"never\"",
    "otel.exporter=\"none\"",
    "otel.trace_exporter=\"none\"",
    "otel.metrics_exporter=\"none\"",
    "otel.log_user_prompt=false",
    "otel.log_agent_responses=false",
];

/// Everything that is not answering. An isolated conversation has none of it; this is the second lock.
const FEATURES: &str = "shell_tool unified_exec shell_snapshot view_image sleep_tool apps plugins remote_plugin \
    browser_use browser_use_external browser_use_full_cdp_access in_app_browser computer_use image_generation \
    multi_agent goals memories hooks code_mode code_mode_host tool_suggest tool_call_mcp_elicitation \
    skill_mcp_dependency_install workspace_dependencies model_catalog_in_context model_catalog_lookup \
    request_permissions_tool standalone_web_search artifact current_time_reminder collaboration_modes \
    guardian_approval";

/// What may be part of an answer. Anything else means that it got hold of a tool after all.
pub(super) const HARMLESS: [&str; 5] = ["userMessage", "agentMessage", "reasoning", "contextCompaction", "plan"];

pub(super) fn settings(effort: Option<Effort>) -> Map<String, Value> {
    let mut all = Map::new();
    if let Some(effort) = effort {
        all.insert("model_reasoning_effort".into(), json!(effort));
    }
    for (name, value) in [
        ("web_search", json!("disabled")),
        ("project_doc_max_bytes", json!(0)),
        ("notify", json!([])),
        ("include_environment_context", json!(false)),
        ("include_permissions_instructions", json!(false)),
        ("include_apps_instructions", json!(false)),
        ("include_collaboration_mode_instructions", json!(false)),
    ] {
        all.insert(name.into(), value);
    }
    all.extend(FEATURES.split_whitespace().map(|name| (format!("features.{name}"), json!(false))));
    all
}

/// Whether the conversation came out as asked. The user's own settings allow far more.
pub(super) fn is_harmless(made: &Value) -> bool {
    made["sandbox"]["type"] == "readOnly"
        && made["sandbox"]["networkAccess"].as_bool() != Some(true)
        && made["approvalPolicy"] == "never"
        && made["modelProvider"].as_str().is_none_or(|name| name == PROVIDER)
        && made["thread"]["ephemeral"] == true
}

/// Nothing that the user has written for their own work was read, and there is no place in which anything could be run.
pub(super) fn is_alone(made: &Value) -> bool {
    let is_empty = |list: &Value| list.as_array().is_some_and(Vec::is_empty);
    is_empty(&made["instructionSources"]) && is_empty(&made["thread"]["environments"])
}

pub(super) fn is_toolless(rpc: &mut Rpc, thread: &Value, stop: &Stop) -> bool {
    match rpc.call("mcpServerStatus/list", json!({"limit": 100, "threadId": thread}), START, stop) {
        Ok(all) => all["data"]
            .as_array()
            .is_some_and(|servers| servers.iter().all(|server| server["tools"].as_object().is_none_or(Map::is_empty))),
        Err(_) => false,
    }
}
