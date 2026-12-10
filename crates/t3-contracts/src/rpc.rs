//! The Effect RPC envelope that frames every WebSocket message.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fmt;

/// Request identifiers may be numbers or strings on the wire; the server echoes what it receives.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RequestId {
    Number(u64),
    Text(String),
}

impl fmt::Display for RequestId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RequestId::Number(id) => write!(f, "{id}"),
            RequestId::Text(id) => write!(f, "{id}"),
        }
    }
}

/// A message from the client. Headers are ordered pairs so duplicates survive the round trip.
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "_tag")]
pub enum ClientMessage {
    Request {
        id: u64,
        tag: String,
        payload: Value,
        headers: Vec<(String, String)>,
    },
    Ack {
        #[serde(rename = "requestId")]
        request_id: RequestId,
    },
    Interrupt {
        #[serde(rename = "requestId")]
        request_id: RequestId,
    },
    Ping,
    Eof,
}

impl ClientMessage {
    pub fn request(id: u64, tag: impl Into<String>, payload: Value) -> Self {
        ClientMessage::Request {
            id,
            tag: tag.into(),
            payload,
            headers: Vec::new(),
        }
    }

    pub fn ack(request_id: RequestId) -> Self {
        ClientMessage::Ack { request_id }
    }

    pub fn interrupt(request_id: RequestId) -> Self {
        ClientMessage::Interrupt { request_id }
    }
}

/// A message from the server. Unknown tags and variants are ignored so a newer server does not
/// disconnect an older client.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "_tag")]
pub enum ServerMessage {
    Chunk {
        #[serde(rename = "requestId")]
        request_id: RequestId,
        values: Vec<Value>,
    },
    Exit {
        #[serde(rename = "requestId")]
        request_id: RequestId,
        exit: Exit,
    },
    Defect {
        defect: Value,
    },
    Pong,
    ClientProtocolError {
        error: Value,
        #[serde(default, rename = "requestIds")]
        request_ids: Option<Vec<RequestId>>,
    },
    #[serde(other)]
    Unknown,
}

/// The terminal outcome of an RPC.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "_tag")]
pub enum Exit {
    Success { value: Value },
    Failure { cause: Vec<Cause> },
}

/// One reason an Exit failed.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "_tag")]
pub enum Cause {
    Fail {
        error: Value,
    },
    Die {
        defect: Value,
    },
    Interrupt {
        #[serde(default, rename = "fiberId")]
        fiber_id: Option<i64>,
    },
}

impl Exit {
    /// The success value, or the first failure rendered for people.
    pub fn into_result(self) -> Result<Value, String> {
        match self {
            Exit::Success { value } => Ok(value),
            Exit::Failure { cause } => Err(failure_message(&cause)),
        }
    }
}

/// The first tagged failure in a cause chain, when there is one.
pub fn failure_error(cause: &[Cause]) -> Option<&Value> {
    cause.iter().find_map(|reason| match reason {
        Cause::Fail { error } => Some(error),
        _ => None,
    })
}

/// The `_tag` of a tagged error, such as `EnvironmentAuthorizationError`.
pub fn error_tag(value: &Value) -> Option<&str> {
    value.get("_tag").and_then(Value::as_str)
}

/// Renders a failure cause chain as one line. T3 Code's tagged errors carry `message`.
pub fn failure_message(cause: &[Cause]) -> String {
    for reason in cause {
        match reason {
            Cause::Fail { error } => return error_text(error),
            Cause::Die { defect } => {
                let text = error_text(defect);
                if !text.is_empty() {
                    return format!("defect: {text}");
                }
            }
            Cause::Interrupt { .. } => return "interrupted".to_owned(),
        }
    }
    "request failed".to_owned()
}

fn error_text(value: &Value) -> String {
    if let Some(message) = value.get("message").and_then(Value::as_str) {
        if !message.is_empty() {
            return message.to_owned();
        }
    }
    match value {
        Value::String(text) => text.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_serializes_as_one_json_frame() {
        let message =
            ClientMessage::request(7, "orchestration.subscribeShell", serde_json::json!({}));
        let encoded = serde_json::to_value(&message).unwrap();
        assert_eq!(
            encoded,
            serde_json::json!({
                "_tag": "Request",
                "id": 7,
                "tag": "orchestration.subscribeShell",
                "payload": {},
                "headers": []
            })
        );
    }

    #[test]
    fn a_stream_chunk_and_exit_decode() {
        let chunk: ServerMessage = serde_json::from_str(
            r#"{"_tag":"Chunk","requestId":0,"values":[{"kind":"snapshot","snapshot":{"schemaVersion":2,"snapshotSequence":0,"threads":[],"archivedThreads":[],"projects":[]}}]}"#,
        )
        .unwrap();
        let ServerMessage::Chunk { request_id, values } = chunk else {
            panic!("expected a chunk");
        };
        assert_eq!(request_id, RequestId::Number(0));
        assert_eq!(values.len(), 1);

        let exit: ServerMessage = serde_json::from_str(
            r#"{"_tag":"Exit","requestId":3,"exit":{"_tag":"Success","value":{"sequence":12}}}"#,
        )
        .unwrap();
        let ServerMessage::Exit { exit, .. } = exit else {
            panic!("expected an exit");
        };
        assert_eq!(
            exit.into_result().unwrap(),
            serde_json::json!({"sequence": 12})
        );
    }

    #[test]
    fn a_failure_cause_surfaces_the_tagged_error_message() {
        let exit: ServerMessage = serde_json::from_str(
            r#"{"_tag":"Exit","requestId":"r1","exit":{"_tag":"Failure","cause":[{"_tag":"Fail","error":{"_tag":"EnvironmentAuthorizationError","message":"This connection requires orchestration:read."}}]}}"#,
        )
        .unwrap();
        let ServerMessage::Exit { exit, .. } = exit else {
            panic!("expected an exit");
        };
        assert_eq!(
            exit.into_result().unwrap_err(),
            "This connection requires orchestration:read."
        );
    }

    #[test]
    fn the_server_heartbeat_decodes() {
        assert!(matches!(
            serde_json::from_str::<ServerMessage>(r#"{"_tag":"Pong"}"#).unwrap(),
            ServerMessage::Pong
        ));
    }
}
