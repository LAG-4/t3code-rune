//! The shell: T3 Code's live index of projects and threads.
//!
//! `orchestration.subscribeShell` opens with a snapshot and then streams deltas. Payloads are
//! decoded leniently: T3 Code evolves its shell, and a field this client does not read yet must
//! not break a connection.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// One full picture of the environment.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShellSnapshot {
    pub schema_version: u32,
    pub snapshot_sequence: u64,
    pub threads: Vec<ThreadShell>,
    pub archived_threads: Vec<ThreadShell>,
    pub projects: Vec<ProjectShell>,
}

/// The sidebar's row for a thread.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ThreadShell {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub status: String,
    pub model_selection: Option<Value>,
    pub runtime_mode: String,
    pub interaction_mode: String,
    pub created_at: String,
    pub updated_at: String,
    pub archived_at: Option<String>,
    pub settled_at: Option<String>,
    pub settled_override: Option<String>,
    pub pinned_at: Option<String>,
    pub active_order_at: Option<String>,
    pub deleted_at: Option<String>,
    pub branch: Option<String>,
    pub worktree_path: Option<String>,
    pub latest_user_message_at: Option<String>,
    pub last_error: Option<String>,
    pub pending_runtime_request: Option<Value>,
    pub latest_visible_message: Option<LatestVisibleMessage>,
    pub has_actionable_proposed_plan: bool,
}

impl ThreadShell {
    /// Running (or preparing/waiting) rather than idle or settled.
    pub fn is_busy(&self) -> bool {
        matches!(
            self.status.as_str(),
            "preparing" | "starting" | "running" | "waiting"
        )
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned_at.is_some()
    }

    pub fn is_archived(&self) -> bool {
        self.archived_at.is_some()
    }

    /// The title, or a stable placeholder while a generated title is still pending.
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            "Untitled thread"
        } else {
            &self.title
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LatestVisibleMessage {
    pub id: String,
    pub role: String,
    pub text: String,
    pub updated_at: String,
}

/// The sidebar's row for a project.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProjectShell {
    pub id: String,
    pub title: String,
    pub has_custom_title: bool,
    pub workspace_root: String,
    pub default_model_selection: Option<Value>,
    pub created_at: String,
    pub updated_at: String,
    pub pinned_at: Option<String>,
    pub archived_at: Option<String>,
    pub favicon_path: Option<String>,
}

impl ProjectShell {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            &self.workspace_root
        } else {
            &self.title
        }
    }
}

