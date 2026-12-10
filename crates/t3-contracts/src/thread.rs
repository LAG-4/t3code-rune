//! A thread's timeline: the projection snapshot plus the live event stream's framing.
//!
//! The first slice renders the projection. Domain events are passed through undecoded and used
//! as a signal to refetch; the incremental reducer is a later milestone.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One thread's full projection, as sent by `orchestration.getThreadProjection` and the first
/// `subscribeThread` snapshot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadProjection {
    pub thread: ThreadInfo,
    pub messages: Vec<Message>,
    pub turn_items: Vec<Value>,
    pub plans: Vec<Value>,
    pub runs: Vec<Value>,
    pub runtime_requests: Vec<Value>,
    pub subagents: Vec<Value>,
    pub updated_at: String,
}

impl ThreadProjection {
    /// Messages in creation order, with empty streaming placeholders removed.
    pub fn visible_messages(&self) -> impl Iterator<Item = &Message> {
        // Projections are ordered already; sorting would churn on every refetch.
        self.messages
            .iter()
            .filter(|message| !(message.streaming && message.text.trim().is_empty()))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadInfo {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub model_selection: Option<Value>,
    pub runtime_mode: String,
    pub interaction_mode: String,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub settled_at: Option<String>,
}

/// One user, assistant, or system message.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Message {
    pub id: String,
    pub thread_id: String,
    pub run_id: Option<String>,
    pub role: String,
    pub text: String,
    pub streaming: bool,
    pub created_at: String,
    pub updated_at: String,
    pub attachments: Vec<Value>,
}

impl Message {
    pub fn is_user(&self) -> bool {
        self.role == "user"
    }

    pub fn is_assistant(&self) -> bool {
        self.role == "assistant"
    }

    pub fn is_system(&self) -> bool {
        self.role == "system"
    }
}

/// A decoded thread stream item.
#[derive(Clone, Debug, PartialEq)]
pub enum ThreadEvent {
    Snapshot {
        sequence: u64,
        projection: ThreadProjection,
        has_more_history: bool,
    },
    Synchronized,
    /// A domain event. `message.updated` is applied directly; other event types are passed
    /// through for surfaces that port later.
    Domain {
        sequence: u64,
        event: Value,
    },
    /// A streaming text delta (assistant text, reasoning, or a plan).
    TextDelta(TextDelta),
    Unknown(String),
}

/// One `text-delta` stream item.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TextDelta {
    pub sequence: u64,
    pub target: String,
    pub id: String,
    pub mirror_item_id: Option<String>,
    pub offset: usize,
    pub chunk: String,
    pub occurred_at: String,
    pub updated_at: Option<String>,
    pub mirror_updated_at: Option<String>,
    pub done: bool,
}

impl ThreadEvent {
    /// Whether this item means the visible timeline may have changed.
    pub fn invalidates_projection(&self) -> bool {
        matches!(self, ThreadEvent::Domain { .. })
    }
}

impl ThreadProjection {
    /// Replaces an existing message or appends a new one, by id.
    pub fn upsert_message(&mut self, message: Message) {
        match self
            .messages
            .iter_mut()
            .find(|existing| existing.id == message.id)
        {
            Some(existing) => *existing = message,
            None => self.messages.push(message),
        }
    }

    /// Applies a `message` text delta when it extends the streaming message at its offset.
    /// Offsets count UTF-16 code units, as the JavaScript clients do.
    pub fn apply_text_delta(&mut self, delta: &TextDelta) -> bool {
        if delta.target != "message" {
            return false;
        }
        let Some(message) = self
            .messages
            .iter_mut()
            .rev()
            .find(|message| message.id == delta.id)
        else {
            return false;
        };
        if !message.streaming || message.text.encode_utf16().count() != delta.offset {
            return false;
        }
        message.text.push_str(&delta.chunk);
        message.updated_at = delta
            .updated_at
            .clone()
            .unwrap_or_else(|| delta.occurred_at.clone());
        if delta.done {
            message.streaming = false;
        }
        true
    }
}

/// The message carried by a `message.updated` domain event, when this is one.
pub fn domain_message(event: &Value) -> Option<Message> {
    if event.get("type").and_then(Value::as_str)? != "message.updated" {
        return None;
    }
    serde_json::from_value(event.get("payload")?.clone()).ok()
}

