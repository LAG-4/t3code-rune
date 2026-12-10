//! App state, client events, and actions.

use std::collections::HashMap;

use rune::TextEdit;
use t3_client::{Client, Command, ConnectionState, Event, Status, Waker, apply_shell_event};
use t3_contracts::{
    ModelSelection, Provider, ShellEvent, ShellSnapshot, ThreadEvent, ThreadProjection,
};

use crate::fixtures;

/// What the connect card is showing.
pub struct ConnectForm {
    pub url: TextEdit,
    pub token: TextEdit,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PaletteAction {
    NewThread,
    AddProject,
    Home,
    ToggleDiff,
    TogglePin,
    ToggleArchive,
    Stop,
    Server,
    Disconnect,
    OpenThread(String),
    NewThreadIn(String),
}

#[derive(Clone, Debug)]
pub struct PaletteItem {
    pub title: String,
    pub hint: String,
    pub section: &'static str,
    pub action: PaletteAction,
}

pub struct AddProjectForm {
    pub path: TextEdit,
    pub title: TextEdit,
    pub error: Option<String>,
    pub submitting: bool,
}

pub struct NewThreadForm {
    pub project_id: String,
    pub prompt: TextEdit,
    pub model: Option<ModelSelection>,
    pub runtime_mode: String,
    pub error: Option<String>,
    pub submitting: bool,
}

pub struct ModelPicker {
    pub query: TextEdit,
    pub instance_id: String,
    pub highlighted: usize,
    pub just_opened: bool,
    pub selection: Option<ModelSelection>,
    pub show_legacy: bool,
    pub option_menu: Option<String>,
    pub focus_effort: bool,
    pub hovered_model: Option<String>,
}

pub struct App {
    pub demo_mode: bool,
    pub client: Client,
    pub status: Status,
    pub shell: Option<ShellSnapshot>,
    pub selected: Option<String>,
    pub projection: Option<ThreadProjection>,
    pub loading_thread: bool,
    pub composer: TextEdit,
    pub connect: ConnectForm,
    pub show_connect: bool,
    pub connecting: bool,
    pub pending_send: Option<String>,
    pub notice: Option<String>,
    pub boot: Option<(String, String)>,
    pub providers: Vec<Provider>,
    pub new_thread: Option<NewThreadForm>,
    pub add_project: Option<AddProjectForm>,
    pub expanded: std::collections::HashSet<String>,
    pub answers: HashMap<String, HashMap<String, serde_json::Value>>,
    pub search: TextEdit,
    pub search_results: Vec<t3_contracts::ThreadSearchMatch>,
    pub searching: bool,
    pub thread_menu: bool,
    pub notice_error: bool,
    pub diff_open: bool,
    pub diff_loading: bool,
    pub diff: Option<t3_contracts::ThreadDiff>,
    pub diff_error: Option<String>,
    pub favorites: Vec<t3_contracts::ModelFavorite>,
    pub pending_favorites: HashMap<(String, String), bool>,
    pub collapsed_projects: std::collections::HashSet<String>,
    pub model_picker: Option<ModelPicker>,
    pub palette_open: bool,
    pub palette_query: TextEdit,
    pub palette_selected: usize,
    pub palette_just_opened: bool,
}

impl App {
    pub fn new() -> App {
        let boot = std::env::var("T3_URL").ok().map(|url| {
            let token = std::env::var("T3_TOKEN").unwrap_or_default();
            (url, token)
        });
        let url = boot
            .as_ref()
            .map(|(url, _)| url.clone())
            .unwrap_or_else(|| "http://127.0.0.1:3773".to_owned());
        let token = boot
            .as_ref()
            .map(|(_, token)| token.clone())
            .unwrap_or_default();
        App {
            demo_mode: false,
            client: Client::start(),
            status: Status::default(),
            shell: None,
            selected: None,
            projection: None,
            loading_thread: false,
            composer: TextEdit::new(""),
            connect: ConnectForm {
                url: TextEdit::new(url),
                token: TextEdit::new(token),
                error: None,
            },
            show_connect: boot.is_none(),
            connecting: false,
            pending_send: None,
            notice: None,
            boot,
            providers: Vec::new(),
            new_thread: None,
            add_project: None,
            expanded: std::collections::HashSet::new(),
            answers: HashMap::new(),
            search: TextEdit::new(""),
            search_results: Vec::new(),
            searching: false,
            thread_menu: false,
            notice_error: false,
            diff_open: false,
            diff_loading: false,
            diff: None,
            diff_error: None,
            favorites: Vec::new(),
            pending_favorites: HashMap::new(),
            collapsed_projects: std::collections::HashSet::new(),
            model_picker: None,
            palette_open: false,
            palette_query: TextEdit::new(""),
            palette_selected: 0,
            palette_just_opened: false,
        }
    }

    pub fn setup(&mut self, waker: Waker) {
        self.client.set_waker(Some(waker));
        if let Some((url, token)) = self.boot.take() {
            self.connecting = true;
            self.client.send(Command::Connect {
                base_url: url,
                token,
            });
        }
    }

