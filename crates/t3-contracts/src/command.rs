//! Outbound orchestration commands. Only the commands the client sends today are modeled;
//! the wire is plain JSON, so each command builder returns the exact payload.

use serde::Serialize;
use serde_json::{Value, json};

pub const SUBSCRIBE_SHELL: &str = "orchestration.subscribeShell";
pub const SUBSCRIBE_THREAD: &str = "orchestration.subscribeThread";
pub const GET_THREAD_PROJECTION: &str = "orchestration.getThreadProjection";
pub const DISPATCH_COMMAND: &str = "orchestration.dispatchCommand";
pub const LAUNCH_THREAD: &str = "orchestration.launchThread";
pub const GET_SERVER_CONFIG: &str = "server.getConfig";
pub const MUTATE_PROJECT: &str = "projects.mutate";

/// A fresh entity id. T3 Code ids are opaque non-empty strings; UUIDs are what its clients mint.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct DispatchMode {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct MessageDispatch<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    command_id: &'a str,
    created_by: &'static str,
    creation_source: &'static str,
    thread_id: &'a str,
    message_id: &'a str,
    text: &'a str,
    attachments: [Value; 0],
    dispatch_mode: DispatchMode,
}

/// Sends a user message and starts the turn immediately.
pub fn message_dispatch(command_id: &str, thread_id: &str, message_id: &str, text: &str) -> Value {
    serde_json::to_value(MessageDispatch {
        kind: "message.dispatch",
        command_id,
        created_by: "user",
        creation_source: "web",
        thread_id,
        message_id,
        text,
        attachments: [],
        dispatch_mode: DispatchMode {
            kind: "start_immediately",
        },
    })
    .expect("message.dispatch serializes")
}

/// Answers a permission or tool approval request.
pub fn respond_approval(
    command_id: &str,
    thread_id: &str,
    request_id: &str,
    decision: &str,
) -> Value {
    json!({
        "type": "runtime-request.respond",
        "commandId": command_id,
        "threadId": thread_id,
        "requestId": request_id,
        "decision": decision,
    })
}

/// Answers a user-input request. `answers` maps question id to the chosen value (or values).
pub fn respond_user_input(
    command_id: &str,
    thread_id: &str,
    request_id: &str,
    answers: Value,
) -> Value {
    json!({
        "type": "runtime-request.respond",
        "commandId": command_id,
        "threadId": thread_id,
        "requestId": request_id,
        "answers": answers,
    })
}

/// Pins or unpins a thread.
pub fn set_thread_pinned(command_id: &str, thread_id: &str, pinned: bool) -> Value {
    json!({
        "type": if pinned { "thread.pin" } else { "thread.unpin" },
        "commandId": command_id,
        "threadId": thread_id,
    })
}

pub fn set_thread_model(command_id: &str, thread_id: &str, model: &crate::ModelSelection) -> Value {
    json!({
        "type": "thread.model-selection.set",
        "commandId": command_id,
        "threadId": thread_id,
        "modelSelection": model,
    })
}

/// Archives or unarchives a thread.
pub fn set_thread_archived(command_id: &str, thread_id: &str, archived: bool) -> Value {
    json!({
        "type": if archived { "thread.archive" } else { "thread.unarchive" },
        "commandId": command_id,
        "threadId": thread_id,
    })
}

/// Stops the thread's active run.
pub fn thread_stop(command_id: &str, thread_id: &str) -> Value {
    json!({
        "type": "thread.stop",
        "commandId": command_id,
        "threadId": thread_id,
    })
}