/// Decodes one thread stream value by its `kind` tag.
pub fn parse_thread_event(value: &Value) -> ThreadEvent {
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "snapshot" => {
            let sequence = value
                .get("snapshotSequence")
                .and_then(Value::as_u64)
                .unwrap_or(0);
            let has_more_history = value
                .get("hasMoreHistory")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            match value
                .get("projection")
                .and_then(|projection| serde_json::from_value(projection.clone()).ok())
            {
                Some(projection) => ThreadEvent::Snapshot {
                    sequence,
                    projection,
                    has_more_history,
                },
                None => ThreadEvent::Unknown("snapshot without projection".to_owned()),
            }
        }
        "synchronized" => ThreadEvent::Synchronized,
        "event" => {
            let sequence = value.get("sequence").and_then(Value::as_u64).unwrap_or(0);
            let event = value.get("event").cloned().unwrap_or(Value::Null);
            ThreadEvent::Domain { sequence, event }
        }
        "text-delta" => serde_json::from_value(value.clone())
            .map(ThreadEvent::TextDelta)
            .unwrap_or_else(|error| ThreadEvent::Unknown(format!("text-delta: {error}"))),
        other => ThreadEvent::Unknown(other.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_projection_decodes_its_messages() {
        let projection: ThreadProjection = serde_json::from_value(serde_json::json!({
            "thread": {
                "id": "t1",
                "projectId": "p1",
                "title": "Hello",
                "createdAt": "2026-01-01T00:00:00.000Z",
                "updatedAt": "2026-01-01T00:00:02.000Z"
            },
            "messages": [
                {
                    "id": "m1",
                    "threadId": "t1",
                    "runId": null,
                    "role": "user",
                    "text": "Hi",
                    "attachments": [],
                    "streaming": false,
                    "createdAt": "2026-01-01T00:00:00.000Z",
                    "updatedAt": "2026-01-01T00:00:00.000Z"
                },
                {
                    "id": "m2",
                    "threadId": "t1",
                    "runId": null,
                    "role": "assistant",
                    "text": "",
                    "attachments": [],
                    "streaming": true,
                    "createdAt": "2026-01-01T00:00:01.000Z",
                    "updatedAt": "2026-01-01T00:00:01.000Z"
                }
            ],
            "turnItems": [],
            "updatedAt": "2026-01-01T00:00:02.000Z"
        }))
        .unwrap();
        assert_eq!(projection.thread.title, "Hello");
        assert_eq!(projection.visible_messages().count(), 1);
    }

    #[test]
    fn a_snapshot_stream_item_decodes() {
        let event = parse_thread_event(&serde_json::json!({
            "kind": "snapshot",
            "snapshotSequence": 9,
            "projection": {
                "thread": {"id": "t1", "projectId": "p1", "title": "Hello"},
                "messages": [],
                "turnItems": []
            }
        }));
        let ThreadEvent::Snapshot {
            sequence,
            projection,
            ..
        } = event
        else {
            panic!("expected a snapshot");
        };
        assert_eq!(sequence, 9);
        assert_eq!(projection.thread.id, "t1");
    }

    #[test]
    fn a_message_update_upserts_by_id() {
        let mut projection = ThreadProjection::default();
        projection.upsert_message(Message {
            id: "m1".to_owned(),
            role: "user".to_owned(),
            text: "Hi".to_owned(),
            ..Message::default()
        });
        projection.upsert_message(Message {
            id: "m1".to_owned(),
            role: "user".to_owned(),
            text: "Hi again".to_owned(),
            ..Message::default()
        });
        projection.upsert_message(Message {
            id: "m2".to_owned(),
            role: "assistant".to_owned(),
            text: "Hello".to_owned(),
            ..Message::default()
        });
        assert_eq!(projection.messages.len(), 2);
        assert_eq!(projection.messages[0].text, "Hi again");
    }

    #[test]
    fn a_text_delta_appends_at_a_utf16_offset() {
        let mut projection = ThreadProjection::default();
        projection.upsert_message(Message {
            id: "m1".to_owned(),
            role: "assistant".to_owned(),
            text: "Hi 👋".to_owned(),
            streaming: true,
            ..Message::default()
        });
        let delta: TextDelta = serde_json::from_value(serde_json::json!({
            "kind": "text-delta",
            "sequence": 4,
            "target": "message",
            "id": "m1",
            "offset": 5,
            "chunk": " there",
            "occurredAt": "2026-01-01T00:00:02.000Z",
            "done": true
        }))
        .unwrap();
        assert!(projection.apply_text_delta(&delta));
        assert_eq!(projection.messages[0].text, "Hi 👋 there");
        assert!(!projection.messages[0].streaming);

        let stale = TextDelta {
            offset: 0,
            ..delta
        };
        assert!(!projection.apply_text_delta(&stale));
    }
}