    pub fn poll(&mut self, tx: &mut rune::Tx) -> bool {
        if let Some(picker) = &mut self.model_picker {
            if picker.just_opened {
                tx.focus("model-search", false);
                picker.just_opened = false;
            }
        }
        if self
            .model_picker
            .as_ref()
            .is_some_and(|picker| picker.focus_effort)
        {
            let selection = self.active_model();
            if let Some(descriptor) = self
                .active_descriptors()
                .iter()
                .find(|descriptor| descriptor.is_reasoning())
            {
                if let Some(id) = descriptor
                    .value(selection.as_ref())
                    .and_then(|value| match value {
                        serde_json::Value::String(value) => Some(value),
                        serde_json::Value::Bool(value) => Some(value.to_string()),
                        _ => None,
                    })
                {
                    tx.focus(format!("effort-{id}"), false);
                }
            }
            if let Some(picker) = &mut self.model_picker {
                picker.focus_effort = false;
            }
        }
        if self.palette_just_opened {
            tx.focus("palette-input", false);
            self.palette_just_opened = false;
        }
        let events = self.client.drain();
        if events.is_empty() {
            return false;
        }
        for event in events {
            self.apply(event);
        }
        true
    }

    pub fn apply(&mut self, event: Event) {
        match event {
            Event::Status(status) => {
                if status.state != ConnectionState::Connected {
                    self.pending_favorites.clear();
                }
                let connected = status.state == ConnectionState::Connected;
                if connected {
                    self.connecting = false;
                    if self.shell.is_some() {
                        self.show_connect = false;
                    }
                }
                if status.state == ConnectionState::AuthFailed {
                    self.connecting = false;
                    self.connect.error = status.detail.clone();
                }
                self.status = status;
            }
            Event::Shell(event) => {
                if matches!(event, ShellEvent::Snapshot { .. }) {
                    // A fresh shell means the workspace is ready; leave any connect card.
                    self.show_connect = false;
                    if self.shell.is_none() {
                        self.shell = Some(ShellSnapshot::default());
                    }
                }
                apply_shell_event(&mut self.shell, &event);
                if let Some(snapshot) = &self.shell {
                    if let Some(selected) = &self.selected {
                        if snapshot.thread(selected).is_none() {
                            self.selected = None;
                            self.projection = None;
                        }
                    }
                }
            }
            Event::Thread { thread_id, event } => {
                if self.selected.as_deref() != Some(thread_id.as_str()) {
                    return;
                }
                match event {
                    ThreadEvent::Snapshot { projection, .. } => {
                        self.projection = Some(projection);
                        self.loading_thread = false;
                    }
                    ThreadEvent::Synchronized => self.loading_thread = false,
                    ThreadEvent::Domain { event, .. } => {
                        let message = t3_contracts::domain_message(&event);
                        let item = t3_contracts::domain_turn_item(&event);
                        if let Some(projection) = &mut self.projection {
                            if let Some(message) = message {
                                projection.upsert_message(message);
                            }
                            if let Some(item) = item {
                                projection.upsert_turn_item(item);
                            }
                        }
                    }
                    ThreadEvent::TextDelta(delta) => {
                        if let Some(projection) = &mut self.projection {
                            projection.apply_text_delta(&delta);
                        }
                    }
                    ThreadEvent::Unknown(_) => {}
                }
            }
            Event::ThreadProjection {
                thread_id,
                projection,
            } => {
                if self.selected.as_deref() == Some(thread_id.as_str()) {
                    self.projection = Some(projection);
                    self.loading_thread = false;
                }
            }
            Event::Sent { .. } => {
                self.pending_send = None;
            }
            Event::ModelFavorites(favorites) => {
                self.pending_favorites.retain(|(provider, model), desired| {
                    favorites
                        .iter()
                        .any(|favorite| &favorite.provider == provider && &favorite.model == model)
                        != *desired
                });
                self.favorites = favorites;
            }
            Event::Providers(catalog) => {
                self.favorites = catalog.settings.favorites.unwrap_or_default();
                self.providers = catalog.providers;
                if self
                    .new_thread
                    .as_ref()
                    .is_some_and(|form| form.model.is_none())
                {
                    let project_id = self
                        .new_thread
                        .as_ref()
                        .map(|form| form.project_id.clone())
                        .unwrap_or_default();
                    let model = self.default_model_for(&project_id);
                    if let Some(form) = &mut self.new_thread {
                        form.model = model;
                    }
                }
            }
            Event::ThreadLaunched { thread_id } => {
                self.new_thread = None;
                self.open_thread(&thread_id);
            }
            Event::ThreadDiff { thread_id, diff } => {
                if self.selected.as_deref() == Some(thread_id.as_str()) {
                    self.diff = Some(diff);
                    self.diff_loading = false;
                    self.diff_error = None;
                }
            }
            Event::ThreadAction { message } => {
                self.thread_menu = false;
                self.notice = Some(message);
                self.notice_error = false;
            }
            Event::SearchResults { query, results } => {
                if self.search.text.trim() == query {
                    self.search_results = results.matches;
                    self.searching = false;
                }
            }
            Event::ProjectCreated { title } => {
                self.add_project = None;
                self.notice = Some(format!("Added {title}"));
                self.notice_error = false;
            }
            Event::Responded { request_id } => {
                self.answers.remove(&request_id);
                self.notice = None;
            }
            Event::Stopped { .. } => {
                self.notice = Some("Stopped the run".to_owned());
                self.notice_error = false;
            }
            Event::Error { operation, message } => {
                if operation == "favorites" {
                    self.pending_favorites.clear();
                }
                if operation == "diff" {
                    self.diff_loading = false;
                    self.diff_error = Some(message);
                    return;
                }
                if operation == "search" {
                    self.searching = false;
                    self.notice = Some(message);
                    self.notice_error = true;
                    return;
                }
                if operation == "add project" {
                    if let Some(form) = &mut self.add_project {
                        form.submitting = false;
                        form.error = Some(message);
                    }
                    return;
                }
                if operation == "new thread" {
                    if let Some(form) = &mut self.new_thread {
                        form.submitting = false;
                        form.error = Some(message);
                    }
                    return;
                }
                if operation == "send message" {
                    if let Some(text) = self.pending_send.take() {
                        if self.composer.text.is_empty() {
                            self.composer.text = text;
                        }
                    }
                }
                self.notice = Some(message);
                self.notice_error = true;
            }
        }
    }

