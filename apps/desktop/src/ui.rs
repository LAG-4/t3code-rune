//! The Rune surface: connect card, sidebar, home, thread timeline, and composer.

use rune::{Color, Cx, El, ScrollSpec, TextStyle, col, el, row, text, text_input};
use rune_kit::{Kit, Markdown, MarkdownStyle};
use t3_contracts::{Message, ProjectShell, ThreadShell};

use crate::app::{App, NewThreadForm, connection_label, relative_time, server_label};
use crate::theme::{Palette, palette, status_color, status_label};

pub fn view(app: &App, cx: &mut Cx<App>) -> El {
    let p = palette(cx.system_dark());
    let [top, right, bottom, left] = cx.safe_area();
    let root = col()
        .key("root")
        .w_full()
        .h_full()
        .pt(top)
        .pr(right)
        .pb(bottom)
        .pl(left)
        .fill(p.bg);
    if app.show_connect || app.shell.is_none() {
        root.child(connect_screen(app, &p))
    } else {
        root.child(main_layout(app, &p))
    }
}

fn font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

fn body_font() -> TextStyle {
    TextStyle::new(13.5, 400.0).lh(21.0)
}

fn dot(color: Color, size: f32) -> El {
    el().size(size, size)
        .radius(size / 2.0)
        .fill(color)
        .shrink_by(0.0)
}

fn divider(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.border)
}

fn action(label: &str, p: &Palette, on_press: impl Fn(&mut App) + 'static) -> El {
    el().role("button")
        .label(label.to_owned())
        .h(26.0)
        .px(8.0)
        .center()
        .radius(6.0)
        .hover(p.hover)
        .child(
            text(label.to_owned())
                .font(font(11.5, 500.0))
                .color(p.text_dim),
        )
        .on_press(on_press)
}

