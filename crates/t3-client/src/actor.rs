//! The network actor: one socket at a time, typed subscriptions, and recovery.

use crate::connect::{ConnectError, Ws, connect};
use crate::{Command, ConnectionState, Event, Shared};
use futures_util::stream::{SplitSink, SplitStream};
use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use t3_contracts::{
    ClientMessage, DISPATCH_COMMAND, Exit, GET_SERVER_CONFIG, GET_THREAD_PROJECTION, LAUNCH_THREAD,
    ProviderCatalog, RequestId, SUBSCRIBE_SHELL, SUBSCRIBE_THREAD, ServerMessage, ThreadProjection,
    dispatch_result_sequence, error_tag, failure_error, failure_message, message_dispatch, new_id,
    parse_shell_event, parse_thread_event, thread_stop,
};
use tokio::sync::mpsc;
use tokio::time::{Instant, sleep_until};
use tokio_tungstenite::tungstenite::Message;

type Sink = SplitSink<Ws, Message>;

enum Inbound {
    Connect {
        epoch: u64,
        result: Result<Ws, ConnectError>,
    },
    Message {
        epoch: u64,
        message: ServerMessage,
    },
    Closed {
        epoch: u64,
        reason: String,
    },
}

enum Pending {
    Shell,
    Thread {
        thread_id: String,
    },
    Projection {
        thread_id: String,
    },
    Dispatch {
        thread_id: String,
        message_id: String,
    },
    Stop {
        thread_id: String,
    },
    ServerConfig,
    ModelFavorites,
    LaunchThread,
    Respond {
        request_id: String,
    },
    CreateProject {
        title: String,
    },
    Search {
        query: String,
    },
    ThreadAction {
        message: String,
    },
    ThreadDiff {
        thread_id: String,
    },
}

#[derive(Clone)]
struct Target {
    url: String,
    token: String,
}

struct Actor {
    shared: Arc<Shared>,
    commands: mpsc::UnboundedReceiver<Command>,
    inbound_tx: mpsc::UnboundedSender<Inbound>,
    inbound_rx: mpsc::UnboundedReceiver<Inbound>,
    desired: Option<Target>,
    open_thread: Option<String>,
    attempt: u32,
    epoch: u64,
    session: Option<u64>,
    connecting: bool,
    sink: Option<Sink>,
    pending: HashMap<u64, Pending>,
    next_id: u64,
    backoff_until: Option<Instant>,
    refresh_in_flight: bool,
    favorite_queue: std::collections::BTreeMap<(String, String), bool>,
}

pub async fn run(shared: Arc<Shared>, commands: mpsc::UnboundedReceiver<Command>) {
    let (inbound_tx, inbound_rx) = mpsc::unbounded_channel();
    let mut actor = Actor {
        shared,
        commands,
        inbound_tx,
        inbound_rx,
        desired: None,
        open_thread: None,
        attempt: 0,
        epoch: 0,
        session: None,
        connecting: false,
        sink: None,
        pending: HashMap::new(),
        next_id: 0,
        backoff_until: None,
        refresh_in_flight: false,
        favorite_queue: std::collections::BTreeMap::new(),
    };
    actor.run_loop().await;
}

impl Actor {
    async fn run_loop(&mut self) {
        loop {
            let backoff = self.backoff_until;
            tokio::select! {
                biased;
                command = self.commands.recv() => match command {
                    Some(command) => self.handle_command(command).await,
                    None => return,
                },
                inbound = self.inbound_rx.recv() => match inbound {
                    Some(inbound) => self.handle_inbound(inbound).await,
                    None => return,
                },
                _ = sleep_until(backoff.unwrap_or_else(Instant::now)), if backoff.is_some() => {
                    self.backoff_until = None;
                    self.start_connect();
                },
            }
        }
    }

    async fn send_favorite_updates(&mut self) {
        if self.favorite_queue.is_empty()
            || self
                .pending
                .values()
                .any(|pending| matches!(pending, Pending::ModelFavorites))
        {
            return;
        }
        let updates: Vec<serde_json::Value> = std::mem::take(&mut self.favorite_queue).into_iter()
            .map(|((provider,model),favorite)|json!({"provider":provider,"model":model,"favorite":favorite})).collect();
        self.request(
            "server.updateSettings",
            json!({"patch":{"setModelFavorites":updates}}),
            Pending::ModelFavorites,
        )
        .await;
    }

