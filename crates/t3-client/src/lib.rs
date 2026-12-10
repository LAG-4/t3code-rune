//! A T3 Code client: one WebSocket per environment, Effect RPC framing, and typed events.
//!
//! [`Client::start`] spawns a single-threaded Tokio actor on its own thread. Callers send
//! [`Command`]s and drain [`Event`]s; the actor owns the socket, resubscribes after a drop, and
//! wakes the caller through the waker installed with [`Client::set_waker`].

mod actor;
mod connect;
mod ticket;
mod url;

pub use url::socket_url;

use std::sync::{Arc, Mutex};

use t3_contracts::{ShellEvent, ShellSnapshot, ThreadEvent, ThreadProjection};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};

pub use t3_contracts as contracts;

/// Rune's wake hook: cheap to call from the network thread.
pub type Waker = Arc<dyn Fn() + Send + Sync>;

/// What the UI asks the client to do.
#[derive(Clone, Debug)]
pub enum Command {
    /// Connect (or switch) to a server. `base_url` accepts `http(s)://`, `ws(s)://`, or a host.
    Connect {
        base_url: String,
        token: String,
    },
    Disconnect,
    /// Subscribe to this thread's projection; replaces any previously open thread.
    OpenThread {
        thread_id: String,
    },
    CloseThread,
    /// Refetch the open thread's projection now.
    RefreshThread,
    /// Send a user message and start the turn.
    SendMessage {
        thread_id: String,
        text: String,
    },
    /// Stop the thread's active run.
    StopThread {
        thread_id: String,
    },
    /// Start a thread in a project's root checkout with its first message.
    LaunchThread {
        project_id: String,
        title: String,
        text: String,
        model: t3_contracts::ModelSelection,
        runtime_mode: String,
    },
    /// Refetch the provider catalog.
    RefreshProviders,
    /// Answer a permission or tool approval request.
    RespondApproval {
        thread_id: String,
        request_id: String,
        decision: String,
    },
    /// Answer a user-input request with question-id keyed answers.
    RespondUserInput {
        thread_id: String,
        request_id: String,
        answers: serde_json::Value,
    },
    /// Add an existing folder as a project.
    CreateProject {
        workspace_root: String,
        title: String,
    },
    /// Search thread titles and messages.
    SearchThreads {
        query: String,
    },
    /// Pin or unpin a thread.
    SetThreadPinned {
        thread_id: String,
        pinned: bool,
    },
    SetModelFavorite {
        provider: String,
        model: String,
        favorite: bool,
    },
    SetRuntimeMode {
        thread_id: String,
        mode: String,
    },
    SetThreadModel {
        thread_id: String,
        model: t3_contracts::ModelSelection,
    },
    /// Archive or unarchive a thread.
    SetThreadArchived {
        thread_id: String,
        archived: bool,
    },
    /// Load a thread's cumulative diff through `to_turn_count`.
    LoadThreadDiff {
        thread_id: String,
        to_turn_count: u64,
    },
}

/// Where a connection is in its lifecycle.
#[derive(Clone, Debug, PartialEq)]
pub enum ConnectionState {
    Idle,
    Connecting { attempt: u32 },
    Connected,
    Backoff { attempt: u32 },
    AuthFailed,
}

/// A snapshot of the transport state for rendering without draining events.
#[derive(Clone, Debug)]
pub struct Status {
    pub state: ConnectionState,
    pub url: Option<String>,
    pub detail: Option<String>,
}

impl Default for Status {
    fn default() -> Self {
        Status {
            state: ConnectionState::Idle,
            url: None,
            detail: None,
        }
    }
}

/// What the client reports back.
#[derive(Clone, Debug)]
pub enum Event {
    Status(Status),
    Shell(ShellEvent),
    Thread {
        thread_id: String,
        event: ThreadEvent,
    },
    /// A fresh projection from an explicit refetch.
    ThreadProjection {
        thread_id: String,
        projection: ThreadProjection,
    },
    /// A message was accepted by the server.
    Sent {
        thread_id: String,
        message_id: String,
        sequence: Option<u64>,
    },
    /// A thread was launched; the shell will also update.
    ThreadLaunched {
        thread_id: String,
    },
    /// The server's providers and models.
    Providers(t3_contracts::ProviderCatalog),
    ModelFavorites(Vec<t3_contracts::ModelFavorite>),
    /// A pending request was answered.
    Responded {
        request_id: String,
    },
    /// A project was added.
    ProjectCreated {
        title: String,
    },
    /// Thread search results for `query`.
    SearchResults {
        query: String,
        results: t3_contracts::ThreadSearchResults,
    },
    /// A thread action was accepted.
    ThreadAction {
        message: String,
    },
    /// A thread's cumulative diff.
    ThreadDiff {
        thread_id: String,
        diff: t3_contracts::ThreadDiff,
    },
    /// A stop request was accepted.
    Stopped {
        thread_id: String,
    },
    /// A request failed; `operation` names what the user was doing.
    Error {
        operation: String,
        message: String,
    },
}

