//! Synthetic shell and timeline data for `--scene home` / `--scene thread` snapshots, so the UI
//! can be rendered and reviewed without a live server.

use t3_contracts::{
    ApprovalOption, Message, ProjectShell, Provider, ProviderAuth, ProviderModel, QuestionOption,
    ShellSnapshot, ThreadDiff, ThreadInfo, ThreadProjection, ThreadShell, TurnItem, UserQuestion,
};

fn iso(seconds_ago: i64) -> String {
    (chrono::Utc::now() - chrono::Duration::seconds(seconds_ago)).to_rfc3339()
}

fn thread(id: &str, project: &str, title: &str, status: &str, seconds_ago: i64) -> ThreadShell {
    ThreadShell {
        id: id.to_owned(),
        project_id: project.to_owned(),
        title: title.to_owned(),
        status: status.to_owned(),
        model_selection: Some(
            serde_json::json!({"instanceId":"codex", "model":"gpt-6.1-sol", "options":{"reasoningEffort":"medium"}}),
        ),
        runtime_mode: "full-access".to_owned(),
        interaction_mode: "default".to_owned(),
        created_at: iso(seconds_ago + 600),
        updated_at: iso(seconds_ago),
        branch: Some("main".to_owned()),
        latest_user_message_at: Some(iso(seconds_ago)),
        ..ThreadShell::default()
    }
}

pub fn shell() -> ShellSnapshot {
    let mut shell = ShellSnapshot {
        schema_version: 2,
        snapshot_sequence: 41,
        threads: vec![
            thread(
                "thread-rust-client",
                "project-rune",
                "Port T3 Code's desktop client to Rust on Rune",
                "running",
                120,
            ),
            thread(
                "thread-terminal",
                "project-rune",
                "Ghostty-VT performance on a million-line scrollback",
                "waiting",
                1_560,
            ),
            thread(
                "thread-sidebar",
                "project-t3",
                "Sidebar keyboard navigation and pinned rows",
                "idle",
                10_800,
            ),
            thread(
                "thread-updater",
                "project-t3",
                "Windows updater: verify Authenticode before the swap",
                "failed",
                86_400,
            ),
            thread(
                "thread-docs",
                "project-docs",
                "Document the direct-connection handshake",
                "idle",
                259_200,
            ),
        ],
        archived_threads: vec![ThreadShell {
            archived_at: Some(iso(172_800)),
            ..thread(
                "thread-archived",
                "project-t3",
                "Investigate WebGPU fallback on older Intel",
                "idle",
                172_800,
            )
        }],
        projects: vec![
            ProjectShell {
                id: "project-rune".to_owned(),
                title: "t3code-rune".to_owned(),
                workspace_root: "/home/dev/t3code-rune".to_owned(),
                pinned_at: Some(iso(86_400)),
                created_at: iso(700_000),
                updated_at: iso(120),
                ..ProjectShell::default()
            },
            ProjectShell {
                id: "project-t3".to_owned(),
                title: "T3 Code".to_owned(),
                workspace_root: "/home/dev/t3code".to_owned(),
                created_at: iso(9_000_000),
                updated_at: iso(300),
                ..ProjectShell::default()
            },
            ProjectShell {
                id: "project-docs".to_owned(),
                title: "Docs".to_owned(),
                workspace_root: "/home/dev/t3-docs".to_owned(),
                created_at: iso(1_000_000),
                updated_at: iso(259_200),
                ..ProjectShell::default()
            },
        ],
    };
    if let Some(updater) = shell
        .threads
        .iter_mut()
        .find(|thread| thread.id == "thread-updater")
    {
        updater.last_error = Some(
            "Authenticode verification failed: the signer does not match the release manifest."
                .to_owned(),
        );
    }
    shell
}

fn message(id: &str, role: &str, text: &str, seconds_ago: i64, streaming: bool) -> Message {
    Message {
        id: id.to_owned(),
        thread_id: "thread-rust-client".to_owned(),
        role: role.to_owned(),
        text: text.to_owned(),
        streaming,
        created_at: iso(seconds_ago + 30),
        updated_at: iso(seconds_ago),
        ..Message::default()
    }
}