fn connect_screen(app: &App, p: &Palette) -> El {
    let url_field = text_input(&app.connect.url, font(13.0, 400.0))
        .key("connect-url")
        .label("Server URL")
        .placeholder("http://127.0.0.1:3773", p.text_faint)
        .color(p.text)
        .w_full()
        .h(40.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .on_edit(|s: &mut App| &mut s.connect.url)
        .on_submit(|s: &mut App, _| s.connect_from_form());
    let token_field = text_input(&app.connect.token, font(13.0, 400.0))
        .key("connect-token")
        .label("Access token")
        .placeholder("Paste a bearer token", p.text_faint)
        .color(p.text)
        .w_full()
        .h(40.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .secure()
        .on_edit(|s: &mut App| &mut s.connect.token)
        .on_submit(|s: &mut App, _| s.connect_from_form());
    let connect = el()
        .key("connect-submit")
        .role("button")
        .h(40.0)
        .w_full()
        .center()
        .radius(8.0)
        .fill(p.primary)
        .hover(
            p.primary
                .mix(Color::WHITE, if p.dark { 0.08 } else { -0.12 }),
        )
        .child(text("Connect").font(font(13.0, 600.0)).color(p.on_primary))
        .on_press(|s: &mut App| s.connect_from_form());

    let status = if let Some(error) = &app.connect.error {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(dot(p.danger, 6.0))
            .child(text(error.clone()).font(font(12.0, 500.0)).color(p.danger))
    } else if app.status.state == t3_client::ConnectionState::Connected {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(dot(p.success, 6.0))
            .child(
                text("Connected — loading the workspace…")
                    .font(font(12.0, 500.0))
                    .color(p.text_dim),
            )
    } else if app.connecting {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(dot(p.warning, 6.0))
            .child(
                text("Connecting…")
                    .font(font(12.0, 500.0))
                    .color(p.text_dim),
            )
    } else {
        row()
            .w_full()
            .gap(6.0)
            .center_y()
            .child(dot(p.text_faint, 6.0))
            .child(
                text("Not connected")
                    .font(font(12.0, 500.0))
                    .color(p.text_dim),
            )
    };

    col().w_full().h_full().center().fill(p.bg).child(
        col()
            .w(430.0)
            .padding(28.0)
            .gap(12.0)
            .radius(16.0)
            .fill(p.card)
            .border(1.0, p.border)
            .shadow(0.0, 24.0, Color::BLACK.alpha(0.35))
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(dot(p.success, 7.0))
                    .child(text("T3 Code").font(font(22.0, 650.0)).color(p.text))
                    .child(el().grow(1.0))
                    .child(if app.shell.is_some() {
                        action("Back", p, |s: &mut App| s.show_connect = false)
                    } else {
                        el().size(0.0, 0.0)
                    }),
            )
            .child(
                text("A native Rust client on the Rune engine.")
                    .font(font(12.5, 400.0))
                    .color(p.text_dim)
                    .w_full()
                    .wrap(),
            )
            .child(divider(p).mt(6.0))
            .child(field_label("Server URL", p))
            .child(url_field)
            .child(field_label("Access token", p))
            .child(token_field)
            .child(connect)
            .child(status)
            .child(
                text(
                    "Host a server with `t3 serve`, then mint a token with \
                         `t3 auth session issue --token-only`.",
                )
                .font(font(11.0, 400.0))
                .color(p.text_faint)
                .w_full()
                .wrap(),
            ),
    )
}

fn field_label(label: &str, p: &Palette) -> El {
    text(label.to_owned())
        .font(font(11.0, 600.0).tracking(0.3))
        .color(p.text_dim)
}

fn main_layout(app: &App, p: &Palette) -> El {
    let connected = app.connected();
    let mut content = col().key("content").grow(1.0).h_full().min_h(0.0).shrink();
    if !connected {
        content = content.child(reconnect_banner(app, p).key("reconnect-banner"));
    }
    content = content.child(if let Some(form) = &app.new_thread {
        new_thread_view(app, form, p)
    } else if app.selected.is_some() {
        thread_view(app, p)
    } else {
        home(app, p)
    });
    row()
        .key("main")
        .w_full()
        .h_full()
        .fill(p.bg)
        .child(sidebar(app, p))
        .child(content)
}

fn reconnect_banner(app: &App, p: &Palette) -> El {
    let detail = app
        .status
        .detail
        .clone()
        .or_else(|| app.notice.clone())
        .unwrap_or_else(|| "The connection dropped; retrying in the background.".to_owned());
    row()
        .w_full()
        .h(34.0)
        .shrink_by(0.0)
        .px(16.0)
        .gap(8.0)
        .center_y()
        .fill(p.selected)
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(dot(p.warning, 6.0))
        .child(
            text(format!("{}  {detail}", connection_label(&app.status)))
                .font(font(11.5, 500.0))
                .color(p.text_dim)
                .truncate()
                .grow(1.0),
        )
        .child(action("Reconnect", p, |s: &mut App| {
            s.connect_from_form();
        }))
}

fn sidebar(app: &App, p: &Palette) -> El {
    let mut list = col().w_full().gap(1.0).px(8.0).py(8.0);
    if let Some(shell) = &app.shell {
        for (project, threads) in grouped(shell) {
            list = list
                .child(project_header(&project, threads.len(), p))
                .children(threads.iter().map(|thread| thread_row(app, thread, p)))
                .child(el().key(format!("project-gap-{}", project.id)).h(10.0));
        }
    }
    let header = row()
        .w_full()
        .h(46.0)
        .shrink_by(0.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(dot(status_color_of(app, p), 7.0))
        .child(text("T3 Code").font(font(13.0, 650.0)).color(p.text))
        .child(el().grow(1.0))
        .child(action("Server", p, |s: &mut App| s.show_connect = true));

    let server = app
        .status
        .url
        .as_deref()
        .map(server_label)
        .unwrap_or_else(|| server_label(&app.connect.url.text));
    let footer = col()
        .w_full()
        .shrink_by(0.0)
        .px(12.0)
        .py(10.0)
        .gap(6.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border)
        .child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(dot(status_color_of(app, p), 6.0))
                .child(
                    text(connection_label(&app.status))
                        .font(font(11.5, 500.0))
                        .color(p.text_dim)
                        .grow(1.0),
                )
                .child(action("Disconnect", p, |s: &mut App| s.disconnect())),
        )
        .child(
            text(server)
                .font(font(10.5, 400.0).mono())
                .color(p.text_faint)
                .truncate(),
        );

    col()
        .w(288.0)
        .h_full()
        .shrink_by(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .child(header)
        .child(
            row().w_full().shrink_by(0.0).px(8.0).pt(8.0).child(
                el().key("new-thread")
                    .role("button")
                    .label("New thread")
                    .w_full()
                    .h(30.0)
                    .center()
                    .radius(6.0)
                    .fill(p.card)
                    .hover(p.selected)
                    .child(text("+  New thread").font(font(12.0, 550.0)).color(p.text))
                    .on_press(|s: &mut App| s.start_new_thread()),
            ),
        )
        .child(
            col()
                .key("sidebar-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .scroll_edge_fade(18.0)
                .child(list),
        )
        .child(footer)
}

fn status_color_of(app: &App, p: &Palette) -> Color {
    if app.connected() {
        p.success
    } else if app.connecting {
        p.warning
    } else {
        p.text_faint
    }
}

fn grouped(shell: &t3_contracts::ShellSnapshot) -> Vec<(ProjectShell, Vec<ThreadShell>)> {
    let mut projects: Vec<ProjectShell> = shell.projects.clone();
    projects.sort_by(|a, b| {
        b.pinned_at
            .is_some()
            .cmp(&a.pinned_at.is_some())
            .then_with(|| {
                a.display_title()
                    .to_lowercase()
                    .cmp(&b.display_title().to_lowercase())
            })
    });
    let mut groups = Vec::new();
    for project in projects {
        let mut threads: Vec<ThreadShell> = shell
            .threads
            .iter()
            .filter(|thread| {
                thread.project_id == project.id
                    && thread.archived_at.is_none()
                    && thread.deleted_at.is_none()
            })
            .cloned()
            .collect();
        threads.sort_by(|a, b| {
            b.pinned_at
                .is_some()
                .cmp(&a.pinned_at.is_some())
                .then_with(|| b.updated_at.cmp(&a.updated_at))
        });
        if !threads.is_empty() {
            groups.push((project, threads));
        }
    }
    groups
}

fn project_header(project: &ProjectShell, count: usize, p: &Palette) -> El {
    row()
        .key(format!("project-header-{}", project.id))
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .child(
            text(project.display_title().to_uppercase())
                .font(font(10.5, 650.0).tracking(0.6))
                .color(p.text_faint)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(count.to_string())
                .font(font(10.5, 500.0))
                .color(p.text_faint),
        )
}

fn thread_row(app: &App, thread: &ThreadShell, p: &Palette) -> El {
    let selected = app.selected.as_deref() == Some(thread.id.as_str());
    let id = thread.id.clone();
    let title = thread.display_title().to_owned();
    let status = thread.status.clone();
    row()
        .key(format!("thread-{}", thread.id))
        .role("button")
        .label(title.clone())
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .hover(p.hover)
        .hit()
        .on_press(move |s: &mut App| s.open_thread(&id))
        .child(dot(status_color(&status, p), 6.0))
        .child(
            text(title)
                .font(font(12.5, if selected { 550.0 } else { 400.0 }))
                .color(if selected { p.text } else { p.text_dim })
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(relative_time(&thread.updated_at))
                .font(font(10.5, 400.0))
                .color(p.text_faint)
                .shrink_by(0.0),
        )
}

fn home(app: &App, p: &Palette) -> El {
    let shell = app.shell.as_ref();
    let project_count = shell.map(|s| s.projects.len()).unwrap_or(0);
    let thread_count = shell.map(|s| s.threads.len()).unwrap_or(0);
    let mut recents: Vec<ThreadShell> = shell
        .map(|s| {
            s.threads
                .iter()
                .filter(|thread| thread.archived_at.is_none() && thread.deleted_at.is_none())
                .cloned()
                .collect()
        })
        .unwrap_or_default();
    recents.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
    recents.truncate(8);

    let mut body = col().w_full().gap(22.0).padding(28.0);
    body = body.child(
        col()
            .key("home-hero")
            .w_full()
            .gap(6.0)
            .child(text("T3 Code").font(font(28.0, 680.0)).color(p.text))
            .child(
                text(format!(
                    "Native Rust client · {project_count} projects · {thread_count} active threads"
                ))
                .font(font(12.5, 400.0))
                .color(p.text_dim)
                .w_full()
                .wrap(),
            ),
    );

    if !recents.is_empty() {
        let mut recent_list = col().w_full().gap(2.0);
        for thread in &recents {
            let project = shell
                .and_then(|s| s.project(&thread.project_id))
                .map(|project| project.display_title().to_owned())
                .unwrap_or_default();
            recent_list = recent_list.child(recent_row(app, thread, &project, p));
        }
        body = body.child(
            col()
                .key("home-recents")
                .w_full()
                .gap(8.0)
                .child(section_title("Recent threads", p))
                .child(recent_list),
        );
    }

    if let Some(shell) = shell {
        let mut projects = col().w_full().gap(2.0);
        for project in &shell.projects {
            let count = shell
                .threads
                .iter()
                .filter(|thread| thread.project_id == project.id)
                .count();
            projects = projects.child(project_row(project, count, p));
        }
        body = body.child(
            col()
                .key("home-projects")
                .w_full()
                .gap(8.0)
                .child(section_title("Projects", p))
                .child(projects),
        );
    }

    col()
        .key("home")
        .w_full()
        .h_full()
        .min_h(0.0)
        .child(
            row()
                .w_full()
                .h(56.0)
                .shrink_by(0.0)
                .px(20.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
                .child(text("Home").font(font(13.0, 600.0)).color(p.text)),
        )
        .child(
            col()
                .key("home-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
}

fn section_title(title: &str, p: &Palette) -> El {
    text(title.to_owned())
        .font(font(11.0, 650.0).tracking(0.4))
        .color(p.text_faint)
        .w_full()
}

fn recent_row(app: &App, thread: &ThreadShell, project: &str, p: &Palette) -> El {
    let id = thread.id.clone();
    let title = thread.display_title().to_owned();
    let status = thread.status.clone();
    let updated = relative_time(&thread.updated_at);
    row()
        .key(format!("recent-{}", thread.id))
        .role("button")
        .label(title.clone())
        .w_full()
        .h(42.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(p.card)
        .hover(p.selected)
        .hit()
        .on_press(move |s: &mut App| s.open_thread(&id))
        .child(dot(status_color(&status, p), 6.0))
        .child(
            text(title)
                .font(font(12.5, 500.0))
                .color(p.text)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(project.to_owned())
                .font(font(11.0, 400.0))
                .color(p.text_faint)
                .truncate(),
        )
        .child(
            text(updated)
                .font(font(10.5, 400.0))
                .color(p.text_faint)
                .shrink_by(0.0),
        )
        .child(if app.selected.as_deref() == Some(thread.id.as_str()) {
            dot(p.success, 5.0)
        } else {
            el().size(0.0, 0.0)
        })
}

fn project_row(project: &ProjectShell, count: usize, p: &Palette) -> El {
    row()
        .key(format!("project-{}", project.id))
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(p.card)
        .child(
            text(project.display_title().to_owned())
                .font(font(12.5, 550.0))
                .color(p.text),
        )
        .child(
            text(project.workspace_root.clone())
                .font(font(10.5, 400.0).mono())
                .color(p.text_faint)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(format!(
                "{count} thread{}",
                if count == 1 { "" } else { "s" }
            ))
            .font(font(10.5, 400.0))
            .color(p.text_faint),
        )
}

fn new_thread_view(app: &App, form: &NewThreadForm, p: &Palette) -> El {
    let shell = app.shell.as_ref();
    let projects = shell
        .map(|shell| shell.projects.clone())
        .unwrap_or_default();

    let mut body = col().w_full().gap(20.0).padding(24.0);
    body = body.child(section_title("Project", p));
    let mut project_list = col().w_full().gap(2.0);
    for project in &projects {
        let selected = form.project_id == project.id;
        let id = project.id.clone();
        project_list = project_list.child(
            row()
                .key(format!("pick-project-{}", project.id))
                .role("button")
                .label(project.display_title().to_owned())
                .w_full()
                .h(34.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if selected { p.selected } else { p.card })
                .hover(p.selected)
                .hit()
                .on_press(move |s: &mut App| s.select_project(&id))
                .child(dot(if selected { p.success } else { p.text_faint }, 5.0))
                .child(
                    text(project.display_title().to_owned())
                        .font(font(12.5, 550.0))
                        .color(p.text),
                )
                .child(
                    text(project.workspace_root.clone())
                        .font(font(10.5, 400.0).mono())
                        .color(p.text_faint)
                        .grow(1.0)
                        .truncate(),
                ),
        );
    }
    if projects.is_empty() {
        project_list = project_list.child(
            text("No projects yet. Add one with `t3 project add <path>`.")
                .font(font(12.0, 400.0))
                .color(p.text_dim)
                .w_full()
                .wrap(),
        );
    }
    body = body.child(project_list);
    body = body.child(section_title("Model", p));

    let usable: Vec<&t3_contracts::Provider> = app
        .providers
        .iter()
        .filter(|provider| provider.usable())
        .collect();
    let mut models = col().w_full().gap(10.0);
    for provider in &usable {
        let mut group = col().w_full().gap(2.0).child(
            row()
                .w_full()
                .h(26.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .child(
                    text(provider.display_name().to_owned())
                        .font(font(11.5, 650.0).tracking(0.3))
                        .color(p.text_dim)
                        .grow(1.0),
                )
                .child(
                    text(provider.auth.status.clone())
                        .font(font(10.5, 400.0))
                        .color(p.text_faint),
                ),
        );
        for model in provider.runnable_models() {
            let selected = form.model.as_ref().is_some_and(|selection| {
                selection.instance_id == provider.instance_id && selection.model == model.slug
            });
            let instance_id = provider.instance_id.clone();
            let slug = model.slug.clone();
            group = group.child(
                row()
                    .key(format!(
                        "pick-model-{}-{}",
                        provider.instance_id, model.slug
                    ))
                    .role("button")
                    .label(model.display_name().to_owned())
                    .w_full()
                    .h(32.0)
                    .px(10.0)
                    .gap(8.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if selected { p.selected } else { p.card })
                    .hover(p.selected)
                    .hit()
                    .on_press(move |s: &mut App| s.select_model(&instance_id, &slug))
                    .child(dot(if selected { p.success } else { p.text_faint }, 5.0))
                    .child(
                        text(model.display_name().to_owned())
                            .font(font(12.5, 500.0))
                            .color(p.text)
                            .grow(1.0)
                            .truncate(),
                    )
                    .child(
                        text(model.slug.clone())
                            .font(font(10.5, 400.0).mono())
                            .color(p.text_faint),
                    ),
            );
        }
        models = models.child(group);
    }
    if usable.is_empty() {
        models = models.child(
            text(
                "No signed-in providers yet. Sign in from T3 Code, or run `t3 auth` for the \
                 provider you want to use here.",
            )
            .font(font(12.0, 400.0))
            .color(p.text_dim)
            .w_full()
            .wrap(),
        );
    }
    body = body.child(models);

    let prompt = text_input(&form.prompt, font(13.5, 400.0))
        .key("new-thread-prompt")
        .label("First message")
        .placeholder(
            "What should the agent work on?  (Enter to create)",
            p.text_faint,
        )
        .color(p.text)
        .grow(1.0)
        .h(74.0)
        .padding(12.0)
        .radius(10.0)
        .fill(p.composer)
        .border(1.0, p.border)
        .on_edit(|s: &mut App| {
            s.new_thread
                .as_mut()
                .map(|form| &mut form.prompt)
                .expect("a new-thread form")
        })
        .on_submit(|s: &mut App, _| s.create_thread());
    let can_create = !form.submitting
        && !form.prompt.text.trim().is_empty()
        && form.model.is_some()
        && !form.project_id.is_empty();
    let create = el()
        .key("create-thread")
        .role("button")
        .label("Create thread")
        .h(40.0)
        .px(16.0)
        .center()
        .radius(8.0)
        .fill(if can_create { p.primary } else { p.selected })
        .hover(if can_create {
            p.primary.mix(Color::WHITE, 0.1)
        } else {
            p.selected
        })
        .child(
            text(if form.submitting {
                "Creating…"
            } else {
                "Create thread"
            })
            .font(font(12.5, 600.0))
            .color(if can_create {
                p.on_primary
            } else {
                p.text_faint
            }),
        )
        .on_press(|s: &mut App| s.create_thread());

    let error = form
        .error
        .clone()
        .map(|message| {
            text(message)
                .font(font(11.5, 500.0))
                .color(p.danger)
                .w_full()
                .wrap()
        })
        .unwrap_or_else(|| {
            text("Runs in the project folder (no worktree).")
                .font(font(11.0, 400.0))
                .color(p.text_faint)
                .grow(1.0)
        });

    col()
        .key("new-thread")
        .w_full()
        .h_full()
        .min_h(0.0)
        .grow(1.0)
        .child(
            row()
                .w_full()
                .h(56.0)
                .shrink_by(0.0)
                .px(16.0)
                .gap(10.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
                .child(action("‹", p, |s: &mut App| s.cancel_new_thread()))
                .child(
                    text("New thread")
                        .font(font(13.0, 600.0))
                        .color(p.text)
                        .grow(1.0),
                )
                .child(action("Cancel", p, |s: &mut App| s.cancel_new_thread())),
        )
        .child(
            col()
                .key("new-thread-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
        .child(
            col()
                .w_full()
                .shrink_by(0.0)
                .px(18.0)
                .pt(8.0)
                .pb(16.0)
                .gap(8.0)
                .child(row().w_full().child(error))
                .child(
                    row()
                        .w_full()
                        .gap(8.0)
                        .items_end()
                        .child(prompt)
                        .child(create),
                ),
        )
}

fn thread_view(app: &App, p: &Palette) -> El {
    let thread = app.selected_thread().cloned();
    col()
        .key("thread-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .grow(1.0)
        .child(thread_header(app, thread.as_ref(), p))
        .child(timeline(app, p))
        .child(composer(app, p))
}

fn thread_header(_app: &App, thread: Option<&ThreadShell>, p: &Palette) -> El {
    let title = thread
        .map(|thread| thread.display_title().to_owned())
        .unwrap_or_else(|| "Thread".to_owned());
    let status = thread
        .map(|thread| thread.status.clone())
        .unwrap_or_default();
    let busy = thread.map(|thread| thread.is_busy()).unwrap_or(false);
    let branch = thread
        .and_then(|thread| thread.branch.clone())
        .filter(|branch| !branch.is_empty());
    let mut meta = row().gap(8.0).center_y().shrink_by(0.0);
    meta = meta.child(dot(status_color(&status, p), 6.0)).child(
        text(status_label(&status))
            .font(font(11.0, 500.0))
            .color(p.text_dim),
    );
    if let Some(branch) = branch {
        meta = meta.child(
            text(branch)
                .font(font(10.5, 500.0).mono())
                .color(p.text_faint)
                .max_w(180.0)
                .truncate(),
        );
    }
    let mut header = row()
        .w_full()
        .h(56.0)
        .shrink_by(0.0)
        .px(16.0)
        .gap(10.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(action("‹", p, |s: &mut App| s.go_home()))
        .child(
            text(title)
                .font(font(13.0, 600.0))
                .color(p.text)
                .grow(1.0)
                .truncate(),
        )
        .child(meta);
    if busy {
        header = header.child(
            el().role("button")
                .label("Stop the run")
                .h(26.0)
                .px(10.0)
                .center()
                .radius(6.0)
                .fill(Color::TRANSPARENT)
                .border(1.0, p.border)
                .hover(p.hover)
                .child(text("Stop").font(font(11.0, 550.0)).color(p.danger))
                .on_press(|s: &mut App| s.stop_thread()),
        );
    }
    header
}

fn timeline(app: &App, p: &Palette) -> El {
    let mut inner = col().w_full().gap(18.0).padding(24.0);
    if app.loading_thread || (app.projection.is_none() && app.connected()) {
        inner = inner.child(
            col().w_full().h(120.0).center().child(
                text("Loading thread…")
                    .font(font(12.5, 400.0))
                    .color(p.text_faint),
            ),
        );
    } else if let Some(projection) = &app.projection {
        let messages: Vec<&Message> = projection.visible_messages().collect();
        if messages.is_empty() {
            inner = inner.child(empty_thread(app, p));
        } else {
            for message in messages {
                inner = inner.child(message_view(message, p));
            }
        }
    } else {
        inner = inner.child(empty_thread(app, p));
    }
    col()
        .key("timeline")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .shrink()
        .scroll(ScrollSpec { stick_bottom: true })
        .scroll_edge_fade(28.0)
        .child(inner)
}

fn empty_thread(_app: &App, p: &Palette) -> El {
    col()
        .w_full()
        .h(160.0)
        .center()
        .gap(6.0)
        .child(
            text("No messages yet")
                .font(font(14.0, 600.0))
                .color(p.text),
        )
        .child(
            text("Send the first prompt below.")
                .font(font(12.0, 400.0))
                .color(p.text_dim),
        )
}

fn message_view(message: &Message, p: &Palette) -> El {
    if message.is_user() {
        col()
            .key(format!("message-{}", message.id))
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text("You")
                            .font(font(11.0, 650.0).tracking(0.3))
                            .color(p.text_faint),
                    )
                    .child(
                        text(relative_time(&message.created_at))
                            .font(font(10.5, 400.0))
                            .color(p.text_faint),
                    ),
            )
            .child(
                col()
                    .w_full()
                    .max_w(760.0)
                    .padding(14.0)
                    .radius(10.0)
                    .fill(p.card)
                    .border(1.0, p.border)
                    .child(
                        text(message.text.clone())
                            .font(body_font())
                            .color(p.text)
                            .w_full()
                            .wrap(),
                    ),
            )
    } else if message.is_assistant() {
        let text_block = if message.text.trim().is_empty() {
            text("Thinking…")
                .font(body_font())
                .color(p.text_faint)
                .w_full()
                .wrap()
        } else {
            markdown_message(&message.text, message.streaming, p)
        };
        col()
            .key(format!("message-{}", message.id))
            .w_full()
            .gap(6.0)
            .child(
                row()
                    .w_full()
                    .gap(8.0)
                    .center_y()
                    .child(
                        text("T3")
                            .font(font(11.0, 650.0).tracking(0.3))
                            .color(p.success),
                    )
                    .child(
                        text(relative_time(&message.created_at))
                            .font(font(10.5, 400.0))
                            .color(p.text_faint),
                    )
                    .child(if message.streaming {
                        dot(p.success, 5.0)
                    } else {
                        el().size(0.0, 0.0)
                    }),
            )
            .child(text_block)
    } else {
        col()
            .key(format!("message-{}", message.id))
            .w_full()
            .items_end()
            .child(
                text(message.text.clone())
                    .font(font(11.5, 400.0))
                    .color(p.text_faint)
                    .max_w(560.0)
                    .wrap(),
            )
    }
}

fn composer(app: &App, p: &Palette) -> El {
    let connected = app.connected();
    let empty = app.composer.text.trim().is_empty();
    let enabled = connected && !empty;
    let input = text_input(&app.composer, font(13.5, 400.0))
        .key("composer")
        .label("Message T3 Code")
        .placeholder(
            if connected {
                "Message T3 Code…  (Enter to send, Shift+Enter for a newline)"
            } else {
                "Reconnecting…"
            },
            p.text_faint,
        )
        .color(p.text)
        .grow(1.0)
        .h(58.0)
        .padding(12.0)
        .radius(10.0)
        .fill(p.composer)
        .border(1.0, p.border)
        .disabled(!connected)
        .on_edit(|s: &mut App| &mut s.composer)
        .on_submit(|s: &mut App, _| s.send_message());
    let send = el()
        .key("send")
        .role("button")
        .label("Send message")
        .size(38.0, 38.0)
        .center()
        .radius(19.0)
        .fill(if enabled { p.primary } else { p.selected })
        .hover(if enabled {
            p.primary.mix(Color::WHITE, 0.1)
        } else {
            p.selected
        })
        .child(text("↑").font(font(17.0, 600.0)).color(if enabled {
            p.on_primary
        } else {
            p.text_faint
        }))
        .on_press(|s: &mut App| s.send_message());

    let detail = if let Some(notice) = &app.notice {
        text(notice.clone())
            .font(font(11.0, 500.0))
            .color(p.danger)
            .grow(1.0)
            .truncate()
    } else if let Some(pending) = &app.pending_send {
        text(format!("Sending · {}", one_line(pending, 60)))
            .font(font(11.0, 400.0))
            .color(p.text_faint)
            .grow(1.0)
            .truncate()
    } else {
        text(if connected {
            "Enter to send · Shift+Enter for a newline"
        } else {
            "Waiting for the server"
        })
        .font(font(11.0, 400.0))
        .color(p.text_faint)
        .grow(1.0)
    };

    col()
        .w_full()
        .shrink_by(0.0)
        .px(18.0)
        .pt(8.0)
        .pb(16.0)
        .gap(8.0)
        .child(row().w_full().gap(8.0).items_end().child(input).child(send))
        .child(row().w_full().gap(8.0).child(detail))
}

fn markdown_message(source: &str, streaming: bool, p: &Palette) -> El {
    let kit = Kit::neutral(!p.dark);
    let style = MarkdownStyle::neutral(!p.dark)
        .text(p.text)
        .muted(p.text_dim)
        .link(p.text)
        .inline_code_bg(p.selected)
        .inline_code_text(p.text)
        .code_block(p.bg, p.border)
        .code_block_text(p.text)
        .quote(p.border, 2.0, 12.0, p.text_dim)
        .rule(p.border)
        .body_font(body_font())
        .heading_font(1, font(20.0, 650.0))
        .heading_font(2, font(17.0, 650.0))
        .heading_font(3, font(15.0, 600.0));
    Markdown::new(source.to_owned())
        .style(style)
        .streaming(streaming)
        .build(&kit)
        .w_full()
}

fn one_line(text: &str, max: usize) -> String {
    let flat = text.replace('\n', " ");
    if flat.chars().count() <= max {
        flat
    } else {
        let mut cut: String = flat.chars().take(max).collect();
        cut.push('…');
        cut
    }
}