    pub fn connected(&self) -> bool {
        self.status.state == ConnectionState::Connected
    }

    pub fn connect_from_form(&mut self) {
        let url = self.connect.url.text.trim().to_owned();
        if url.is_empty() {
            self.connect.error = Some("Enter the server URL".to_owned());
            return;
        }
        self.connect.error = None;
        self.notice = None;
        self.connecting = true;
        self.shell = None;
        self.selected = None;
        self.projection = None;
        self.client.send(Command::Connect {
            base_url: url,
            token: self.connect.token.text.clone(),
        });
    }

    pub fn disconnect(&mut self) {
        self.pending_favorites.clear();
        self.model_picker = None;
        self.client.send(Command::Disconnect);
        self.shell = None;
        self.selected = None;
        self.projection = None;
        self.show_connect = true;
        self.connecting = false;
        self.notice = None;
        self.status = Status::default();
    }

    pub fn open_thread(&mut self, thread_id: &str) {
        self.model_picker = None;
        if self.selected.as_deref() == Some(thread_id) {
            return;
        }
        self.diff_open = false;
        self.diff = None;
        self.diff_loading = false;
        self.diff_error = None;
        self.selected = Some(thread_id.to_owned());
        self.projection = None;
        self.loading_thread = true;
        self.notice = None;
        self.client.send(Command::OpenThread {
            thread_id: thread_id.to_owned(),
        });
    }

    pub fn search_changed(&mut self) {
        let query = self.search.text.trim().to_owned();
        if query.chars().count() < 2 {
            self.search_results.clear();
            self.searching = false;
            return;
        }
        self.searching = true;
        self.client.send(Command::SearchThreads { query });
    }

    pub fn open_palette(&mut self) {
        self.palette_open = true;
        self.palette_query.clear();
        self.palette_selected = 0;
        self.palette_just_opened = true;
    }

    pub fn close_palette(&mut self) {
        self.palette_open = false;
    }

    pub fn move_palette(&mut self, delta: i32) {
        let len = self.palette_items().len();
        if len == 0 {
            self.palette_selected = 0;
            return;
        }
        let next = (self.palette_selected as i32 + delta).clamp(0, len as i32 - 1);
        self.palette_selected = next as usize;
    }

    pub fn run_palette_selection(&mut self) {
        let items = self.palette_items();
        if let Some(item) = items.get(self.palette_selected.min(items.len().saturating_sub(1))) {
            let action = item.action.clone();
            self.run_palette_action(action);
        }
    }

    pub fn palette_items(&self) -> Vec<PaletteItem> {
        let query = self.palette_query.text.trim().to_lowercase();
        let mut items = Vec::new();
        let mut push =
            |title: String, hint: String, section: &'static str, action: PaletteAction| {
                items.push(PaletteItem {
                    title,
                    hint,
                    section,
                    action,
                });
            };
        push(
            "New thread".to_owned(),
            "Start work in a project".to_owned(),
            "Actions",
            PaletteAction::NewThread,
        );
        push(
            "Add project".to_owned(),
            "Register an existing folder".to_owned(),
            "Actions",
            PaletteAction::AddProject,
        );
        push(
            "Home".to_owned(),
            "Show recent threads and projects".to_owned(),
            "Actions",
            PaletteAction::Home,
        );
        if let Some(thread) = self.selected_thread() {
            push(
                "Toggle changes".to_owned(),
                "Show or hide the thread diff".to_owned(),
                "Actions",
                PaletteAction::ToggleDiff,
            );
            push(
                format!(
                    "{} thread",
                    if thread.pinned_at.is_some() {
                        "Unpin"
                    } else {
                        "Pin"
                    }
                ),
                thread.display_title().to_owned(),
                "Actions",
                PaletteAction::TogglePin,
            );
            push(
                "Archive thread".to_owned(),
                thread.display_title().to_owned(),
                "Actions",
                PaletteAction::ToggleArchive,
            );
            if thread.is_busy() {
                push(
                    "Stop thread".to_owned(),
                    thread.display_title().to_owned(),
                    "Actions",
                    PaletteAction::Stop,
                );
            }
        }
        push(
            "Server connection".to_owned(),
            "Change the URL or token".to_owned(),
            "Actions",
            PaletteAction::Server,
        );
        push(
            "Disconnect".to_owned(),
            "Close the current connection".to_owned(),
            "Actions",
            PaletteAction::Disconnect,
        );