pub fn projection(thread: &ThreadShell) -> ThreadProjection {
    let messages = vec![
        message(
            "message-1",
            "user",
            "Port the desktop client to Rust on Rune. Keep T3 Code's server and wire protocol, \
             but rebuild the client natively: projects and threads, the timeline, the composer, \
             terminals, diffs, settings — full parity with today's Electron app.",
            540,
            false,
        ),
        message(
            "message-2",
            "assistant",
            "I started with the part everything else depends on: the connection. T3 Code's server \
             speaks Effect RPC over a WebSocket — one JSON message per frame, requests carrying a \
             caller-chosen id, streamed responses arriving as Chunk batches and ending in an Exit. \
             The Rust client now does the same handshake, authenticates with a bearer token, \
             subscribes to the shell, and reconnects with backoff.\n\n\
             **What works in this slice**\n\n\
             - `orchestration.subscribeShell` — projects, threads, and live updates\n\
             - `orchestration.subscribeThread` — the initial projection for a thread\n\
             - `orchestration.dispatchCommand` with `message.dispatch` — sending a prompt\n\
             - Acknowledgements, heartbeats, authorization errors, and reconnect\n\n\
             The sidebar and thread view you are looking at are Rune elements: no DOM, no \
             Chromium, drawn by the GPU.\n\n\
             ```rust\n\
             let client = t3_client::Client::start();\n\
             client.send(Command::Connect { base_url, token });\n\
             ```",
            480,
            false,
        ),
        message(
            "message-3",
            "user",
            "What is next after the sidebar?",
            120,
            false,
        ),
        message(
            "message-4",
            "assistant",
            "The thread timeline needs its incremental reducer next: domain events currently \
             trigger a debounced projection refetch, which keeps the screen correct but costs a \
             request per burst. Porting the reducer removes that, and unlocks streaming text \
             deltas so assistant replies appear token by token instead of in whole snapshots.",
            60,
            true,
        ),
    ];
    let items = vec![
        turn_item("item-m1", 1_000_001, "user_message", "completed")
            .with_message("message-1"),
        turn_item("item-workspace", 1_000_002, "command_execution", "completed")
            .with_title("Workspace ready"),
        turn_item("item-plan", 1_000_003, "reasoning", "completed").with_text(
            "The connection layer comes first: without the shell and a thread projection, \
             nothing else can be shown. Port the wire format, then the surfaces.",
        ),
        turn_item("item-m2", 1_000_004, "assistant_message", "completed")
            .with_message("message-2"),
        turn_item("item-cargo", 1_000_005, "command_execution", "completed")
            .with_input("cargo check -p t3code-rune")
            .with_output(
                "    Checking t3code-rune v0.1.0\n    Finished `dev` profile [unoptimized] target(s) in 0.39s",
            )
            .with_exit(0),
        turn_item("item-file", 1_000_006, "file_change", "completed")
            .with_file("apps/desktop/src/ui.rs", 941, 12),
        turn_item("item-approval", 1_000_007, "approval_request", "pending")
            .with_request("request-approval")
            .with_options(vec![
                ApprovalOption {
                    decision: "accept".to_owned(),
                    label: "Allow once".to_owned(),
                    warning: None,
                },
                ApprovalOption {
                    decision: "acceptForSession".to_owned(),
                    label: "Always for this session".to_owned(),
                    warning: None,
                },
                ApprovalOption {
                    decision: "decline".to_owned(),
                    label: "Deny".to_owned(),
                    warning: None,
                },
            ]),
        turn_item("item-question", 1_000_008, "user_input_request", "pending")
            .with_request("request-question")
            .with_questions(vec![UserQuestion {
                id: "scope".to_owned(),
                header: "Next surface".to_owned(),
                question: "Which surface should the port take next?".to_owned(),
                options: vec![
                    QuestionOption {
                        label: "Terminals".to_owned(),
                        description: "Ghostty-VT tabs and PTY streaming".to_owned(),
                        value: None,
                    },
                    QuestionOption {
                        label: "Diffs".to_owned(),
                        description: "Review changes and checkpoints".to_owned(),
                        value: None,
                    },
                    QuestionOption {
                        label: "Settings".to_owned(),
                        description: "Appearance, providers, keybindings".to_owned(),
                        value: None,
                    },
                ],
                required: true,
                ..UserQuestion::default()
            }]),
        turn_item("item-m3", 2_000_001, "user_message", "completed")
            .with_message("message-3"),
        turn_item("item-m4", 2_000_002, "assistant_message", "running")
            .with_message("message-4")
            .with_streaming(true),
    ];
    ThreadProjection {
        thread: ThreadInfo {
            id: thread.id.clone(),
            project_id: thread.project_id.clone(),
            title: thread.title.clone(),
            runtime_mode: thread.runtime_mode.clone(),
            interaction_mode: thread.interaction_mode.clone(),
            created_at: thread.created_at.clone(),
            updated_at: thread.updated_at.clone(),
            ..ThreadInfo::default()
        },
        messages,
        turn_items: items,
        updated_at: iso(60),
        ..ThreadProjection::default()
    }
}