    async fn handle_command(&mut self, command: Command) {
        match command {
            Command::Connect { base_url, token } => match crate::socket_url(&base_url) {
                Ok(url) => {
                    self.desired = Some(Target { url, token });
                    self.open_thread = None;
                    self.attempt = 0;
                    self.teardown_session();
                    self.backoff_until = None;
                    self.start_connect();
                }
                Err(message) => {
                    self.shared
                        .set_status(ConnectionState::Idle, None, Some(message.clone()));
                    self.shared.push(Event::Error {
                        operation: "connect".to_owned(),
                        message,
                    });
                }
            },
            Command::Disconnect => {
                self.desired = None;
                self.open_thread = None;
                self.teardown_session();
                self.backoff_until = None;
                self.shared.set_status(ConnectionState::Idle, None, None);
            }
            Command::OpenThread { thread_id } => {
                self.open_thread = Some(thread_id.clone());
                if self.sink.is_some() {
                    self.interrupt_thread_subscription().await;
                    self.refresh_in_flight = false;
                    self.subscribe_thread(&thread_id).await;
                }
            }
            Command::CloseThread => {
                self.open_thread = None;
                self.refresh_in_flight = false;
                self.interrupt_thread_subscription().await;
            }
            Command::RefreshThread => {
                self.refresh_thread().await;
            }
            Command::SendMessage { thread_id, text } => {
                let text = text.trim();
                if text.is_empty() {
                    return;
                }
                let command_id = new_id();
                let message_id = new_id();
                let payload = message_dispatch(&command_id, &thread_id, &message_id, text);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::Dispatch {
                        thread_id,
                        message_id,
                    },
                )
                .await;
            }
            Command::StopThread { thread_id } => {
                let command_id = new_id();
                let payload = thread_stop(&command_id, &thread_id);
                self.request(DISPATCH_COMMAND, payload, Pending::Stop { thread_id })
                    .await;
            }
            Command::LaunchThread {
                project_id,
                title,
                text,
                model,
                runtime_mode,
            } => {
                let text = text.trim();
                if text.is_empty() {
                    return;
                }
                let command_id = new_id();
                let thread_id = new_id();
                let message_id = new_id();
                let payload = t3_contracts::launch_thread(
                    &command_id,
                    &thread_id,
                    &message_id,
                    &project_id,
                    &title,
                    text,
                    &model,
                    &runtime_mode,
                );
                self.request(LAUNCH_THREAD, payload, Pending::LaunchThread)
                    .await;
            }
            Command::RefreshProviders => {
                self.request(GET_SERVER_CONFIG, json!({}), Pending::ServerConfig)
                    .await;
            }
            Command::RespondApproval {
                thread_id,
                request_id,
                decision,
            } => {
                let command_id = new_id();
                let payload =
                    t3_contracts::respond_approval(&command_id, &thread_id, &request_id, &decision);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::Respond {
                        request_id: request_id.clone(),
                    },
                )
                .await;
            }
            Command::CreateProject {
                workspace_root,
                title,
            } => {
                let command_id = new_id();
                let project_id = new_id();
                let payload =
                    t3_contracts::create_project(&command_id, &project_id, &title, &workspace_root);
                self.request(
                    t3_contracts::MUTATE_PROJECT,
                    payload,
                    Pending::CreateProject {
                        title: title.clone(),
                    },
                )
                .await;
            }
            Command::SearchThreads { query } => {
                self.request(
                    t3_contracts::SEARCH_THREADS,
                    json!({ "query": query }),
                    Pending::Search {
                        query: query.clone(),
                    },
                )
                .await;
            }
            Command::SetThreadPinned { thread_id, pinned } => {
                let command_id = new_id();
                let payload = t3_contracts::set_thread_pinned(&command_id, &thread_id, pinned);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::ThreadAction {
                        message: if pinned {
                            "Pinned the thread".to_owned()
                        } else {
                            "Unpinned the thread".to_owned()
                        },
                    },
                )
                .await;
            }
            Command::SetModelFavorite {
                provider,
                model,
                favorite,
            } => {
                self.favorite_queue.insert((provider, model), favorite);
                self.send_favorite_updates().await;
            }
            Command::SetRuntimeMode { thread_id, mode } => {
                self.request(DISPATCH_COMMAND, json!({"type":"thread.runtime-mode.set", "commandId":new_id(), "threadId":thread_id, "runtimeMode":mode}), Pending::ThreadAction { message: "Updated permissions".to_owned() }).await;
            }
            Command::SetThreadModel { thread_id, model } => {
                let payload = t3_contracts::set_thread_model(&new_id(), &thread_id, &model);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::ThreadAction {
                        message: "Updated the model".to_owned(),
                    },
                )
                .await;
            }
            Command::SetThreadArchived {
                thread_id,
                archived,
            } => {
                let command_id = new_id();
                let payload = t3_contracts::set_thread_archived(&command_id, &thread_id, archived);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::ThreadAction {
                        message: if archived {
                            "Archived the thread".to_owned()
                        } else {
                            "Unarchived the thread".to_owned()
                        },
                    },
                )
                .await;
            }
            Command::LoadThreadDiff {
                thread_id,
                to_turn_count,
            } => {
                self.request(
                    t3_contracts::GET_FULL_THREAD_DIFF,
                    json!({ "threadId": thread_id, "toTurnCount": to_turn_count }),
                    Pending::ThreadDiff {
                        thread_id: thread_id.clone(),
                    },
                )
                .await;
            }
            Command::RespondUserInput {
                thread_id,
                request_id,
                answers,
            } => {
                let command_id = new_id();
                let payload =
                    t3_contracts::respond_user_input(&command_id, &thread_id, &request_id, answers);
                self.request(
                    DISPATCH_COMMAND,
                    payload,
                    Pending::Respond {
                        request_id: request_id.clone(),
                    },
                )
                .await;
            }
        }
    }

    fn start_connect(&mut self) {
        let Some(target) = self.desired.clone() else {
            return;
        };
        self.epoch += 1;
        let epoch = self.epoch;
        self.connecting = true;
        self.shared.set_status(
            ConnectionState::Connecting {
                attempt: self.attempt,
            },
            Some(target.url.clone()),
            None,
        );
        let tx = self.inbound_tx.clone();
        tokio::spawn(async move {
            let result = match tokio::time::timeout(
                Duration::from_secs(12),
                connect(&target.url, &target.token),
            )
            .await
            {
                Ok(result) => result,
                Err(_) => Err(ConnectError::Other("connection timed out".to_owned())),
            };
            let _ = tx.send(Inbound::Connect { epoch, result });
        });
    }

    async fn handle_inbound(&mut self, inbound: Inbound) {
        match inbound {
            Inbound::Connect {
                epoch,
                result: Ok(ws),
            } if self.connecting && epoch == self.epoch => {
                self.connecting = false;
                self.on_connected(epoch, ws).await;
            }
            Inbound::Connect {
                epoch,
                result: Err(error),
            } if self.connecting && epoch == self.epoch => {
                self.connecting = false;
                if let ConnectError::Auth(message) = &error {
                    self.desired = None;
                    self.shared.set_status(
                        ConnectionState::AuthFailed,
                        None,
                        Some(message.clone()),
                    );
                    self.shared.push(Event::Error {
                        operation: "connect".to_owned(),
                        message: message.clone(),
                    });
                    return;
                }
                self.schedule_backoff(error.message().to_owned());
            }
            Inbound::Connect { .. } => {}
            Inbound::Message {
                epoch,
                message: ServerMessage::Pong,
            } => {
                let _ = (epoch, self.session);
            }
            Inbound::Message { epoch, message } => {
                if self.session == Some(epoch) {
                    self.handle_server_message(message).await;
                }
            }
            Inbound::Closed { epoch, reason } => {
                if self.session == Some(epoch) {
                    self.teardown_session();
                    self.schedule_backoff(reason);
                }
            }
        }
    }

    async fn on_connected(&mut self, epoch: u64, ws: Ws) {
        if std::env::var_os("T3_DEBUG").is_some() {
            eprintln!("[t3] connected epoch={epoch}");
        }
        let (sink, stream) = ws.split();
        self.sink = Some(sink);
        self.session = Some(epoch);
        self.attempt = 0;
        self.backoff_until = None;
        self.pending.clear();
        self.refresh_in_flight = false;
        self.shared.set_status(
            ConnectionState::Connected,
            self.desired.as_ref().map(|target| target.url.clone()),
            None,
        );
        self.spawn_reader(epoch, stream);
        self.subscribe_shell().await;
        self.request(GET_SERVER_CONFIG, json!({}), Pending::ServerConfig)
            .await;
        if let Some(thread_id) = self.open_thread.clone() {
            self.subscribe_thread(&thread_id).await;
        }
    }

    fn spawn_reader(&self, epoch: u64, mut stream: SplitStream<Ws>) {
        let tx = self.inbound_tx.clone();
        tokio::spawn(async move {
            while let Some(item) = stream.next().await {
                match item {
                    Ok(Message::Text(text)) => {
                        let message = serde_json::from_str::<ServerMessage>(&text);
                        match message {
                            Ok(message) => {
                                if tx.send(Inbound::Message { epoch, message }).is_err() {
                                    return;
                                }
                            }
                            Err(error) => {
                                let _ = tx.send(Inbound::Closed {
                                    epoch,
                                    reason: format!("unreadable server frame: {error}"),
                                });
                                return;
                            }
                        }
                    }
                    Ok(Message::Binary(bytes)) => {
                        // The server uses JSON text frames; a binary frame is a protocol surprise.
                        let _ = bytes;
                    }
                    Ok(Message::Close(_)) => {
                        let _ = tx.send(Inbound::Closed {
                            epoch,
                            reason: "the server closed the connection".to_owned(),
                        });
                        return;
                    }
                    Ok(_) => {}
                    Err(error) => {
                        let _ = tx.send(Inbound::Closed {
                            epoch,
                            reason: error.to_string(),
                        });
                        return;
                    }
                }
            }
            let _ = tx.send(Inbound::Closed {
                epoch,
                reason: "the connection ended".to_owned(),
            });
        });
    }

    async fn handle_server_message(&mut self, message: ServerMessage) {
        match message {
            ServerMessage::Chunk { request_id, values } => {
                if std::env::var_os("T3_DEBUG").is_some() {
                    eprintln!("[t3] chunk id={request_id} values={}", values.len());
                }
                self.write_frame(ClientMessage::ack(request_id.clone()))
                    .await;
                let Some(id) = numeric_id(&request_id) else {
                    return;
                };
                match self.pending.get(&id) {
                    Some(Pending::Shell) => {
                        for value in values {
                            if std::env::var_os("T3_DEBUG").is_some() {
                                eprintln!(
                                    "[t3] shell item kind={} seq={:?}",
                                    value.get("kind").and_then(|v| v.as_str()).unwrap_or("?"),
                                    value.get("sequence")
                                );
                            }
                            self.shared.push(Event::Shell(parse_shell_event(&value)));
                        }
                    }
                    Some(Pending::Thread { thread_id }) => {
                        let thread_id = thread_id.clone();
                        for value in values {
                            let event = parse_thread_event(&value);
                            self.shared.push(Event::Thread {
                                thread_id: thread_id.clone(),
                                event,
                            });
                        }
                    }
                    _ => {}
                }
            }
            ServerMessage::Exit { request_id, exit } => {
                if std::env::var_os("T3_DEBUG").is_some() {
                    eprintln!("[t3] exit id={request_id}");
                }
                let Some(id) = numeric_id(&request_id) else {
                    return;
                };
                let Some(pending) = self.pending.remove(&id) else {
                    return;
                };
                if is_authorization_failure(&exit) {
                    let message = failure_message_of(&exit);
                    self.teardown_session();
                    self.desired = None;
                    self.shared.set_status(
                        ConnectionState::AuthFailed,
                        None,
                        Some(message.clone()),
                    );
                    self.shared.push(Event::Error {
                        operation: "authorization".to_owned(),
                        message,
                    });
                    return;
                }
                match pending {
                    Pending::Shell | Pending::Thread { .. } => {
                        let message = failure_message_of(&exit);
                        self.shared.push(Event::Error {
                            operation: "subscription".to_owned(),
                            message,
                        });
                        self.teardown_session();
                        self.schedule_backoff("the subscription ended".to_owned());
                    }
                    Pending::Projection { thread_id } => {
                        self.refresh_in_flight = false;
                        match exit.into_result() {
                            Ok(value) => match serde_json::from_value::<ThreadProjection>(value) {
                                Ok(projection) => {
                                    if self.open_thread.as_deref() == Some(thread_id.as_str()) {
                                        self.shared.push(Event::ThreadProjection {
                                            thread_id,
                                            projection,
                                        });
                                    }
                                }
                                Err(error) => self.shared.push(Event::Error {
                                    operation: "read thread".to_owned(),
                                    message: format!("Could not decode the thread: {error}"),
                                }),
                            },
                            Err(message) => self.shared.push(Event::Error {
                                operation: "read thread".to_owned(),
                                message,
                            }),
                        }
                    }
                    Pending::Dispatch {
                        thread_id,
                        message_id,
                    } => match exit.into_result() {
                        Ok(value) => self.shared.push(Event::Sent {
                            thread_id,
                            message_id,
                            sequence: dispatch_result_sequence(&value),
                        }),
                        Err(message) => self.shared.push(Event::Error {
                            operation: "send message".to_owned(),
                            message,
                        }),
                    },
                    Pending::Stop { thread_id } => match exit.into_result() {
                        Ok(_) => self.shared.push(Event::Stopped { thread_id }),
                        Err(message) => self.shared.push(Event::Error {
                            operation: "stop thread".to_owned(),
                            message,
                        }),
                    },
                    Pending::ModelFavorites => {
                        match exit.into_result() {
                            Ok(value) => {
                                match serde_json::from_value::<t3_contracts::CatalogSettings>(value)
                                {
                                    Ok(settings) => self.shared.push(Event::ModelFavorites(
                                        settings.favorites.unwrap_or_default(),
                                    )),
                                    Err(error) => self.shared.push(Event::Error {
                                        operation: "favorites".to_owned(),
                                        message: error.to_string(),
                                    }),
                                }
                            }
                            Err(message) => self.shared.push(Event::Error {
                                operation: "favorites".to_owned(),
                                message,
                            }),
                        };
                        self.send_favorite_updates().await;
                    }
                    Pending::ServerConfig => match exit.into_result() {
                        Ok(value) => match serde_json::from_value::<ProviderCatalog>(value) {
                            Ok(mut catalog) => {
                                catalog.expand_profiles();
                                self.shared.push(Event::Providers(catalog));
                            }
                            Err(error) => self.shared.push(Event::Error {
                                operation: "providers".to_owned(),
                                message: format!("Could not decode providers: {error}"),
                            }),
                        },
                        Err(message) => self.shared.push(Event::Error {
                            operation: "providers".to_owned(),
                            message,
                        }),
                    },
                    Pending::Respond { request_id } => match exit.into_result() {
                        Ok(_) => self.shared.push(Event::Responded { request_id }),
                        Err(message) => self.shared.push(Event::Error {
                            operation: "respond".to_owned(),
                            message,
                        }),
                    },
                    Pending::ThreadDiff { thread_id } => match exit.into_result() {
                        Ok(value) => {
                            match serde_json::from_value::<t3_contracts::ThreadDiff>(value) {
                                Ok(diff) => self.shared.push(Event::ThreadDiff { thread_id, diff }),
                                Err(error) => self.shared.push(Event::Error {
                                    operation: "diff".to_owned(),
                                    message: format!("Could not decode the diff: {error}"),
                                }),
                            }
                        }
                        Err(message) => self.shared.push(Event::Error {
                            operation: "diff".to_owned(),
                            message,
                        }),
                    },
                    Pending::ThreadAction { message } => match exit.into_result() {
                        Ok(_) => self.shared.push(Event::ThreadAction { message }),
                        Err(message) => self.shared.push(Event::Error {
                            operation: "thread action".to_owned(),
                            message,
                        }),
                    },
                    Pending::Search { query } => match exit.into_result() {
                        Ok(value) => {
                            match serde_json::from_value::<t3_contracts::ThreadSearchResults>(value)
                            {
                                Ok(results) => {
                                    self.shared.push(Event::SearchResults { query, results })
                                }
                                Err(error) => self.shared.push(Event::Error {
                                    operation: "search".to_owned(),
                                    message: format!("Could not decode search results: {error}"),
                                }),
                            }
                        }
                        Err(message) => self.shared.push(Event::Error {
                            operation: "search".to_owned(),
                            message,
                        }),
                    },
                    Pending::CreateProject { title } => match exit.into_result() {
                        Ok(_) => self.shared.push(Event::ProjectCreated { title }),
                        Err(message) => self.shared.push(Event::Error {
                            operation: "add project".to_owned(),
                            message,
                        }),
                    },
                    Pending::LaunchThread => match exit.into_result() {
                        Ok(value) => match t3_contracts::launch_result_thread_id(&value) {
                            Some(thread_id) => {
                                self.shared.push(Event::ThreadLaunched { thread_id })
                            }
                            None => self.shared.push(Event::Error {
                                operation: "new thread".to_owned(),
                                message: "The server did not return a thread id".to_owned(),
                            }),
                        },
                        Err(message) => self.shared.push(Event::Error {
                            operation: "new thread".to_owned(),
                            message,
                        }),
                    },
                }
            }
            ServerMessage::Defect { defect } => {
                self.shared.push(Event::Error {
                    operation: "protocol".to_owned(),
                    message: failure_message(&[t3_contracts::Cause::Die { defect }]),
                });
            }
            ServerMessage::ClientProtocolError { error, .. } => {
                let message = error
                    .get("message")
                    .and_then(|value| value.as_str())
                    .map(str::to_owned)
                    .unwrap_or_else(|| error.to_string());
                self.shared.push(Event::Error {
                    operation: "protocol".to_owned(),
                    message,
                });
                self.teardown_session();
                self.schedule_backoff("the server rejected the protocol".to_owned());
            }
            ServerMessage::Pong | ServerMessage::Unknown => {}
        }
    }

    async fn subscribe_shell(&mut self) {
        self.request(SUBSCRIBE_SHELL, json!({}), Pending::Shell)
            .await;
    }

    async fn subscribe_thread(&mut self, thread_id: &str) {
        self.request(
            SUBSCRIBE_THREAD,
            json!({ "threadId": thread_id, "acceptTextDeltas": true }),
            Pending::Thread {
                thread_id: thread_id.to_owned(),
            },
        )
        .await;
    }

    async fn refresh_thread(&mut self) {
        let Some(thread_id) = self.open_thread.clone() else {
            return;
        };
        if self.sink.is_none() {
            return;
        }
        if self.refresh_in_flight {
            return;
        }
        self.refresh_in_flight = true;
        self.request(
            GET_THREAD_PROJECTION,
            json!({ "threadId": thread_id }),
            Pending::Projection {
                thread_id: thread_id.clone(),
            },
        )
        .await;
        if self.sink.is_none() {
            self.refresh_in_flight = false;
        }
    }

    async fn request(&mut self, tag: &str, payload: serde_json::Value, kind: Pending) {
        if self.sink.is_none() {
            self.shared.push(Event::Error {
                operation: "request".to_owned(),
                message: "Not connected".to_owned(),
            });
            return;
        }
        self.next_id += 1;
        let id = self.next_id;
        if std::env::var_os("T3_DEBUG").is_some() {
            eprintln!("[t3] request id={id} tag={tag}");
        }
        self.pending.insert(id, kind);
        self.write_frame(ClientMessage::request(id, tag, payload))
            .await;
    }

    async fn write_frame(&mut self, frame: ClientMessage) {
        let encoded = match serde_json::to_string(&frame) {
            Ok(encoded) => encoded,
            Err(error) => {
                self.shared.push(Event::Error {
                    operation: "encode".to_owned(),
                    message: error.to_string(),
                });
                return;
            }
        };
        let result = match self.sink.as_mut() {
            Some(sink) => sink.send(Message::Text(encoded.into())).await,
            None => return,
        };
        if let Err(error) = result {
            self.teardown_session();
            self.schedule_backoff(error.to_string());
        }
    }

    async fn interrupt_thread_subscription(&mut self) {
        let ids: Vec<u64> = self
            .pending
            .iter()
            .filter_map(|(id, pending)| match pending {
                Pending::Thread { .. } => Some(*id),
                _ => None,
            })
            .collect();
        for id in ids {
            self.pending.remove(&id);
            self.write_frame(ClientMessage::interrupt(RequestId::Number(id)))
                .await;
        }
    }

    fn teardown_session(&mut self) {
        self.favorite_queue.clear();
        self.sink = None;
        self.session = None;
        self.connecting = false;
        self.pending.clear();
        self.refresh_in_flight = false;
    }

    fn schedule_backoff(&mut self, reason: String) {
        if self.desired.is_none() {
            return;
        }
        self.attempt = self.attempt.saturating_add(1);
        let delay = match self.attempt {
            1 => 300,
            2 => 600,
            3 => 1_200,
            4 => 2_400,
            _ => 5_000,
        };
        self.backoff_until = Some(Instant::now() + Duration::from_millis(delay));
        self.shared.set_status(
            ConnectionState::Backoff {
                attempt: self.attempt,
            },
            self.desired.as_ref().map(|target| target.url.clone()),
            Some(reason),
        );
    }
}

fn numeric_id(id: &RequestId) -> Option<u64> {
    match id {
        RequestId::Number(id) => Some(*id),
        RequestId::Text(_) => None,
    }
}

fn is_authorization_failure(exit: &Exit) -> bool {
    match exit {
        Exit::Failure { cause } => {
            failure_error(cause).and_then(error_tag) == Some("EnvironmentAuthorizationError")
        }
        Exit::Success { .. } => false,
    }
}

fn failure_message_of(exit: &Exit) -> String {
    match exit {
        Exit::Failure { cause } => failure_message(cause),
        Exit::Success { .. } => "the request failed".to_owned(),
    }
}