        if let Some(shell) = &self.shell {
            let mut threads: Vec<&t3_contracts::ThreadShell> = shell
                .threads
                .iter()
                .filter(|thread| thread.archived_at.is_none() && thread.deleted_at.is_none())
                .collect();
            threads.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
            for thread in threads
                .into_iter()
                .take(if query.is_empty() { 6 } else { 20 })
            {
                let project = shell
                    .project(&thread.project_id)
                    .map(|project| project.display_title().to_owned())
                    .unwrap_or_default();
                push(
                    thread.display_title().to_owned(),
                    project,
                    "Threads",
                    PaletteAction::OpenThread(thread.id.clone()),
                );
            }
            for project in shell
                .projects
                .iter()
                .filter(|project| project.archived_at.is_none())
                .take(if query.is_empty() { 0 } else { 10 })
            {
                push(
                    project.display_title().to_owned(),
                    format!("New thread · {}", project.workspace_root),
                    "Projects",
                    PaletteAction::NewThreadIn(project.id.clone()),
                );
            }
        }

        if query.is_empty() {
            return items;
        }
        items
            .into_iter()
            .filter(|item| {
                item.title.to_lowercase().contains(&query)
                    || item.hint.to_lowercase().contains(&query)
                    || item.section.to_lowercase().contains(&query)
            })
            .take(12)
            .collect()
    }

    pub fn run_palette_action(&mut self, action: PaletteAction) {
        self.palette_open = false;
        match action {
            PaletteAction::NewThread => self.start_new_thread(),
            PaletteAction::AddProject => self.start_add_project(),
            PaletteAction::Home => self.go_home(),
            PaletteAction::ToggleDiff => self.toggle_diff(),
            PaletteAction::TogglePin => self.toggle_pin(),
            PaletteAction::ToggleArchive => self.toggle_archive(),
            PaletteAction::Stop => self.stop_thread(),
            PaletteAction::Server => self.show_connect = true,
            PaletteAction::Disconnect => self.disconnect(),
            PaletteAction::OpenThread(thread_id) => {
                self.open_thread(&thread_id);
            }
            PaletteAction::NewThreadIn(project_id) => self.start_new_thread_in(&project_id),
        }
    }

    pub fn toggle_diff(&mut self) {
        if self.diff_open {
            self.diff_open = false;
            return;
        }
        self.diff_open = true;
        self.refresh_diff();
    }

    pub fn refresh_diff(&mut self) {
        if !self.diff_open {
            return;
        }
        if self.demo_mode {
            self.diff = Some(fixtures::launch_diff());
            self.diff_loading = false;
            self.diff_error = None;
            return;
        }
        self.diff = None;
        self.diff_error = None;
        self.load_diff();
    }

    fn load_diff(&mut self) {
        let Some(thread_id) = self.selected.clone() else {
            return;
        };
        let turns = self
            .projection
            .as_ref()
            .map(|projection| projection.runs.len() as u64)
            .unwrap_or(0);
        if std::env::var_os("T3_DEBUG").is_some() {
            eprintln!(
                "[t3-app] diff thread={thread_id} turns={turns} projection={}",
                self.projection.is_some()
            );
        }
        if turns == 0 {
            self.diff = Some(t3_contracts::ThreadDiff::default());
            self.diff_loading = false;
            return;
        }
        self.diff_loading = true;
        self.diff_error = None;
        self.client.send(Command::LoadThreadDiff {
            thread_id,
            to_turn_count: turns,
        });
    }

    pub fn close_thread_menu(&mut self) {
        self.thread_menu = false;
    }

    pub fn toggle_pin(&mut self) {
        let Some(thread) = self.selected_thread() else {
            return;
        };
        let thread_id = thread.id.clone();
        let pinned = thread.pinned_at.is_none();
        self.thread_menu = false;
        self.client
            .send(Command::SetThreadPinned { thread_id, pinned });
    }

    pub fn toggle_archive(&mut self) {
        let Some(thread) = self.selected_thread() else {
            return;
        };
        let thread_id = thread.id.clone();
        let archived = thread.archived_at.is_none();
        self.thread_menu = false;
        self.client.send(Command::SetThreadArchived {
            thread_id,
            archived,
        });
        if archived {
            self.go_home();
        }
    }

    pub fn clear_search(&mut self) {
        self.search.clear();
        self.search_results.clear();
        self.searching = false;
    }

    pub fn start_add_project(&mut self) {
        self.add_project = Some(AddProjectForm {
            path: TextEdit::new(""),
            title: TextEdit::new(""),
            error: None,
            submitting: false,
        });
        self.new_thread = None;
        self.notice = None;
    }

    pub fn cancel_add_project(&mut self) {
        self.add_project = None;
    }

    pub fn create_project(&mut self) {
        let Some(form) = &mut self.add_project else {
            return;
        };
        let path = form.path.text.trim().to_owned();
        if path.is_empty() {
            form.error = Some("Enter the folder path".to_owned());
            return;
        }
        let title = form.title.text.trim().to_owned();
        let title = if title.is_empty() {
            path.trim_end_matches('/')
                .rsplit('/')
                .next()
                .unwrap_or("Project")
                .to_owned()
        } else {
            title
        };
        form.submitting = true;
        form.error = None;
        self.client.send(Command::CreateProject {
            workspace_root: path,
            title,
        });
    }