fn turn_item(id: &str, ordinal: u64, kind: &str, status: &str) -> TurnItem {
    TurnItem {
        id: id.to_owned(),
        thread_id: "thread-rust-client".to_owned(),
        ordinal,
        kind: kind.to_owned(),
        status: status.to_owned(),
        updated_at: iso(120),
        ..TurnItem::default()
    }
}

trait TurnItemFixture {
    fn with_message(self, id: &str) -> Self;
    fn with_title(self, title: &str) -> Self;
    fn with_text(self, text: &str) -> Self;
    fn with_input(self, input: &str) -> Self;
    fn with_output(self, output: &str) -> Self;
    fn with_exit(self, exit: i32) -> Self;
    fn with_file(self, name: &str, additions: u32, deletions: u32) -> Self;
    fn with_streaming(self, streaming: bool) -> Self;
    fn with_request(self, request_id: &str) -> Self;
    fn with_options(self, options: Vec<ApprovalOption>) -> Self;
    fn with_questions(self, questions: Vec<UserQuestion>) -> Self;
}

impl TurnItemFixture for TurnItem {
    fn with_message(mut self, id: &str) -> Self {
        self.message_id = Some(id.to_owned());
        self
    }
    fn with_title(mut self, title: &str) -> Self {
        self.title = Some(title.to_owned());
        self
    }
    fn with_text(mut self, text: &str) -> Self {
        self.text = Some(text.to_owned());
        self
    }
    fn with_input(mut self, input: &str) -> Self {
        self.input = Some(serde_json::Value::String(input.to_owned()));
        self
    }
    fn with_output(mut self, output: &str) -> Self {
        self.output = Some(serde_json::Value::String(output.to_owned()));
        self
    }
    fn with_exit(mut self, exit: i32) -> Self {
        self.exit_code = Some(exit);
        self
    }
    fn with_file(mut self, name: &str, additions: u32, deletions: u32) -> Self {
        self.file_name = Some(name.to_owned());
        self.additions = Some(additions);
        self.deletions = Some(deletions);
        self
    }
    fn with_streaming(mut self, streaming: bool) -> Self {
        self.streaming = streaming;
        self
    }
    fn with_request(mut self, request_id: &str) -> Self {
        self.request_id = Some(request_id.to_owned());
        self
    }
    fn with_options(mut self, options: Vec<ApprovalOption>) -> Self {
        self.options = options;
        self
    }
    fn with_questions(mut self, questions: Vec<UserQuestion>) -> Self {
        self.questions = questions;
        self
    }
}

