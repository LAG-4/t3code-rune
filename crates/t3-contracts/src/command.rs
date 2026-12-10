//! Outbound orchestration commands. Only the commands the client sends today are modeled;
//! the wire is plain JSON, so each command builder returns the exact payload.

use serde::Serialize;
use serde_json::{Value, json};

pub const SUBSCRIBE_SHELL: &str = "orchestration.subscribeShell";
pub const SUBSCRIBE_THREAD: &str = "orchestration.subscribeThread";
pub const GET_THREAD_PROJECTION: &str = "orchestration.getThreadProjection";
pub const DISPATCH_COMMAND: &str = "orchestration.dispatchCommand";
pub const LAUNCH_THREAD: &str = "orchestration.launchThread";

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
}