    pub fn start_new_thread(&mut self) {
        let Some(project_id) = self.shell.as_ref().and_then(|shell| {
            shell
                .projects
                .iter()
                .find(|project| project.archived_at.is_none())
                .map(|project| project.id.clone())
        }) else {
            self.notice = Some("Add a project before starting a thread".to_owned());
            self.notice_error = true;
            return;
        };
        self.start_new_thread_in(&project_id);
    }

    pub fn start_new_thread_in(&mut self, project_id: &str) {
        let model = self
            .default_model_for(project_id)
            .or_else(|| pick_catalog_model(&self.providers));
        self.new_thread = Some(NewThreadForm {
            project_id: project_id.to_owned(),
            prompt: TextEdit::new(""),
            model,
            runtime_mode: "full-access".to_owned(),
            error: None,
            submitting: false,
        });
        self.add_project = None;
        self.notice = None;
    }

    pub fn cancel_new_thread(&mut self) {
        self.new_thread = None;
    }

    pub fn select_project(&mut self, project_id: &str) {
        if !self
            .new_thread
            .as_ref()
            .is_some_and(|form| form.project_id != project_id)
        {
            return;
        }
        let model = self.default_model_for(project_id);
        if let Some(form) = &mut self.new_thread {
            form.project_id = project_id.to_owned();
            form.model = model;
            form.error = None;
        }
    }

    pub fn select_runtime_mode(&mut self, mode: &str) {
        if let Some(form) = &mut self.new_thread {
            form.runtime_mode = mode.to_owned();
        }
    }

    pub fn active_model(&self) -> Option<ModelSelection> {
        if let Some(selection) = self
            .model_picker
            .as_ref()
            .and_then(|picker| picker.selection.clone())
        {
            return Some(selection);
        }
        self.new_thread
            .as_ref()
            .and_then(|form| form.model.clone())
            .or_else(|| {
                self.selected_thread()?
                    .model_selection
                    .as_ref()
                    .and_then(parse_model_selection)
            })
    }

    pub fn open_model_picker(&mut self) {
        let selection = self.active_model();
        let instance_id = selection
            .as_ref()
            .map(|model| model.instance_id.clone())
            .or_else(|| {
                self.providers
                    .iter()
                    .find(|provider| provider.usable())
                    .map(|provider| provider.instance_id.clone())
            })
            .unwrap_or_default();
        self.model_picker = Some(ModelPicker {
            query: TextEdit::new(""),
            instance_id,
            highlighted: 0,
            just_opened: true,
            selection,
            show_legacy: false,
            option_menu: None,
            focus_effort: false,
            hovered_model: None,
        });
        let active = self.active_model();
        let selected = self
            .model_choices()
            .iter()
            .position(|(provider, model)| {
                active.as_ref().is_some_and(|active| {
                    active.instance_id == provider.instance_id && active.model == model.slug
                })
            })
            .unwrap_or(0);
        if let Some(picker) = &mut self.model_picker {
            picker.highlighted = selected;
        }
        if self.providers.is_empty() {
            self.client.send(Command::RefreshProviders);
        }
    }

    pub fn model_choices(&self) -> Vec<(&Provider, &t3_contracts::ProviderModel)> {
        let Some(picker) = &self.model_picker else {
            return Vec::new();
        };
        let query = picker.query.text.trim().to_lowercase();
        self.providers
            .iter()
            .filter(|provider| {
                provider.usable()
                    && (query.is_empty()
                        && (provider.instance_id == picker.instance_id
                            || picker.instance_id == "favorites")
                        || !query.is_empty())
            })
            .flat_map(|provider| {
                provider
                    .session_models()
                    .map(move |model| (provider, model))
            })
            .filter(|(provider, model)| {
                if picker.instance_id == "favorites"
                    && !self.is_model_favorite(&provider.instance_id, &model.slug)
                {
                    return false;
                }
                if query.is_empty()
                    && model.is_legacy
                    && !picker.show_legacy
                    && !self.is_model_favorite(&provider.instance_id, &model.slug)
                {
                    return false;
                }
                query.is_empty()
                    || format!(
                        "{} {} {}",
                        provider.display_name(),
                        model.display_name(),
                        model.slug
                    )
                    .to_lowercase()
                    .contains(&query)
            })
            .collect()
    }

    pub fn move_model_highlight(&mut self, delta: isize) {
        let count = self.model_choices().len();
        if let Some(picker) = &mut self.model_picker {
            picker.highlighted = if count == 0 {
                0
            } else {
                picker
                    .highlighted
                    .saturating_add_signed(delta)
                    .min(count - 1)
            };
        }
    }

    pub fn choose_highlighted_model(&mut self) {
        let index = self
            .model_picker
            .as_ref()
            .map(|picker| picker.highlighted)
            .unwrap_or(0);
        let choice = self
            .model_choices()
            .get(index)
            .map(|(provider, model)| (provider.instance_id.clone(), model.slug.clone()));
        if let Some((instance_id, model)) = choice {
            self.select_model(&instance_id, &model);
        }
    }