fn provider(instance: &str, name: &str, auth: &str, models: &[(&str, &str, bool)]) -> Provider {
    Provider {
        instance_id: instance.to_owned(),
        driver: instance.to_owned(),
        display_name: Some(name.to_owned()),
        enabled: true,
        installed: true,
        status: "ready".to_owned(),
        auth: ProviderAuth {
            status: auth.to_owned(),
        },
        models: models
            .iter()
            .map(|(slug, label, is_default)| ProviderModel {
                slug: (*slug).to_owned(),
                name: (*label).to_owned(),
                is_default: *is_default,
                ..ProviderModel::default()
            })
            .collect(),
        ..Provider::default()
    }
}

pub fn providers() -> Vec<Provider> {
    let capabilities = serde_json::from_value::<t3_contracts::ModelCapabilities>(serde_json::json!({
        "optionDescriptors": [
            { "id":"reasoningEffort", "label":"Reasoning", "type":"select", "role":"reasoning", "currentValue":"low", "options":[
                {"id":"low","label":"Low","isDefault":true}, {"id":"medium","label":"Medium"},
                {"id":"high","label":"High"}, {"id":"xhigh","label":"Extra High"},
                {"id":"max","label":"Max"}, {"id":"ultra","label":"Ultra"}
            ]},
            { "id":"serviceTier", "label":"Speed", "type":"select", "currentValue":"default", "options":[
                {"id":"default","label":"Standard","isDefault":true}, {"id":"fast","label":"Fast"}
            ]},
            { "id":"cyberAccessProgram", "label":"Cyber Access", "type":"select", "currentValue":"standard", "options":[
                {"id":"standard","label":"Standard","isDefault":true}, {"id":"daybreakBlue","label":"Daybreak Blue"}
            ]}
        ]
    })).expect("fixture capabilities");
    let mut codex = provider(
        "codex",
        "Codex",
        "authenticated",
        &[
            ("gpt-6.2-sol", "GPT-6.2-Sol", false),
            ("gpt-6.2-astra", "GPT-6.2-Astra", false),
            ("gpt-6.1-terra", "GPT-6.1 Terra", false),
            ("gpt-6.1-sol", "GPT-6.1-Sol", true),
            ("gpt-6-astra", "GPT-6-Astra", false),
            ("gpt-6-luna", "GPT-6-Luna", false),
            ("gpt-5.6-sol", "GPT-5.6-Sol", false),
        ],
    );
    for model in &mut codex.models {
        model.capabilities = Some(capabilities.clone());
        model.is_legacy = model.slug == "gpt-5.6-sol";
    }
    vec![
        codex,
        provider(
            "opencode",
            "OpenCode",
            "authenticated",
            &[("openai/gpt-5", "GPT-5", true)],
        ),
    ]
}