#[derive(Default)]
pub(crate) struct Shared {
    events: Mutex<Vec<Event>>,
    waker: Mutex<Option<Waker>>,
    status: Mutex<Status>,
}

impl Shared {
    pub(crate) fn push(&self, event: Event) {
        if let Event::Status(status) = &event {
            *self.status.lock().expect("status lock") = status.clone();
        }
        self.events.lock().expect("event lock").push(event);
        if let Some(waker) = self.waker.lock().expect("waker lock").as_ref() {
            waker();
        }
    }

    pub(crate) fn set_status(
        &self,
        state: ConnectionState,
        url: Option<String>,
        detail: Option<String>,
    ) {
        self.push(Event::Status(Status { state, url, detail }));
    }
}

/// The UI's handle to the network actor.
pub struct Client {
    tx: UnboundedSender<Command>,
    shared: Arc<Shared>,
}

impl Client {
    /// Starts the actor thread. The runtime shuts down when the handle drops.
    pub fn start() -> Client {
        let (tx, rx) = unbounded_channel();
        let shared = Arc::new(Shared::default());
        let actor_shared = shared.clone();
        std::thread::Builder::new()
            .name("t3-client".to_owned())
            .spawn(move || {
                match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime.block_on(actor::run(actor_shared, rx)),
                    Err(error) => {
                        actor_shared.push(Event::Error {
                            operation: "network runtime".to_owned(),
                            message: error.to_string(),
                        });
                    }
                }
            })
            .expect("spawn the t3-client thread");
        Client { tx, shared }
    }

    /// Queues a command. Returns false once the actor has stopped.
    pub fn send(&self, command: Command) -> bool {
        self.tx.send(command).is_ok()
    }

    /// Installs (or clears) the redraw hook called when events arrive.
    pub fn set_waker(&self, waker: Option<Waker>) {
        *self.shared.waker.lock().expect("waker lock") = waker;
    }

    /// Takes every event queued since the last drain.
    pub fn drain(&self) -> Vec<Event> {
        std::mem::take(&mut *self.shared.events.lock().expect("event lock"))
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().expect("status lock").clone()
    }
}

/// Applies a shell event to a snapshot in place. Returns true when the snapshot changed.
pub fn apply_shell_event(snapshot: &mut Option<ShellSnapshot>, event: &ShellEvent) -> bool {
    match event {
        ShellEvent::Snapshot {
            snapshot: next,
            resolved_roots,
        } => {
            if resolved_roots.is_empty() {
                *snapshot = Some(next.clone());
            } else if let Some(current) = snapshot {
                // A project-enrichment snapshot names only the projects whose repository
                // identity changed; it never drops threads.
                for project in &next.projects {
                    current.upsert_project(project.clone());
                }
            } else {
                *snapshot = Some(next.clone());
            }
            true
        }
        ShellEvent::ThreadUpdated { location, thread } => {
            if let Some(snapshot) = snapshot {
                snapshot.upsert_thread(*location, thread.clone());
                true
            } else {
                false
            }
        }
        ShellEvent::ProjectUpdated(project) => {
            if let Some(snapshot) = snapshot {
                snapshot.upsert_project(project.clone());
                true
            } else {
                false
            }
        }
        ShellEvent::ProjectRemoved { project_id } => {
            if let Some(snapshot) = snapshot {
                snapshot.remove_project(project_id);
                true
            } else {
                false
            }
        }
        ShellEvent::ThreadRemoved {
            location,
            thread_id,
        } => {
            if let Some(snapshot) = snapshot {
                snapshot.remove_thread(*location, thread_id);
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

/// The archive location type is part of the public event vocabulary.
pub use t3_contracts::ArchiveLocation as ShellLocation;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use t3_contracts::parse_shell_event;

    #[test]
    fn an_enrichment_snapshot_merges_projects_and_keeps_threads() {
        let mut snapshot = None;
        let full = parse_shell_event(&json!({
            "kind": "snapshot",
            "snapshot": {
                "snapshotSequence": 1,
                "threads": [{"id": "t1", "projectId": "p1", "title": "One"}],
                "archivedThreads": [],
                "projects": [{"id": "p1", "title": "Project", "workspaceRoot": "/p"}]
            }
        }));
        apply_shell_event(&mut snapshot, &full);
        assert_eq!(snapshot.as_ref().unwrap().threads.len(), 1);

        let partial = parse_shell_event(&json!({
            "kind": "snapshot",
            "resolvedRepositoryIdentityRoots": ["/p"],
            "snapshot": {
                "snapshotSequence": 2,
                "threads": [],
                "archivedThreads": [],
                "projects": [{"id": "p1", "title": "Renamed", "workspaceRoot": "/p"}]
            }
        }));
        apply_shell_event(&mut snapshot, &partial);
        let snapshot = snapshot.unwrap();
        assert_eq!(snapshot.threads.len(), 1);
        assert_eq!(snapshot.projects.len(), 1);
        assert_eq!(snapshot.projects[0].title, "Renamed");
    }
}