    pub fn select_model(&mut self, instance_id: &str, model: &str) {
        if !self.providers.iter().any(|provider| {
            provider.instance_id == instance_id
                && provider.usable()
                && provider.session_models().any(|item| item.slug == model)
        }) {
            return;
        }
        let previous = self.active_model();
        let mut selection = previous
            .clone()
            .filter(|active| active.instance_id == instance_id && active.model == model)
            .unwrap_or_else(|| ModelSelection::new(instance_id, model));
        if selection.options.is_none() {
            if let Some(capabilities) = self
                .providers
                .iter()
                .find(|provider| provider.instance_id == instance_id)
                .and_then(|provider| provider.models.iter().find(|item| item.slug == model))
                .and_then(|model| model.capabilities.as_ref())
            {
                for descriptor in &capabilities.option_descriptors {
                    if let Some(value) = previous
                        .as_ref()
                        .and_then(|previous| previous.option_value(&descriptor.id))
                    {
                        if descriptor.kind == "boolean" && value.is_boolean()
                            || descriptor
                                .options
                                .iter()
                                .any(|choice| value.as_str() == Some(choice.id.as_str()))
                        {
                            selection.set_option(&descriptor.id, value.clone());
                        }
                    }
                }
            }
        }
        self.apply_model_selection(selection);
        if let Some(picker) = &mut self.model_picker {
            picker.focus_effort = true;
        }
    }

    pub fn apply_model_selection(&mut self, selection: ModelSelection) {
        if let Some(picker) = &mut self.model_picker {
            picker.selection = Some(selection.clone());
        }
        if let Some(form) = &mut self.new_thread {
            form.model = Some(selection.clone());
            form.error = None;
        } else if self.demo_mode {
            if let Some(thread) = self.shell.as_mut().and_then(|shell| {
                shell
                    .threads
                    .iter_mut()
                    .find(|thread| Some(&thread.id) == self.selected.as_ref())
            }) {
                thread.model_selection = serde_json::to_value(selection).ok();
            }
        } else if let Some(thread_id) = self.selected.clone() {
            self.client.send(Command::SetThreadModel {
                thread_id,
                model: selection,
            });
        }
    }

    pub fn active_descriptors(&self) -> Vec<t3_contracts::ProviderOptionDescriptor> {
        let Some(selection) = self.active_model() else {
            return Vec::new();
        };
        self.providers
            .iter()
            .find(|provider| provider.instance_id == selection.instance_id)
            .and_then(|provider| {
                provider
                    .models
                    .iter()
                    .find(|model| model.slug == selection.model)
            })
            .and_then(|model| model.capabilities.as_ref())
            .map(|cap| cap.option_descriptors.clone())
            .unwrap_or_default()
    }

    pub fn set_model_option(&mut self, id: &str, value: serde_json::Value) {
        let Some(descriptor) = self
            .active_descriptors()
            .into_iter()
            .find(|descriptor| descriptor.id == id)
        else {
            return;
        };
        let allowed = descriptor.kind == "boolean" && value.is_boolean()
            || descriptor.kind == "select"
                && descriptor.options.iter().any(|option| {
                    value.as_str() == Some(option.id.as_str())
                        && !descriptor.prompt_injected_values.contains(&option.id)
                });
        if !allowed {
            return;
        }
        if let Some(mut selection) = self.active_model() {
            selection.set_option(id, value);
            self.apply_model_selection(selection);
        }
        if let Some(picker) = &mut self.model_picker {
            picker.option_menu = None;
        }
    }

    pub fn current_runtime_mode(&self) -> &str {
        self.new_thread
            .as_ref()
            .map(|form| form.runtime_mode.as_str())
            .or_else(|| {
                self.selected_thread()
                    .map(|thread| thread.runtime_mode.as_str())
            })
            .unwrap_or("full-access")
    }

    pub fn change_runtime_mode(&mut self, mode: &str) {
        if let Some(form) = &mut self.new_thread {
            form.runtime_mode = mode.to_owned();
        } else if self.demo_mode {
            if let Some(thread) = self.shell.as_mut().and_then(|shell| {
                shell
                    .threads
                    .iter_mut()
                    .find(|thread| Some(&thread.id) == self.selected.as_ref())
            }) {
                thread.runtime_mode = mode.to_owned();
            }
        } else if let Some(thread_id) = self.selected.clone() {
            self.client.send(Command::SetRuntimeMode {
                thread_id,
                mode: mode.to_owned(),
            });
        }
        if let Some(picker) = &mut self.model_picker {
            picker.option_menu = None;
        }
    }

    pub fn is_model_favorite(&self, provider: &str, model: &str) -> bool {
        if let Some(desired) = self
            .pending_favorites
            .get(&(provider.to_owned(), model.to_owned()))
        {
            return *desired;
        }
        self.favorites
            .iter()
            .any(|favorite| favorite.provider == provider && favorite.model == model)
    }

    pub fn toggle_model_favorite(&mut self, provider: &str, model: &str) {
        if self.demo_mode {
            if self.is_model_favorite(provider, model) {
                self.favorites
                    .retain(|favorite| favorite.provider != provider || favorite.model != model);
            } else {
                self.favorites.push(t3_contracts::ModelFavorite {
                    provider: provider.to_owned(),
                    model: model.to_owned(),
                });
            }
            return;
        }
        let favorite = !self.is_model_favorite(provider, model);
        self.pending_favorites
            .insert((provider.to_owned(), model.to_owned()), favorite);
        self.client.send(Command::SetModelFavorite {
            provider: provider.to_owned(),
            model: model.to_owned(),
            favorite,
        });
    }