pub fn diff() -> ThreadDiff {
    ThreadDiff {
        thread_id: "thread-rust-client".to_owned(),
        from_turn_count: 0,
        to_turn_count: 2,
        diff: "\
diff --git a/apps/desktop/src/ui.rs b/apps/desktop/src/ui.rs
index 4f2a111..9a3c222 100644
--- a/apps/desktop/src/ui.rs
+++ b/apps/desktop/src/ui.rs
@@ -12,6 +12,9 @@ pub fn view(app: &App, cx: &mut Cx<App>) -> El {
     let p = palette(cx.system_dark());
     let [top, right, bottom, left] = cx.safe_area();
+    if app.diff_open {
+        return thread_view(app, &p);
+    }
     let root = col().w_full().h_full().fill(p.bg);
     if app.show_connect || app.shell.is_none() {
         root.child(connect_screen(app, &p))
diff --git a/crates/t3-client/src/actor.rs b/crates/t3-client/src/actor.rs
index 1111111..2222222 100644
--- a/crates/t3-client/src/actor.rs
+++ b/crates/t3-client/src/actor.rs
@@ -1,4 +1,4 @@
-//! The network actor: one socket at a time.
+//! The network actor: one socket at a time, typed subscriptions, and recovery.
 
 use crate::connect::{ConnectError, Ws, connect};
-use crate::{Command, ConnectionState, Event, Shared};
+use crate::{Command, ConnectionState, Event, Shared};
"
        .to_owned(),
        repositories: Vec::new(),
    }
}

pub fn launch_shell() -> ShellSnapshot {
    let mut shell = shell();
    shell.projects.truncate(1);
    shell.projects[0].title = "acme/activity-feed".to_owned();
    shell.projects[0].workspace_root = "/demo/acme/activity-feed".to_owned();
    shell.threads.truncate(2);
    shell.threads[0].title = "Make the activity feed accessible".to_owned();
    shell.threads[0].status = "completed".to_owned();
    shell.threads[1].title = "Add keyboard shortcuts".to_owned();
    shell.threads[1].status = "completed".to_owned();
    shell.archived_threads.clear();
    shell
}

pub fn launch_projection(thread: &ThreadShell) -> ThreadProjection {
    let mut projection = projection(thread);
    projection.messages = vec![
        message(
            "demo-prompt",
            "user",
            "Make the activity feed accessible. Add keyboard focus, announce new events, and keep the layout clean.",
            120,
            false,
        ),
        message(
            "demo-reply",
            "assistant",
            "The feed now works with a keyboard and a screen reader.\n\n- Added a visible focus state to each activity.\n- New events are announced through a polite live region.\n- Preserved the existing spacing and layout.\n\n```tsx\n<section aria-label=\"Activity feed\" aria-live=\"polite\">\n  {activities.map(activity => <Activity key={activity.id} {...activity} />)}\n</section>\n```\n\nOpen **Changes** to review the patch.",
            60,
            false,
        ),
    ];
    projection.turn_items = vec![
        turn_item("demo-user",1,"user_message","completed").with_message("demo-prompt"),
        turn_item("demo-reasoning",2,"reasoning","completed").with_text("Keep the current design. Add semantic markup and keyboard access, then review the patch."),
        turn_item("demo-command",3,"command_execution","completed").with_input("npm test -- activity-feed").with_output("PASS activity-feed: keyboard navigation and announcements").with_exit(0),
        turn_item("demo-file",4,"file_change","completed").with_file("src/ActivityFeed.tsx",2,1),
        turn_item("demo-assistant",5,"assistant_message","completed").with_message("demo-reply"),
    ];
    projection
}

pub fn launch_diff() -> ThreadDiff {
    serde_json::from_value(serde_json::json!({"threadId":"thread-rust-client","diff":"diff --git a/src/ActivityFeed.tsx b/src/ActivityFeed.tsx\n--- a/src/ActivityFeed.tsx\n+++ b/src/ActivityFeed.tsx\n@@ -1,5 +1,6 @@\n export function ActivityFeed({ activities }) {\n-  return <section>\n+  return <section aria-label=\"Activity feed\" aria-live=\"polite\">\n+    <h2 className=\"sr-only\">Activity feed</h2>\n     {activities.map(activity => <Activity key={activity.id} {...activity} />)}\n   </section>;\n }\n"})).expect("demo diff")
}

pub fn fill_long_thread(projection: &mut ThreadProjection) {
    projection.messages.clear();
    projection.turn_items.clear();
    for turn in 1..=1_200 {
        for (role, body) in [
            (
                "user",
                format!("Review caching behavior for activity page {turn}."),
            ),
            (
                "assistant",
                format!(
                    "Activity page **{turn}** uses the same query key on reload.\n\n- Confirmed the request is reused.\n- Checked the empty state.\n\n```ts\nconst activityKey = [\"activity\", {turn}];\n```"
                ),
            ),
        ] {
            let ordinal = projection.messages.len() as u64;
            let id = format!("history-message-{ordinal}");
            projection.turn_items.push(TurnItem {
                id: format!("history-item-{ordinal}"),
                ordinal,
                kind: format!("{role}_message"),
                message_id: Some(id.clone()),
                ..TurnItem::default()
            });
            projection.messages.push(Message {
                id,
                role: role.to_owned(),
                text: body,
                ..Message::default()
            });
        }
    }
}