/// A decoded shell stream item.
#[derive(Clone, Debug, PartialEq)]
pub enum ShellEvent {
    /// A snapshot. `resolved_roots` is non-empty for a project-enrichment snapshot, which
    /// carries only the projects whose repository identity was resolved; merge those projects
    /// and keep the current threads.
    Snapshot {
        snapshot: ShellSnapshot,
        resolved_roots: Vec<String>,
    },
    ThreadUpdated {
        location: ArchiveLocation,
        thread: ThreadShell,
    },
    ProjectUpdated(ProjectShell),
    ProjectRemoved {
        project_id: String,
    },
    ThreadRemoved {
        location: ArchiveLocation,
        thread_id: String,
    },
    Synchronized,
    Cursor(u64),
    SnapshotRequired,
    /// A kind this client does not handle yet, passed through for diagnostics.
    Unknown(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArchiveLocation {
    Active,
    Archive,
}

impl ArchiveLocation {
    fn parse(text: &str) -> Self {
        if text == "archive" {
            ArchiveLocation::Archive
        } else {
            ArchiveLocation::Active
        }
    }
}

/// Decodes one shell stream value by its `kind` tag.
pub fn parse_shell_event(value: &Value) -> ShellEvent {
    let kind = value.get("kind").and_then(Value::as_str).unwrap_or("");
    match kind {
        "snapshot" => {
            let snapshot = value
                .get("snapshot")
                .and_then(|snapshot| serde_json::from_value(snapshot.clone()).ok());
            let resolved_roots = value
                .get("resolvedRepositoryIdentityRoots")
                .and_then(Value::as_array)
                .map(|roots| {
                    roots
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            match snapshot {
                Some(snapshot) => ShellEvent::Snapshot {
                    snapshot,
                    resolved_roots,
                },
                None => ShellEvent::Unknown("snapshot without payload".to_owned()),
            }
        }
        "thread.updated" => {
            let location = value
                .get("location")
                .and_then(Value::as_str)
                .map(ArchiveLocation::parse)
                .unwrap_or(ArchiveLocation::Active);
            match value
                .get("thread")
                .and_then(|thread| serde_json::from_value(thread.clone()).ok())
            {
                Some(thread) => ShellEvent::ThreadUpdated { location, thread },
                None => ShellEvent::Unknown("thread.updated without thread".to_owned()),
            }
        }
        "project.updated" => value
            .get("project")
            .and_then(|project| serde_json::from_value(project.clone()).ok())
            .map(ShellEvent::ProjectUpdated)
            .unwrap_or_else(|| ShellEvent::Unknown("project.updated without project".to_owned())),
        "project.removed" => value
            .get("projectId")
            .and_then(Value::as_str)
            .map(|project_id| ShellEvent::ProjectRemoved {
                project_id: project_id.to_owned(),
            })
            .unwrap_or_else(|| ShellEvent::Unknown("project.removed without id".to_owned())),
        "thread.removed" => {
            let location = value
                .get("location")
                .and_then(Value::as_str)
                .map(ArchiveLocation::parse)
                .unwrap_or(ArchiveLocation::Active);
            match value.get("threadId").and_then(Value::as_str) {
                Some(thread_id) => ShellEvent::ThreadRemoved {
                    location,
                    thread_id: thread_id.to_owned(),
                },
                None => ShellEvent::Unknown("thread.removed without id".to_owned()),
            }
        }
        "synchronized" => ShellEvent::Synchronized,
        "cursor" => value
            .get("sequence")
            .and_then(Value::as_u64)
            .map(ShellEvent::Cursor)
            .unwrap_or_else(|| ShellEvent::Unknown("cursor without sequence".to_owned())),
        "snapshot-required" => ShellEvent::SnapshotRequired,
        // `thread.patched` and future kinds: the snapshot plus later updates still converge.
        other => ShellEvent::Unknown(other.to_owned()),
    }
}

impl ShellSnapshot {
    /// Replaces an existing thread row or inserts it, by id, wherever it lives.
    pub fn upsert_thread(&mut self, location: ArchiveLocation, thread: ThreadShell) {
        let (target, other) = match location {
            ArchiveLocation::Active => (&mut self.threads, &mut self.archived_threads),
            ArchiveLocation::Archive => (&mut self.archived_threads, &mut self.threads),
        };
        other.retain(|existing| existing.id != thread.id);
        match target.iter_mut().find(|existing| existing.id == thread.id) {
            Some(existing) => *existing = thread,
            None => target.push(thread),
        }
    }

    pub fn remove_thread(&mut self, location: ArchiveLocation, thread_id: &str) {
        let (target, other) = match location {
            ArchiveLocation::Active => (&mut self.threads, &mut self.archived_threads),
            ArchiveLocation::Archive => (&mut self.archived_threads, &mut self.threads),
        };
        target.retain(|thread| thread.id != thread_id);
        other.retain(|thread| thread.id != thread_id);
    }

    pub fn upsert_project(&mut self, project: ProjectShell) {
        match self
            .projects
            .iter_mut()
            .find(|existing| existing.id == project.id)
        {
            Some(existing) => *existing = project,
            None => self.projects.push(project),
        }
    }

    pub fn remove_project(&mut self, project_id: &str) {
        self.projects.retain(|project| project.id != project_id);
    }

    pub fn thread(&self, thread_id: &str) -> Option<&ThreadShell> {
        self.threads
            .iter()
            .chain(self.archived_threads.iter())
            .find(|thread| thread.id == thread_id)
    }

    pub fn project(&self, project_id: &str) -> Option<&ProjectShell> {
        self.projects
            .iter()
            .find(|project| project.id == project_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_snapshot_decodes_and_unknown_fields_are_ignored() {
        let snapshot: ShellSnapshot = serde_json::from_value(serde_json::json!({
            "schemaVersion": 2,
            "snapshotSequence": 1,
            "threads": [{
                "id": "thread-1",
                "projectId": "project-1",
                "title": "Port the client",
                "status": "running",
                "createdAt": "2026-01-01T00:00:00.000Z",
                "updatedAt": "2026-01-01T00:00:01.000Z",
                "futureField": {"anything": true}
            }],
            "archivedThreads": [],
            "projects": [{
                "id": "project-1",
                "title": "t3code-rune",
                "workspaceRoot": "/tmp/t3code-rune",
                "createdAt": "2026-01-01T00:00:00.000Z",
                "updatedAt": "2026-01-01T00:00:00.000Z",
                "scripts": []
            }]
        }))
        .unwrap();
        assert_eq!(snapshot.threads.len(), 1);
        assert!(snapshot.threads[0].is_busy());
        assert_eq!(snapshot.projects[0].display_title(), "t3code-rune");
    }

    #[test]
    fn events_apply_to_a_snapshot() {
        let mut snapshot = ShellSnapshot::default();
        let event = parse_shell_event(&serde_json::json!({
            "kind": "thread.updated",
            "sequence": 4,
            "location": "active",
            "thread": {"id": "t1", "projectId": "p1", "title": "One"}
        }));
        let ShellEvent::ThreadUpdated { location, thread } = event else {
            panic!("expected a thread update");
        };
        snapshot.upsert_thread(location, thread);
        assert_eq!(snapshot.thread("t1").unwrap().title, "One");

        let event = parse_shell_event(&serde_json::json!({
            "kind": "thread.updated",
            "sequence": 5,
            "location": "archive",
            "thread": {"id": "t1", "projectId": "p1", "title": "One"}
        }));
        let ShellEvent::ThreadUpdated { location, thread } = event else {
            panic!("expected a thread update");
        };
        snapshot.upsert_thread(location, thread);
        assert!(snapshot.threads.is_empty());
        assert_eq!(snapshot.archived_threads.len(), 1);
    }
}