    pub fn create_thread(&mut self) {
        let Some(form) = &mut self.new_thread else {
            return;
        };
        let text = form.prompt.text.trim().to_owned();
        if text.is_empty() {
            form.error = Some("Write the first prompt".to_owned());
            return;
        }
        let Some(model) = form.model.clone() else {
            form.error = Some("Choose a provider and model".to_owned());
            return;
        };
        if form.project_id.is_empty() {
            form.error = Some("Choose a project".to_owned());
            return;
        }
        let title = text
            .lines()
            .next()
            .unwrap_or("New thread")
            .chars()
            .take(72)
            .collect::<String>();
        form.submitting = true;
        form.error = None;
        self.client.send(Command::LaunchThread {
            project_id: form.project_id.clone(),
            title,
            text,
            model,
            runtime_mode: form.runtime_mode.clone(),
        });
    }

    fn default_model_for(&self, project_id: &str) -> Option<ModelSelection> {
        if let Some(shell) = &self.shell {
            if let Some(project) = shell.project(project_id) {
                if let Some(model) = project
                    .default_model_selection
                    .as_ref()
                    .and_then(parse_model_selection)
                {
                    return Some(model);
                }
            }
            if let Some(thread) = shell
                .threads
                .iter()
                .filter(|thread| thread.project_id == project_id)
                .max_by(|a, b| a.updated_at.cmp(&b.updated_at))
            {
                if let Some(model) = thread
                    .model_selection
                    .as_ref()
                    .and_then(parse_model_selection)
                {
                    return Some(model);
                }
            }
        }
        pick_catalog_model(&self.providers)
    }

    pub fn respond_approval(&mut self, request_id: &str, decision: &str) {
        let Some(thread_id) = self.selected.clone() else {
            return;
        };
        self.client.send(Command::RespondApproval {
            thread_id,
            request_id: request_id.to_owned(),
            decision: decision.to_owned(),
        });
    }

    pub fn toggle_answer(
        &mut self,
        request_id: &str,
        question: &t3_contracts::UserQuestion,
        option: &t3_contracts::QuestionOption,
    ) {
        let values = self.answers.entry(request_id.to_owned()).or_default();
        let value = option.answer_value();
        if question.multi_select {
            let entry = values
                .entry(question.id.clone())
                .or_insert_with(|| serde_json::Value::Array(Vec::new()));
            let mut selected = match entry {
                serde_json::Value::Array(items) => std::mem::take(items),
                _ => Vec::new(),
            };
            if let Some(index) = selected
                .iter()
                .position(|item| item.as_str() == Some(value.as_str()))
            {
                selected.remove(index);
            } else {
                selected.push(serde_json::Value::String(value));
            }
            *entry = serde_json::Value::Array(selected);
        } else {
            values.insert(question.id.clone(), serde_json::Value::String(value));
        }
    }

    pub fn is_selected(&self, request_id: &str, question_id: &str, value: &str) -> bool {
        let Some(values) = self.answers.get(request_id) else {
            return false;
        };
        match values.get(question_id) {
            Some(serde_json::Value::Array(items)) => {
                items.iter().any(|item| item.as_str() == Some(value))
            }
            Some(serde_json::Value::String(selected)) => selected == value,
            _ => false,
        }
    }

    pub fn can_submit_answers(
        &self,
        request_id: &str,
        questions: &[t3_contracts::UserQuestion],
    ) -> bool {
        let Some(values) = self.answers.get(request_id) else {
            return false;
        };
        questions.iter().all(|question| {
            !question.required
                || values.get(&question.id).is_some_and(|value| match value {
                    serde_json::Value::Array(items) => !items.is_empty(),
                    serde_json::Value::String(text) => !text.is_empty(),
                    _ => false,
                })
        })
    }

    pub fn submit_answers(&mut self, request_id: &str) {
        let Some(thread_id) = self.selected.clone() else {
            return;
        };
        let Some(values) = self.answers.get(request_id) else {
            return;
        };
        self.client.send(Command::RespondUserInput {
            thread_id,
            request_id: request_id.to_owned(),
            answers: serde_json::Value::Object(
                values
                    .iter()
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect(),
            ),
        });
    }

    pub fn toggle_expanded(&mut self, id: &str) {
        if !self.expanded.remove(id) {
            self.expanded.insert(id.to_owned());
        }
    }

    pub fn go_home(&mut self) {
        self.model_picker = None;
        self.thread_menu = false;
        self.diff_open = false;
        self.diff_loading = false;
        self.diff = None;
        self.diff_error = None;
        self.selected = None;
        self.projection = None;
        self.loading_thread = false;
        self.client.send(Command::CloseThread);
    }

    pub fn send_message(&mut self) {
        let Some(thread_id) = self.selected.clone() else {
            return;
        };
        let text = self.composer.text.trim().to_owned();
        if text.is_empty() || !self.connected() {
            return;
        }
        self.pending_send = Some(text.clone());
        self.composer.clear();
        self.notice = None;
        self.client.send(Command::SendMessage { thread_id, text });
    }

    pub fn stop_thread(&mut self) {
        let Some(thread_id) = self.selected.clone() else {
            return;
        };
        self.client.send(Command::StopThread { thread_id });
    }

