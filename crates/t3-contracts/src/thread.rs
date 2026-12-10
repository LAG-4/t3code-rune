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
    pub turn_items: Vec<TurnItem>,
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

/// One timeline activity row: tool calls, reasoning, plans, errors, and the message rows that
/// anchor them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TurnItem {
    pub id: String,
    pub thread_id: String,
    pub run_id: Option<String>,
    pub ordinal: u64,
    #[serde(rename = "type")]
    pub kind: String,
    pub status: String,
    pub title: Option<String>,
    pub message_id: Option<String>,
    pub text: Option<String>,
    pub markdown: Option<String>,
    pub input: Option<Value>,
    pub output: Option<Value>,
    pub exit_code: Option<i32>,
    pub output_indicates_failure: bool,
    pub pattern: Option<String>,
    pub tool_name: Option<String>,
    pub file_name: Option<String>,
    pub additions: Option<u32>,
    pub deletions: Option<u32>,
    pub prompt: Option<String>,
    pub reason: Option<String>,
    pub message: Option<String>,
    pub explanation: Option<String>,
    pub steps: Vec<PlanStep>,
    pub questions: Vec<UserQuestion>,
    pub streaming: bool,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub updated_at: String,
    pub subagent_id: Option<String>,
    pub child_thread_id: Option<String>,
    pub progress: Option<String>,
    pub result: Option<String>,
    pub tool_surface: Option<String>,
    pub tool_icon: Option<String>,
    pub request_id: Option<String>,
    pub request_kind: Option<String>,
    pub options: Vec<ApprovalOption>,
    pub full_access_override: Option<String>,
    pub app_name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ApprovalOption {
    pub decision: String,
    pub label: String,
    pub warning: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UserQuestion {
    pub id: String,
    pub header: String,
    pub question: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
    pub allow_custom_answer: bool,
    pub required: bool,
    pub initial_answer: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QuestionOption {
    pub label: String,
    pub description: String,
    pub value: Option<String>,
}

impl QuestionOption {
    pub fn answer_value(&self) -> String {
        self.value.clone().unwrap_or_else(|| self.label.clone())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanStep {
    pub id: String,
    pub text: String,
    pub status: String,
}

impl TurnItem {
    pub fn display_title(&self) -> String {
        if let Some(title) = self.title.as_ref().filter(|title| !title.is_empty()) {
            return title.clone();
        }
        match self.kind.as_str() {
            "user_message" => "You".to_owned(),
            "assistant_message" => "T3".to_owned(),
            "reasoning" => "Thinking".to_owned(),
            "command_execution" => "Shell".to_owned(),
            "file_search" => "Searched files".to_owned(),
            "web_search" => "Web search".to_owned(),
            "file_change" => self
                .file_name
                .clone()
                .unwrap_or_else(|| "File change".to_owned()),
            "dynamic_tool" => self.tool_name.clone().unwrap_or_else(|| "Tool".to_owned()),
            "subagent" => "Subagent".to_owned(),
            "error" => "Error".to_owned(),
            "system_notice" => "Notice".to_owned(),
            "todo_list" => "Plan".to_owned(),
            "proposed_plan" => "Proposed plan".to_owned(),
            "approval_request" => "Approval requested".to_owned(),
            "user_input_request" => "Question".to_owned(),
            "compaction" => "Compacted history".to_owned(),
            "handoff" => "Handoff".to_owned(),
            "fork" => "Fork".to_owned(),
            "thread_created" => "Thread created".to_owned(),
            "notification" => "Notification".to_owned(),
            other => other.replace('_', " "),
        }
    }

    /// The primary expandable body: command input/output, reasoning text, or a tool payload.
    pub fn body(&self) -> Option<String> {
        match self.kind.as_str() {
            "reasoning" | "assistant_message" | "user_message" => self.text.clone(),
            "proposed_plan" => self.markdown.clone(),
            "command_execution" | "dynamic_tool" | "file_search" | "web_search" => {
                self.input.as_ref().and_then(value_text)
            }
            "error" | "system_notice" | "notification" => self.message.clone(),
            _ => None,
        }
    }

    pub fn output_text(&self) -> Option<String> {
        match self.kind.as_str() {
            "command_execution" | "dynamic_tool" => self.output.as_ref().and_then(value_text),
            _ => None,
        }
    }

    pub fn is_failure(&self) -> bool {
        self.status == "failed"
            || self.status == "error"
            || self.output_indicates_failure
            || self.exit_code.is_some_and(|exit_code| exit_code != 0)
    }

    pub fn is_running(&self) -> bool {
        matches!(self.status.as_str(), "pending" | "running" | "starting")
    }
}

/// Strings pass through; anything else becomes compact JSON, enough for tool payloads.
pub fn value_text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(text) if text.trim().is_empty() => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    }
}

impl ThreadProjection {
    pub fn upsert_turn_item(&mut self, item: TurnItem) {
        match self
            .turn_items
            .iter_mut()
            .find(|existing| existing.id == item.id)
        {
            Some(existing) => *existing = item,
            None => self.turn_items.push(item),
        }
    }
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
        if delta.target == "turn-item" {
            let Some(item) = self.turn_items.iter_mut().find(|item| item.id == delta.id) else {
                return false;
            };
            let current = match item.kind.as_str() {
                "proposed_plan" => item.markdown.as_mut(),
                _ => item.text.as_mut(),
            };
            let Some(text) = current else {
                return false;
            };
            if !item.streaming || text.encode_utf16().count() != delta.offset {
                return false;
            }
            text.push_str(&delta.chunk);
            if delta.done {
                item.streaming = false;
            }
            return true;
        }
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

/// The turn item carried by a `turn-item.updated` domain event, when this is one.
pub fn domain_turn_item(event: &Value) -> Option<TurnItem> {
    if event.get("type").and_then(Value::as_str)? != "turn-item.updated" {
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

        let stale = TextDelta { offset: 0, ..delta };
        assert!(!projection.apply_text_delta(&stale));
    }
}