/// The `sequence` a successful `dispatchCommand` returns.
pub fn dispatch_result_sequence(value: &Value) -> Option<u64> {
    value.get("sequence").and_then(Value::as_u64)
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceStrategy {
    #[serde(rename = "type")]
    kind: &'static str,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct InitialMessage<'a> {
    message_id: &'a str,
    text: &'a str,
    attachments: [Value; 0],
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct LaunchThread<'a> {
    command_id: &'a str,
    creation_source: &'static str,
    thread_id: &'a str,
    project_id: &'a str,
    title: &'a str,
    generate_title: bool,
    model_selection: &'a crate::server::ModelSelection,
    runtime_mode: &'a str,
    interaction_mode: &'static str,
    workspace_strategy: WorkspaceStrategy,
    initial_message: InitialMessage<'a>,
}

/// Starts a thread in the project's root checkout with its first user message.
pub fn launch_thread(
    command_id: &str,
    thread_id: &str,
    message_id: &str,
    project_id: &str,
    title: &str,
    text: &str,
    model: &crate::server::ModelSelection,
    runtime_mode: &str,
) -> Value {
    serde_json::to_value(LaunchThread {
        command_id,
        creation_source: "web",
        thread_id,
        project_id,
        title,
        generate_title: false,
        model_selection: model,
        runtime_mode,
        interaction_mode: "default",
        workspace_strategy: WorkspaceStrategy { kind: "root" },
        initial_message: InitialMessage {
            message_id,
            text,
            attachments: [],
        },
    })
    .expect("launchThread serializes")
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct CreateProject<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    command_id: &'a str,
    project_id: &'a str,
    title: &'a str,
    workspace_root: &'a str,
    create_workspace_root_if_missing: bool,
}

/// Adds an existing folder as a project.
pub fn create_project(
    command_id: &str,
    project_id: &str,
    title: &str,
    workspace_root: &str,
) -> Value {
    serde_json::to_value(CreateProject {
        kind: "project.create",
        command_id,
        project_id,
        title,
        workspace_root,
        create_workspace_root_if_missing: false,
    })
    .expect("project.create serializes")
}

/// The thread id a successful `launchThread` returns.
pub fn launch_result_thread_id(value: &Value) -> Option<String> {
    value
        .get("threadId")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_dispatch_matches_the_contract_fields() {
        let command = message_dispatch("c1", "t1", "m1", "Hello");
        assert_eq!(
            command,
            json!({
                "type": "message.dispatch",
                "commandId": "c1",
                "createdBy": "user",
                "creationSource": "web",
                "threadId": "t1",
                "messageId": "m1",
                "text": "Hello",
                "attachments": [],
                "dispatchMode": {"type": "start_immediately"}
            })
        );
    }

    #[test]
    fn a_launch_thread_payload_matches_the_contract_fields() {
        let model = crate::server::ModelSelection::new("codex", "gpt-6-luna");
        let command = launch_thread(
            "c1",
            "t1",
            "m1",
            "p1",
            "Hello",
            "Hi there",
            &model,
            "full-access",
        );
        assert_eq!(
            command,
            json!({
                "commandId": "c1",
                "creationSource": "web",
                "threadId": "t1",
                "projectId": "p1",
                "title": "Hello",
                "generateTitle": false,
                "modelSelection": {"instanceId": "codex", "model": "gpt-6-luna"},
                "runtimeMode": "full-access",
                "interactionMode": "default",
                "workspaceStrategy": {"type": "root"},
                "initialMessage": {"messageId": "m1", "text": "Hi there", "attachments": []}
            })
        );
    }

    #[test]
    fn a_project_create_matches_the_contract_fields() {
        assert_eq!(
            create_project("c1", "p1", "Demo", "/tmp/demo"),
            json!({
                "type": "project.create",
                "commandId": "c1",
                "projectId": "p1",
                "title": "Demo",
                "workspaceRoot": "/tmp/demo",
                "createWorkspaceRootIfMissing": false
            })
        );
    }

    #[test]
    fn a_runtime_request_response_matches_the_contract_fields() {
        assert_eq!(
            respond_approval("c1", "t1", "r1", "accept"),
            json!({
                "type": "runtime-request.respond",
                "commandId": "c1",
                "threadId": "t1",
                "requestId": "r1",
                "decision": "accept"
            })
        );
        assert_eq!(
            respond_user_input("c2", "t1", "r2", json!({"q1": "Yes"})),
            json!({
                "type": "runtime-request.respond",
                "commandId": "c2",
                "threadId": "t1",
                "requestId": "r2",
                "answers": {"q1": "Yes"}
            })
        );
    }
}