    /// The selected thread's shell row, when both exist.
    pub fn selected_thread(&self) -> Option<&t3_contracts::ThreadShell> {
        let snapshot = self.shell.as_ref()?;
        let id = self.selected.as_ref()?;
        snapshot.thread(id)
    }

    pub fn scene_connect(&mut self) {
        self.show_connect = true;
        self.shell = None;
    }

    pub fn scene_home(&mut self) {
        self.shell = Some(fixtures::shell());
        self.selected = None;
        self.show_connect = false;
        self.status.state = ConnectionState::Connected;
        self.status.url = Some("http://127.0.0.1:3773".to_owned());
        self.status.detail = None;
    }

    pub fn scene_add_project(&mut self) {
        self.scene_home();
        self.start_add_project();
    }

    pub fn scene_new_thread(&mut self) {
        self.scene_home();
        self.providers = fixtures::providers();
        self.start_new_thread();
    }

    pub fn scene_palette(&mut self) {
        self.scene_thread();
        self.open_palette();
    }

    pub fn scene_thread_diff(&mut self) {
        self.scene_thread();
        self.diff_open = true;
        self.diff = Some(fixtures::diff());
        self.diff_loading = false;
    }

    pub fn scene_thread_menu(&mut self) {
        self.scene_thread();
        self.thread_menu = true;
    }

    pub fn scene_launch_demo(&mut self) {
        self.scene_thread();
        self.demo_mode = true;
        self.shell = Some(fixtures::launch_shell());
        let thread = self
            .shell
            .as_ref()
            .and_then(|shell| shell.threads.first())
            .expect("demo thread")
            .clone();
        self.selected = Some(thread.id.clone());
        self.projection = Some(fixtures::launch_projection(&thread));
        self.diff = Some(fixtures::launch_diff());
        self.status.url = Some("Scripted demo data".to_owned());
    }

    pub fn scene_long_thread(&mut self) {
        self.scene_thread();
        fixtures::fill_long_thread(self.projection.as_mut().expect("fixture projection"));
    }

    pub fn scene_thread(&mut self) {
        let shell = fixtures::shell();
        let thread = shell
            .threads
            .first()
            .expect("the fixture always has a thread")
            .clone();
        self.selected = Some(thread.id.clone());
        self.providers = fixtures::providers();
        self.projection = Some(fixtures::projection(&thread));
        self.shell = Some(shell);
        self.loading_thread = false;
        self.show_connect = false;
        self.status.state = ConnectionState::Connected;
        self.status.url = Some("http://127.0.0.1:3773".to_owned());
        self.status.detail = None;
    }
}

pub fn connection_label(status: &Status) -> String {
    match &status.state {
        ConnectionState::Idle => "Disconnected".to_owned(),
        ConnectionState::Connecting { .. } => "Connecting…".to_owned(),
        ConnectionState::Connected => "Connected".to_owned(),
        ConnectionState::Backoff { .. } => "Reconnecting…".to_owned(),
        ConnectionState::AuthFailed => "Access denied".to_owned(),
    }
}

pub fn server_label(url: &str) -> String {
    let trimmed = url.trim();
    let without_scheme = trimmed
        .strip_prefix("http://")
        .or_else(|| trimmed.strip_prefix("https://"))
        .or_else(|| trimmed.strip_prefix("ws://"))
        .or_else(|| trimmed.strip_prefix("wss://"))
        .unwrap_or(trimmed);
    without_scheme
        .split('/')
        .next()
        .unwrap_or(without_scheme)
        .to_owned()
}

/// A compact age label for timeline rows: `now`, `4m`, `2h`, `3d`, then a date.
pub fn relative_time(iso: &str) -> String {
    let Ok(parsed) = chrono::DateTime::parse_from_rfc3339(iso) else {
        return String::new();
    };
    let now = chrono::Utc::now();
    let then = parsed.with_timezone(&chrono::Utc);
    let age = now.signed_duration_since(then);
    if age.num_seconds() < 0 {
        return String::new();
    }
    if age.num_seconds() < 60 {
        "now".to_owned()
    } else if age.num_minutes() < 60 {
        format!("{}m", age.num_minutes())
    } else if age.num_hours() < 24 {
        format!("{}h", age.num_hours())
    } else if age.num_days() < 7 {
        format!("{}d", age.num_days())
    } else if age.num_days() < 365 {
        then.format("%b %-d").to_string()
    } else {
        then.format("%b %-d, %Y").to_string()
    }
}

fn parse_model_selection(value: &serde_json::Value) -> Option<ModelSelection> {
    let instance_id = value
        .get("instanceId")
        .or_else(|| value.get("provider"))
        .and_then(serde_json::Value::as_str)?;
    let model = value.get("model").and_then(serde_json::Value::as_str)?;
    let mut selection = ModelSelection::new(instance_id, model);
    selection.options = value.get("options").cloned();
    Some(selection)
}

fn pick_catalog_model(providers: &[Provider]) -> Option<ModelSelection> {
    for provider in providers.iter().filter(|provider| provider.usable()) {
        let model = provider
            .session_models()
            .find(|model| model.is_default)
            .or_else(|| provider.session_models().next())?;
        return Some(ModelSelection::new(&provider.instance_id, &model.slug));
    }
    None
}
