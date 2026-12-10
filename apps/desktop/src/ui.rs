//! The Rune surface: connect card, sidebar, home, thread timeline, and composer.

use rune::{Color, Cx, El, GrowthSpec, ScrollSpec, TextStyle, Tx, col, el, row, text, text_input};
use rune_kit::{Kit, Markdown, MarkdownStyle};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use t3_contracts::{Message, PlanStep, ProjectShell, ThreadProjection, ThreadShell, TurnItem};

use crate::app::{
    AddProjectForm, App, NewThreadForm, connection_label, relative_time, server_label,
};
use crate::icons;
use crate::model_picker::{
    option_popup as model_option_popup, trigger as model_trigger, view as model_picker,
};
use crate::theme::{Palette, palette, status_color};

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
    let root = if app.show_connect || app.shell.is_none() {
        root.child(connect_screen(app, &p))
    } else {
        root.child(main_layout(app, &p))
    };
    let root = if app.thread_menu {
        root.child(thread_menu(app, &p))
    } else {
        root
    };
    let root = if app.palette_open {
        root.child(command_palette(app, &p))
    } else {
        root
    };
    if app.model_picker.is_some() {
        root.child(
            el().key("model-dismiss")
                .absolute(0.0, 0.0)
                .w_full()
                .h_full()
                .on_press(|s: &mut App| s.model_picker = None),
        )
        .child(model_picker(app, &p))
        .child(model_option_popup(app, &p))
    } else {
        root
    }
}

fn command_palette(app: &App, p: &Palette) -> El {
    let items = app.palette_items();
    let selected = app.palette_selected.min(items.len().saturating_sub(1));
    let input = text_input(&app.palette_query, font(14.0, 400.0))
        .key("palette-input")
        .label("Command palette")
        .placeholder("Search commands, threads, projects…", p.text_faint)
        .color(p.text)
        .w_full()
        .h(50.0)
        .padding(14.0)
        .single_line()
        .autofocus()
        .on_edit(|s: &mut App| &mut s.palette_query)
        .on_input_change(|s: &mut App, _| s.palette_selected = 0)
        .on_submit(|s: &mut App, _| s.run_palette_selection());
    let mut rows = col().w_full().gap(1.0).px(8.0).py(6.0);
    if items.is_empty() {
        rows = rows.child(
            text("No matches")
                .font(font(12.0, 400.0))
                .color(p.text_faint)
                .px(10.0)
                .py(12.0),
        );
    }
    for (index, item) in items.iter().enumerate() {
        let is_selected = index == selected;
        let action = item.action.clone();
        rows = rows.child(
            row()
                .key(format!("palette-{index}"))
                .role("button")
                .label(item.title.clone())
                .w_full()
                .h(34.0)
                .px(10.0)
                .gap(8.0)
                .center_y()
                .radius(6.0)
                .fill(if is_selected {
                    p.selected
                } else {
                    Color::TRANSPARENT
                })
                .hover(p.hover)
                .hit()
                .on_press(move |s: &mut App| s.run_palette_action(action.clone()))
                .child(dot(if is_selected { p.success } else { p.text_faint }, 5.0))
                .child(
                    text(item.title.clone())
                        .font(font(12.5, 500.0))
                        .color(p.text)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    text(format!("{} · {}", item.section, item.hint))
                        .font(font(10.0, 400.0))
                        .color(p.text_faint)
                        .max_w(280.0)
                        .truncate(),
                ),
        );
    }
    col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .items_center()
        .pt(90.0)
        .fill(Color::BLACK.alpha(0.45))
        .on_press(|_s: &mut App| {})
        .child(
            col()
                .w(640.0)
                .radius(12.0)
                .fill(p.card)
                .border(1.0, p.border)
                .shadow(0.0, 28.0, Color::BLACK.alpha(0.45))
                .child(input)
                .child(divider(p))
                .child(
                    col()
                        .key("palette-scroll")
                        .w_full()
                        .max_h(360.0)
                        .scroll(ScrollSpec {
                            stick_bottom: false,
                        })
                        .child(rows),
                )
                .child(divider(p))
                .child(
                    row()
                        .w_full()
                        .h(32.0)
                        .px(14.0)
                        .center_y()
                        .child(
                            text("↑↓ navigate · Enter run · Esc close")
                                .font(font(10.0, 400.0))
                                .color(p.text_faint)
                                .grow(1.0),
                        )
                        .child(
                            text(format!(
                                "{} result{}",
                                items.len(),
                                if items.len() == 1 { "" } else { "s" }
                            ))
                            .font(font(10.0, 400.0))
                            .color(p.text_faint),
                        ),
                ),
        )
}

pub(crate) fn font(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).family(rune::Family::Named(
        "-apple-system, BlinkMacSystemFont, Inter Variable, Segoe UI, system-ui, sans-serif",
    ))
}

fn body_font() -> TextStyle {
    font(14.0, 400.0).lh(22.0)
}

fn dot(color: Color, size: f32) -> El {
    el().size(size, size)
        .radius(size / 2.0)
        .fill(color)
        .shrink_by(0.0)
}

pub(crate) fn divider(p: &Palette) -> El {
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
                    .child(text("Rune Client").font(font(22.0, 650.0)).color(p.text))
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
    content = content.child(if let Some(form) = &app.add_project {
        add_project_view(app, form, p)
    } else if let Some(form) = &app.new_thread {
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
                .child(project_header(app, &project, threads.len(), p))
                .children(
                    threads
                        .iter()
                        .filter(|_| !app.collapsed_projects.contains(&project.id))
                        .map(|thread| thread_row(app, thread, p)),
                )
                .child(el().key(format!("project-gap-{}", project.id)).h(10.0));
        }
    }
    let header = row()
        .w_full()
        .h(52.0)
        .shrink_by(0.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
        .child(dot(status_color_of(app, p), 7.0))
        .child(text("Rune Client").font(font(13.0, 650.0)).color(p.text))
        .child(el().grow(1.0))
        .child(action("⌘K", p, |s: &mut App| s.open_palette()))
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
                    text(if app.demo_mode {
                        "Demo data".to_owned()
                    } else {
                        connection_label(&app.status)
                    })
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
        .w(256.0)
        .h_full()
        .shrink_by(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .child(header)
        .child(
            row()
                .w_full()
                .shrink_by(0.0)
                .px(8.0)
                .pt(8.0)
                .gap(4.0)
                .center_y()
                .child(
                    row()
                        .grow(1.0)
                        .h(32.0)
                        .px(8.0)
                        .gap(8.0)
                        .center_y()
                        .radius(6.0)
                        .hover(p.hover)
                        .child(rune::icon(&icons::SEARCH, 16.0).color(p.text_dim))
                        .child(
                            text_input(&app.search, font(14.0, 500.0))
                                .key("thread-search")
                                .label("Search threads")
                                .placeholder("Search", p.text_dim)
                                .color(p.text)
                                .grow(1.0)
                                .h(32.0)
                                .single_line()
                                .on_edit(|s: &mut App| &mut s.search)
                                .on_input_change(|s: &mut App, _| s.search_changed()),
                        ),
                )
                .child(
                    el().key("new-thread")
                        .role("button")
                        .label("New thread")
                        .size(32.0, 32.0)
                        .center()
                        .radius(6.0)
                        .hover(p.hover)
                        .child(rune::icon(&icons::SQUARE_PEN, 16.0).color(p.text_dim))
                        .on_press(|s: &mut App| s.start_new_thread()),
                ),
        )
        .child(
            row().w_full().shrink_by(0.0).px(8.0).pt(4.0).child(
                el().key("add-project")
                    .role("button")
                    .label("Add project")
                    .w_full()
                    .h(26.0)
                    .center()
                    .radius(6.0)
                    .hover(p.hover)
                    .child(
                        text("+  Add project")
                            .font(font(11.0, 500.0))
                            .color(p.text_dim),
                    )
                    .on_press(|s: &mut App| s.start_add_project()),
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
                .child(if app.search.text.trim().is_empty() {
                    list
                } else {
                    search_list(app, p)
                }),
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

fn search_list(app: &App, p: &Palette) -> El {
    let mut list = col().w_full().gap(2.0).px(8.0).py(8.0);
    let query = app.search.text.trim().to_owned();
    let header = row()
        .w_full()
        .h(26.0)
        .px(8.0)
        .center_y()
        .child(
            text(if app.searching {
                "Searching…".to_owned()
            } else {
                format!(
                    "{} result{}",
                    app.search_results.len(),
                    if app.search_results.len() == 1 {
                        ""
                    } else {
                        "s"
                    }
                )
            })
            .font(font(10.5, 600.0).tracking(0.4))
            .color(p.text_faint)
            .grow(1.0),
        )
        .child(action("Clear", p, |s: &mut App| s.clear_search()));
    list = list.child(header);
    if app.search_results.is_empty() {
        if !query.is_empty() && !app.searching {
            list = list.child(
                text("No matching threads.")
                    .font(font(11.5, 400.0))
                    .color(p.text_dim)
                    .px(8.0)
                    .py(6.0),
            );
        }
        return list;
    }
    let shell = app.shell.as_ref();
    for result in &app.search_results {
        let title = shell
            .and_then(|shell| shell.thread(&result.thread_id))
            .map(|thread| thread.display_title().to_owned())
            .unwrap_or_else(|| "Thread".to_owned());
        let project = shell
            .and_then(|shell| shell.project(&result.project_id))
            .map(|project| project.display_title().to_owned())
            .unwrap_or_default();
        let snippet = result.snippet.replace('\n', " ");
        let thread_id = result.thread_id.clone();
        let source = result.source.clone();
        list = list.child(
            col()
                .key(format!("search-{}", result.thread_id))
                .role("button")
                .label(title.clone())
                .w_full()
                .gap(2.0)
                .padding(8.0)
                .radius(6.0)
                .fill(p.card)
                .hover(p.selected)
                .hit()
                .on_press(move |s: &mut App| {
                    s.clear_search();
                    s.open_thread(&thread_id);
                })
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .center_y()
                        .child(
                            text(title)
                                .font(font(12.0, 550.0))
                                .color(p.text)
                                .grow(1.0)
                                .truncate(),
                        )
                        .child(text(source).font(font(9.5, 500.0)).color(p.text_faint)),
                )
                .child(
                    text(format!("{project} · {snippet}"))
                        .font(font(10.5, 400.0))
                        .color(p.text_dim)
                        .w_full()
                        .truncate(),
                ),
        );
    }
    list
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
        if project.archived_at.is_none() {
            groups.push((project, threads));
        }
    }
    groups
}

fn project_header(app: &App, project: &ProjectShell, count: usize, p: &Palette) -> El {
    let id = project.id.clone();
    let toggle_id = id.clone();
    let collapsed = app.collapsed_projects.contains(&id);
    row()
        .key(format!("project-header-{}", project.id))
        .w_full()
        .h(32.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .child(
            el().role("button")
                .label(format!(
                    "{} {}",
                    if collapsed { "Expand" } else { "Collapse" },
                    project.display_title()
                ))
                .size(16.0, 24.0)
                .center()
                .child(
                    rune::icon(
                        if collapsed {
                            &icons::CHEVRON_RIGHT
                        } else {
                            &icons::CHEVRON_DOWN
                        },
                        14.0,
                    )
                    .color(p.text_faint),
                )
                .on_press(move |s: &mut App| {
                    if !s.collapsed_projects.remove(&toggle_id) {
                        s.collapsed_projects.insert(toggle_id.clone());
                    }
                }),
        )
        .child(rune::icon(&icons::FOLDER, 14.0).color(p.text_faint))
        .child(
            text(project.display_title().to_owned())
                .font(font(14.0, 500.0))
                .color(p.text_faint)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(count.to_string())
                .font(font(10.5, 500.0))
                .color(p.text_faint),
        )
        .child(
            el().role("button")
                .label(format!("New thread in {}", project.display_title()))
                .size(20.0, 20.0)
                .center()
                .radius(4.0)
                .hover(p.hover)
                .child(rune::icon(&icons::PLUS, 14.0).color(p.text_faint))
                .on_press(move |s: &mut App| s.start_new_thread_in(&id)),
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
        .h(36.0)
        .px(10.0)
        .gap(10.0)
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
                .font(font(14.0, 400.0))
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
            .child(text("Rune Client").font(font(28.0, 680.0)).color(p.text))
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
    let id = project.id.clone();
    row()
        .key(format!("project-{}", project.id))
        .role("button")
        .label(project.display_title().to_owned())
        .w_full()
        .h(40.0)
        .px(12.0)
        .gap(10.0)
        .center_y()
        .radius(8.0)
        .fill(p.card)
        .hover(p.selected)
        .hit()
        .on_press(move |s: &mut App| s.start_new_thread_in(&id))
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

fn add_project_view(_app: &App, form: &AddProjectForm, p: &Palette) -> El {
    let path = text_input(&form.path, font(13.0, 400.0))
        .key("add-project-path")
        .label("Folder path")
        .placeholder("/home/you/code/project", p.text_faint)
        .color(p.text)
        .w_full()
        .h(40.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .on_edit(|s: &mut App| {
            s.add_project
                .as_mut()
                .map(|form| &mut form.path)
                .expect("an add-project form")
        })
        .on_submit(|s: &mut App, _| s.create_project());
    let title = text_input(&form.title, font(13.0, 400.0))
        .key("add-project-title")
        .label("Title (optional)")
        .placeholder("Defaults to the folder name", p.text_faint)
        .color(p.text)
        .w_full()
        .h(40.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .on_edit(|s: &mut App| {
            s.add_project
                .as_mut()
                .map(|form| &mut form.title)
                .expect("an add-project form")
        })
        .on_submit(|s: &mut App, _| s.create_project());
    let can_add = !form.submitting && !form.path.text.trim().is_empty();
    let add = el()
        .key("add-project-submit")
        .role("button")
        .label("Add project")
        .h(40.0)
        .px(16.0)
        .center()
        .radius(8.0)
        .fill(if can_add { p.primary } else { p.selected })
        .child(
            text(if form.submitting {
                "Adding…"
            } else {
                "Add project"
            })
            .font(font(12.5, 600.0))
            .color(if can_add { p.on_primary } else { p.text_faint }),
        )
        .on_press(|s: &mut App| s.create_project());

    let mut body = col().w_full().gap(16.0).padding(24.0);
    body = body
        .child(section_title("Folder", p))
        .child(path)
        .child(
            text("The folder must already exist on the server's machine.")
                .font(font(10.5, 400.0))
                .color(p.text_faint),
        )
        .child(section_title("Title", p))
        .child(title);
    if let Some(error) = &form.error {
        body = body.child(
            text(error.clone())
                .font(font(11.5, 500.0))
                .color(p.danger)
                .w_full()
                .wrap(),
        );
    }

    col()
        .key("add-project")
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
                .child(action("‹", p, |s: &mut App| s.cancel_add_project()))
                .child(
                    text("Add project")
                        .font(font(13.0, 600.0))
                        .color(p.text)
                        .grow(1.0),
                )
                .child(action("Cancel", p, |s: &mut App| s.cancel_add_project())),
        )
        .child(
            col()
                .key("add-project-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(body),
        )
        .child(
            row()
                .w_full()
                .shrink_by(0.0)
                .px(18.0)
                .pb(16.0)
                .justify_end()
                .child(add),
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

    body = body.child(model_trigger(app, p));

    body = body.child(section_title("Permissions", p));
    let mut modes = row().w_full().gap(6.0);
    for (mode, label, hint) in [
        ("full-access", "Full access", "Runs tools without asking."),
        (
            "auto",
            "Auto",
            "Lets the provider decide what needs asking.",
        ),
        (
            "auto-accept-edits",
            "Accept edits",
            "Accepts file edits; asks before commands.",
        ),
        (
            "approval-required",
            "Ask first",
            "Asks before commands and file changes.",
        ),
    ] {
        let selected = form.runtime_mode == mode;
        let chosen = mode.to_owned();
        modes = modes.child(
            el().role("button")
                .label(label.to_owned())
                .h(32.0)
                .px(12.0)
                .center()
                .radius(6.0)
                .fill(if selected { p.selected } else { p.card })
                .border(1.0, if selected { p.text_faint } else { p.border })
                .hover(p.selected)
                .child(
                    text(label.to_owned())
                        .font(font(11.5, 550.0))
                        .color(if selected { p.text } else { p.text_dim }),
                )
                .on_press(move |s: &mut App| s.select_runtime_mode(&chosen)),
        );
        let _ = hint;
    }
    body = body.child(modes);
    let hint = match form.runtime_mode.as_str() {
        "full-access" => "Runs tools without asking.",
        "auto" => "Lets the provider decide what needs asking.",
        "auto-accept-edits" => "Accepts file edits; asks before commands.",
        _ => "Asks before commands and file changes.",
    };
    body = body.child(
        text(hint.to_owned())
            .font(font(10.5, 400.0))
            .color(p.text_faint),
    );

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
    let main = col()
        .key("thread-view")
        .w_full()
        .h_full()
        .min_h(0.0)
        .grow(1.0)
        .shrink()
        .child(thread_header(app, thread.as_ref(), p))
        .child(timeline(app, p))
        .child(composer(app, p));
    if app.diff_open {
        row()
            .w_full()
            .h_full()
            .child(main)
            .child(diff_panel(app, p))
    } else {
        main
    }
}

fn diff_panel(app: &App, p: &Palette) -> El {
    let mut list = col().w_full().gap(2.0).px(10.0).py(10.0);
    if app.diff_loading {
        list = list.child(
            text("Loading changes…")
                .font(font(11.5, 400.0))
                .color(p.text_faint),
        );
    } else if let Some(error) = &app.diff_error {
        list = list.child(
            text(error.clone())
                .font(font(11.0, 400.0))
                .color(p.danger)
                .w_full()
                .wrap(),
        );
    } else if let Some(diff) = &app.diff {
        if diff.is_empty() {
            list = list.child(
                text("No changes in this thread yet.")
                    .font(font(11.5, 400.0))
                    .color(p.text_faint)
                    .w_full()
                    .wrap(),
            );
        } else {
            for (repository, patch) in diff.patches() {
                if !repository.is_empty() {
                    list = list.child(
                        text(repository.to_uppercase())
                            .font(font(10.0, 650.0).tracking(0.5))
                            .color(p.text_faint)
                            .pt(6.0),
                    );
                }
                for file in t3_contracts::parse_diff(patch) {
                    list = list.child(diff_file_header(&file, p));
                    let total = file.lines.len();
                    for line in file.lines.iter().take(300) {
                        list = list.child(diff_line(line, p));
                    }
                    if total > 300 {
                        list = list.child(
                            text(format!("… {} more lines", total - 300))
                                .font(font(10.0, 400.0))
                                .color(p.text_faint)
                                .px(10.0)
                                .py(4.0),
                        );
                    }
                }
            }
        }
    } else {
        list = list.child(
            text("Open again to load changes.")
                .font(font(11.5, 400.0))
                .color(p.text_faint),
        );
    }
    col()
        .key("diff-panel")
        .w_frac(0.45)
        .max_w(500.0)
        .h_full()
        .shrink_by(0.0)
        .fill(p.sidebar)
        .border_sides([0.0, 1.0, 0.0, 0.0], p.border)
        .child(
            row()
                .w_full()
                .h(56.0)
                .shrink_by(0.0)
                .px(14.0)
                .gap(8.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
                .child(
                    text("Changes")
                        .font(font(13.0, 600.0))
                        .color(p.text)
                        .grow(1.0),
                )
                .child(action("Refresh", p, |s: &mut App| s.refresh_diff()))
                .child(action("Close", p, |s: &mut App| s.diff_open = false)),
        )
        .child(
            col()
                .key("diff-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .scroll_edge_fade(16.0)
                .child(list),
        )
}

fn diff_file_header(file: &t3_contracts::DiffFile, p: &Palette) -> El {
    let path = if file.path.is_empty() {
        "(diff)".to_owned()
    } else {
        file.path.clone()
    };
    row()
        .w_full()
        .h(30.0)
        .px(4.0)
        .gap(8.0)
        .center_y()
        .child(
            text(path)
                .font(font(11.0, 550.0).mono())
                .color(p.text)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(format!("+{}", file.additions))
                .font(font(10.0, 500.0).mono())
                .color(p.success),
        )
        .child(
            text(format!("-{}", file.deletions))
                .font(font(10.0, 500.0).mono())
                .color(p.danger),
        )
}

fn diff_line(line: &t3_contracts::DiffLine, p: &Palette) -> El {
    use t3_contracts::DiffLineKind;
    let (fg, bg) = match line.kind {
        DiffLineKind::Addition => (p.success, p.success.alpha(0.06)),
        DiffLineKind::Deletion => (p.danger, p.danger.alpha(0.06)),
        DiffLineKind::Hunk => (p.text_dim, p.selected),
        DiffLineKind::Header | DiffLineKind::Meta => (p.text_faint, Color::TRANSPARENT),
        DiffLineKind::Context => (p.text_dim, Color::TRANSPARENT),
    };
    row().w_full().px(6.0).py(1.0).fill(bg).child(
        text(line.text.clone())
            .font(font(10.0, 400.0).mono())
            .color(fg)
            .w_full()
            .truncate(),
    )
}

fn thread_header(app: &App, thread: Option<&ThreadShell>, p: &Palette) -> El {
    let title = thread
        .map(|thread| thread.display_title().to_owned())
        .unwrap_or_else(|| "Thread".to_owned());
    let project = thread.and_then(|thread| app.shell.as_ref()?.project(&thread.project_id));
    let mut breadcrumb = row()
        .key("thread-breadcrumb")
        .grow(1.0)
        .shrink()
        .gap(12.0)
        .center_y();
    if let Some(project) = project {
        let project_id = project.id.clone();
        breadcrumb = breadcrumb
            .child(
                action(project.display_title(), p, move |s: &mut App| {
                    s.start_new_thread_in(&project_id);
                })
                .key("thread-project")
                .max_w(180.0),
            )
            .child(text("/").font(font(14.0, 400.0)).color(p.text_faint));
    }
    breadcrumb = breadcrumb.child(
        row()
            .key("thread-title")
            .role("button")
            .label(format!("Thread actions for {title}"))
            .grow(1.0)
            .shrink()
            .center_y()
            .gap(4.0)
            .on_press(|s: &mut App| s.thread_menu = true)
            .child(text(title).font(font(14.0, 500.0)).color(p.text).truncate())
            .child(rune::icon(&icons::CHEVRON_DOWN, 14.0).color(p.text_faint)),
    );
    row()
        .w_full()
        .h(52.0)
        .shrink_by(0.0)
        .px(12.0)
        .gap(12.0)
        .center_y()
        .child(breadcrumb)
        .child(
            action(
                if app.diff_open {
                    "Hide changes"
                } else {
                    "Changes"
                },
                p,
                |s: &mut App| s.toggle_diff(),
            )
            .key("toggle-diff"),
        )
        .child(
            el().key("thread-menu")
                .role("button")
                .label("Thread actions")
                .size(28.0, 28.0)
                .center()
                .radius(6.0)
                .hover(p.hover)
                .child(rune::icon(&icons::ELLIPSIS, 16.0).color(p.text_dim))
                .on_press(|s: &mut App| s.thread_menu = true),
        )
}

fn thread_menu(app: &App, p: &Palette) -> El {
    let thread = app.selected_thread().cloned();
    let title = thread
        .as_ref()
        .map(|thread| thread.display_title().to_owned())
        .unwrap_or_else(|| "Thread".to_owned());
    let pinned = thread
        .as_ref()
        .is_some_and(|thread| thread.pinned_at.is_some());
    let id = thread
        .as_ref()
        .map(|thread| thread.id.clone())
        .unwrap_or_default();
    let mut card = col()
        .w(340.0)
        .padding(16.0)
        .gap(6.0)
        .radius(12.0)
        .fill(p.card)
        .border(1.0, p.border)
        .shadow(0.0, 24.0, Color::BLACK.alpha(0.35))
        .child(
            text("Thread actions")
                .font(font(11.0, 650.0).tracking(0.4))
                .color(p.text_faint),
        )
        .child(
            text(title)
                .font(font(13.0, 600.0))
                .color(p.text)
                .w_full()
                .truncate(),
        )
        .child(el().h(5.0));
    card = card
        .child(menu_row(
            if pinned { "Unpin thread" } else { "Pin thread" },
            p,
            |s: &mut App| s.toggle_pin(),
        ))
        .child(menu_row("Archive thread", p, |s: &mut App| {
            s.toggle_archive()
        }));
    if !id.is_empty() {
        let copied = id.clone();
        card = card.child(
            menu_row("Copy thread ID", p, move |_s: &mut App| {}).on_press(
                move |s: &mut App, tx: &mut Tx| {
                    tx.copy(copied.clone());
                    s.thread_menu = false;
                },
            ),
        );
    }
    card = card.child(menu_row("Cancel", p, |s: &mut App| s.close_thread_menu()));
    col()
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .fill(Color::BLACK.alpha(0.5))
        .on_press(|s: &mut App| s.thread_menu = false)
        .child(card)
}

fn menu_row(label: &str, p: &Palette, on_press: impl Fn(&mut App) + 'static) -> El {
    el().role("button")
        .label(label.to_owned())
        .w_full()
        .h(34.0)
        .px(10.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .child(text(label.to_owned()).font(font(12.5, 500.0)).color(p.text))
        .on_press(on_press)
}

fn timeline(app: &App, p: &Palette) -> El {
    let mut inner = col().w_full().max_w(736.0).gap(18.0).py(24.0);
    if app.loading_thread || (app.projection.is_none() && app.connected()) {
        inner = inner.child(
            col().w_full().h(120.0).center().child(
                text("Loading thread…")
                    .font(font(12.5, 400.0))
                    .color(p.text_faint),
            ),
        );
    } else if let Some(projection) = &app.projection {
        let rows = timeline_rows(projection);
        if rows.is_empty() {
            inner = inner.child(empty_thread(app, p));
        } else {
            let keys = Rc::new(rows);
            let rows = Rc::clone(&keys);
            let palette = *p;
            inner = inner
                .key(format!("timeline-rows-{}", projection.thread.id))
                .growth(GrowthSpec::default())
                .virtual_rows(
                    keys.len(),
                    94.0,
                    move |_: &App, index| keys[index].0.clone().into(),
                    move |app: &App, index| {
                        app.projection.as_ref().map_or_else(el, |projection| {
                            rows[index].1.view(app, projection, &palette)
                        })
                    },
                );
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
        .child(col().w_full().px(12.0).items_center().child(inner))
}

enum TimelineRow {
    Message(usize),
    ItemMessage(usize),
    Item(usize),
}

impl TimelineRow {
    fn view(&self, app: &App, projection: &ThreadProjection, p: &Palette) -> El {
        match *self {
            Self::Message(index) => message_view(&projection.messages[index], p),
            Self::ItemMessage(index) => {
                let item = &projection.turn_items[index];
                item_body(item, item.text.as_deref().unwrap_or_default(), p)
            }
            Self::Item(index) => turn_item_view(app, &projection.turn_items[index], p),
        }
    }
}

fn timeline_rows(projection: &ThreadProjection) -> Vec<(String, TimelineRow)> {
    let mut by_id = HashMap::with_capacity(projection.messages.len());
    for (index, message) in projection.messages.iter().enumerate() {
        by_id.entry(message.id.as_str()).or_insert(index);
    }
    let mut used = HashSet::new();
    let mut items: Vec<_> = projection.turn_items.iter().enumerate().collect();
    items.sort_by_key(|(_, item)| item.ordinal);
    let mut rows = Vec::with_capacity(items.len());
    for (index, item) in items {
        let row = match item.kind.as_str() {
            "user_message" | "assistant_message" => {
                if let Some(&message_index) =
                    item.message_id.as_deref().and_then(|id| by_id.get(id))
                {
                    used.insert(projection.messages[message_index].id.as_str());
                    TimelineRow::Message(message_index)
                } else if item
                    .text
                    .as_deref()
                    .is_some_and(|text| !text.trim().is_empty())
                {
                    TimelineRow::ItemMessage(index)
                } else {
                    continue;
                }
            }
            "checkpoint" => continue,
            "approval_request" | "user_input_request"
                if matches!(
                    item.status.as_str(),
                    "completed" | "cancelled" | "failed" | "interrupted"
                ) =>
            {
                continue;
            }
            _ => TimelineRow::Item(index),
        };
        rows.push((format!("turn-item-{}", item.id), row));
    }
    for (index, message) in projection.messages.iter().enumerate() {
        if !used.contains(message.id.as_str())
            && !(message.streaming && message.text.trim().is_empty())
        {
            rows.push((
                format!("unlinked-message-{}", message.id),
                TimelineRow::Message(index),
            ));
        }
    }
    rows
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
            .label("You")
            .w_full()
            .items_end()
            .child(
                col().w_frac(0.8).items_end().child(
                    col().padding(12.0).radius(16.0).fill(p.message).child(
                        text(message.text.clone())
                            .font(body_font())
                            .color(p.text)
                            .wrap(),
                    ),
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
            .label("Assistant")
            .w_full()
            .px(4.0)
            .py(2.0)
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

fn turn_item_view(app: &App, item: &TurnItem, p: &Palette) -> El {
    let expanded = app.expanded.contains(&item.id);
    match item.kind.as_str() {
        "reasoning" => reasoning_item(item, expanded, p),
        "command_execution" => command_item(app, item, expanded, p),
        "file_search" => search_item(item, "Searched files", expanded, p),
        "web_search" => search_item(item, "Web search", expanded, p),
        "dynamic_tool" => tool_item(item, expanded, p),
        "file_change" => file_change_item(item, p),
        "error" => error_item(item, p),
        "system_notice" | "notification" | "compaction" | "handoff" | "fork" | "thread_created" => {
            notice_item(item, p)
        }
        "todo_list" => todo_item(item, p),
        "proposed_plan" => plan_item(item, expanded, p),
        "approval_request" => approval_item(item, p),
        "user_input_request" => question_item(app, item, p),
        "subagent" => subagent_item(item, p),
        _ => generic_item(item, expanded, p),
    }
}

fn activity_header(item: &TurnItem, title: &str, meta: &str, expanded: bool, p: &Palette) -> El {
    let id = item.id.clone();
    let color = if item.is_failure() {
        p.danger
    } else if item.is_running() {
        p.warning
    } else {
        p.text_faint
    };
    row()
        .key(format!("activity-{}", item.id))
        .role("button")
        .label(title.to_owned())
        .w_full()
        .h(26.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .hit()
        .on_press(move |s: &mut App| s.toggle_expanded(&id))
        .child(dot(color, 5.0))
        .child(
            text(title.to_owned())
                .font(font(11.5, 600.0))
                .color(if item.is_failure() {
                    p.danger
                } else {
                    p.text_dim
                })
                .truncate(),
        )
        .child(el().grow(1.0))
        .child(
            text(meta.to_owned())
                .font(font(10.5, 400.0))
                .color(p.text_faint)
                .truncate(),
        )
        .child(
            text(if expanded { "⌄" } else { "›" })
                .font(font(11.0, 500.0))
                .color(p.text_faint),
        )
}

fn body_block(body: String, mono: bool, p: &Palette) -> El {
    let mut style = TextStyle::new(11.5, 400.0).lh(18.0);
    if mono {
        style = style.mono();
    }
    col()
        .w_full()
        .padding(10.0)
        .radius(8.0)
        .fill(p.bg)
        .border(1.0, p.border)
        .child(text(body).font(style).color(p.text_dim).w_full().wrap())
}

fn reasoning_item(item: &TurnItem, expanded: bool, p: &Palette) -> El {
    let show = expanded || item.streaming;
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(
            item,
            &item.display_title(),
            if item.streaming { "thinking…" } else { "" },
            show,
            p,
        ));
    if show {
        if let Some(body) = item.text.as_ref().filter(|text| !text.trim().is_empty()) {
            col = col.child(body_block(body.clone(), false, p));
        }
    }
    col
}

fn command_item(app: &App, item: &TurnItem, expanded: bool, p: &Palette) -> El {
    let _ = app;
    let command = item
        .input
        .as_ref()
        .and_then(t3_contracts::value_text)
        .unwrap_or_default();
    let title = if command.trim().is_empty() {
        item.display_title()
    } else {
        first_line(&command, 96)
    };
    let meta = match item.exit_code {
        Some(0) => "done".to_owned(),
        Some(code) => format!("exit {code}"),
        None => item.status.clone(),
    };
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(item, &title, &meta, expanded, p));
    if expanded && !command.trim().is_empty() {
        col = col.child(body_block(format!("$ {command}"), true, p));
    }
    if let Some(output) = item.output_text() {
        if !output.trim().is_empty() {
            let show = expanded || item.is_failure();
            if show {
                col = col.child(body_block(clip_lines(&output, 60), true, p));
            } else {
                col = col.child(
                    el().w_full().px(22.0).child(
                        text(format!("Output · {} lines", output.lines().count()))
                            .font(font(10.5, 400.0))
                            .color(p.text_faint),
                    ),
                );
            }
        }
    }
    col
}

fn search_item(item: &TurnItem, label: &str, expanded: bool, p: &Palette) -> El {
    let detail = item
        .pattern
        .clone()
        .or_else(|| item.input.as_ref().and_then(t3_contracts::value_text))
        .unwrap_or_default();
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(item, label, &detail, expanded, p));
    if expanded {
        if let Some(body) = item.body() {
            col = col.child(body_block(body, true, p));
        }
    }
    col
}

fn tool_item(item: &TurnItem, expanded: bool, p: &Palette) -> El {
    let title = item.display_title();
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(item, &title, &item.status, expanded, p));
    if expanded {
        if let Some(input) = item.body() {
            col = col.child(body_block(input, true, p));
        }
        if let Some(output) = item.output_text() {
            col = col.child(body_block(clip_lines(&output, 60), true, p));
        }
    }
    col
}

fn file_change_item(item: &TurnItem, p: &Palette) -> El {
    let name = item
        .file_name
        .clone()
        .unwrap_or_else(|| item.display_title());
    let mut meta = String::new();
    if let Some(additions) = item.additions {
        meta.push_str(&format!("+{additions} "));
    }
    if let Some(deletions) = item.deletions {
        meta.push_str(&format!("-{deletions}"));
    }
    if meta.is_empty() {
        meta = item.status.clone();
    }
    row()
        .key(format!("item-{}", item.id))
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(8.0)
        .center_y()
        .child(dot(
            if item.is_failure() {
                p.danger
            } else {
                p.success
            },
            5.0,
        ))
        .child(
            text(name)
                .font(font(11.5, 500.0))
                .color(p.text)
                .grow(1.0)
                .truncate(),
        )
        .child(
            text(meta)
                .font(font(10.5, 500.0).mono())
                .color(p.text_faint),
        )
}

fn error_item(item: &TurnItem, p: &Palette) -> El {
    let detail = item
        .message
        .clone()
        .or_else(|| item.body())
        .unwrap_or_default();
    col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.danger.alpha(0.07))
        .border(1.0, p.danger.alpha(0.35))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(dot(p.danger, 6.0))
                .child(
                    text(item.display_title())
                        .font(font(11.5, 650.0))
                        .color(p.danger),
                ),
        )
        .child(
            text(detail)
                .font(font(11.5, 400.0))
                .color(p.text_dim)
                .w_full()
                .wrap(),
        )
}

fn notice_item(item: &TurnItem, p: &Palette) -> El {
    let detail = item
        .message
        .clone()
        .or_else(|| item.body())
        .unwrap_or_default();
    let label = if detail.trim().is_empty() {
        item.display_title()
    } else {
        format!("{} · {}", item.display_title(), detail)
    };
    row()
        .key(format!("item-{}", item.id))
        .w_full()
        .py(2.0)
        .gap(8.0)
        .center_y()
        .child(dot(p.text_faint, 4.0))
        .child(
            text(label)
                .font(font(11.0, 400.0))
                .color(p.text_faint)
                .w_full()
                .wrap(),
        )
}

fn todo_item(item: &TurnItem, p: &Palette) -> El {
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.border)
        .child(
            text("Plan")
                .font(font(11.0, 650.0).tracking(0.3))
                .color(p.text_dim),
        );
    for step in &item.steps {
        col = col.child(plan_step_row(step, p));
    }
    if item.steps.is_empty() {
        if let Some(explanation) = &item.explanation {
            col = col.child(
                text(explanation.clone())
                    .font(font(11.5, 400.0))
                    .color(p.text_dim)
                    .w_full()
                    .wrap(),
            );
        }
    }
    col
}

fn plan_step_row(step: &PlanStep, p: &Palette) -> El {
    let color = match step.status.as_str() {
        "completed" => p.success,
        "running" => p.warning,
        _ => p.text_faint,
    };
    row()
        .key(format!("step-{}", step.id))
        .w_full()
        .gap(8.0)
        .center_y()
        .child(dot(color, 5.0))
        .child(
            text(step.text.clone())
                .font(font(11.5, 400.0))
                .color(if step.status == "completed" {
                    p.text_dim
                } else {
                    p.text
                })
                .grow(1.0)
                .wrap(),
        )
}

fn plan_item(item: &TurnItem, expanded: bool, p: &Palette) -> El {
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(
            item,
            &item.display_title(),
            &item.status,
            expanded || item.streaming,
            p,
        ));
    if expanded || item.streaming {
        if let Some(markdown) = item
            .markdown
            .as_ref()
            .filter(|text| !text.trim().is_empty())
        {
            col = col.child(markdown_message(markdown, item.streaming, p));
        }
    }
    col
}

fn approval_item(item: &TurnItem, p: &Palette) -> El {
    let request_id = item.request_id.clone().unwrap_or_default();
    let detail = item
        .reason
        .clone()
        .or_else(|| item.prompt.clone())
        .unwrap_or_else(|| "The agent is waiting for a response.".to_owned());
    let kind = item
        .request_kind
        .clone()
        .unwrap_or_else(|| "approval".to_owned())
        .replace('-', " ");
    let mut buttons = row().w_full().gap(6.0);
    if item.options.is_empty() {
        buttons = buttons
            .child(decision_button("Allow", "accept", &request_id, p))
            .child(decision_button("Deny", "decline", &request_id, p));
    } else {
        for option in &item.options {
            buttons = buttons.child(decision_button(
                &option.label,
                &option.decision,
                &request_id,
                p,
            ));
        }
    }
    col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(6.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.warning.alpha(0.07))
        .border(1.0, p.warning.alpha(0.35))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(dot(p.warning, 6.0))
                .child(
                    text(item.display_title())
                        .font(font(11.5, 650.0))
                        .color(p.warning),
                )
                .child(el().grow(1.0))
                .child(text(kind).font(font(10.0, 500.0)).color(p.text_faint)),
        )
        .child(
            text(detail)
                .font(font(11.5, 400.0))
                .color(p.text_dim)
                .w_full()
                .wrap(),
        )
        .child(buttons)
}

fn decision_button(label: &str, decision: &str, request_id: &str, p: &Palette) -> El {
    let request_id = request_id.to_owned();
    let decision = decision.to_owned();
    let accept = decision.starts_with("accept");
    el().role("button")
        .label(label.to_owned())
        .h(26.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(if accept { p.primary } else { p.card })
        .border(1.0, p.border)
        .hover(if accept {
            p.primary.mix(Color::WHITE, 0.1)
        } else {
            p.selected
        })
        .child(
            text(label.to_owned())
                .font(font(11.5, 550.0))
                .color(if accept { p.on_primary } else { p.text }),
        )
        .on_press(move |s: &mut App| s.respond_approval(&request_id, &decision))
}

fn question_item(app: &App, item: &TurnItem, p: &Palette) -> El {
    let request_id = item.request_id.clone().unwrap_or_default();
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(6.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.warning.alpha(0.07))
        .border(1.0, p.warning.alpha(0.35))
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(dot(p.warning, 6.0))
                .child(
                    text(item.display_title())
                        .font(font(11.5, 650.0))
                        .color(p.warning),
                ),
        );
    for question in &item.questions {
        col = col.child(
            text(format!("{} · {}", question.header, question.question))
                .font(font(11.5, 500.0))
                .color(p.text)
                .w_full()
                .wrap(),
        );
        for option in &question.options {
            let selected = app.is_selected(&request_id, &question.id, &option.answer_value());
            col = col.child(question_option_row(
                question,
                option,
                selected,
                &request_id,
                p,
            ));
        }
        if question.multi_select {
            col = col.child(
                text("Select any that apply")
                    .font(font(10.0, 400.0))
                    .color(p.text_faint),
            );
        }
        if question.allow_custom_answer && question.options.is_empty() {
            col = col.child(
                text("A custom answer is requested; answer from T3 Code or the CLI.")
                    .font(font(10.5, 400.0))
                    .color(p.text_faint)
                    .w_full()
                    .wrap(),
            );
        }
    }
    let can_submit = app.can_submit_answers(&request_id, &item.questions);
    let submit_request = request_id.clone();
    col = col.child(
        row()
            .w_full()
            .gap(8.0)
            .center_y()
            .child(
                text("Answers are sent to the running turn.")
                    .font(font(10.0, 400.0))
                    .color(p.text_faint)
                    .grow(1.0),
            )
            .child(
                el().role("button")
                    .label("Submit answers")
                    .h(26.0)
                    .px(12.0)
                    .center()
                    .radius(6.0)
                    .fill(if can_submit { p.primary } else { p.selected })
                    .child(text("Submit").font(font(11.5, 550.0)).color(if can_submit {
                        p.on_primary
                    } else {
                        p.text_faint
                    }))
                    .on_press(move |s: &mut App| s.submit_answers(&submit_request)),
            ),
    );
    col
}

fn question_option_row(
    question: &t3_contracts::UserQuestion,
    option: &t3_contracts::QuestionOption,
    selected: bool,
    request_id: &str,
    p: &Palette,
) -> El {
    let request_id = request_id.to_owned();
    let question = question.clone();
    let option = option.clone();
    let label = option.label.clone();
    let description = option.description.clone();
    row()
        .w_full()
        .min_h(30.0)
        .px(8.0)
        .py(4.0)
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
        .on_press(move |s: &mut App| s.toggle_answer(&request_id, &question, &option))
        .child(dot(if selected { p.success } else { p.text_faint }, 5.0))
        .child(
            col()
                .grow(1.0)
                .gap(1.0)
                .child(
                    text(label)
                        .font(font(11.5, 500.0))
                        .color(p.text)
                        .w_full()
                        .wrap(),
                )
                .child(
                    text(description)
                        .font(font(10.5, 400.0))
                        .color(p.text_faint)
                        .w_full()
                        .wrap(),
                ),
        )
}

fn subagent_item(item: &TurnItem, p: &Palette) -> El {
    let prompt = item.prompt.clone().unwrap_or_default();
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .padding(10.0)
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.border)
        .child(
            row()
                .w_full()
                .gap(8.0)
                .center_y()
                .child(dot(
                    if item.is_running() {
                        p.warning
                    } else {
                        p.success
                    },
                    5.0,
                ))
                .child(text("Subagent").font(font(11.0, 650.0)).color(p.text_dim)),
        );
    if !prompt.trim().is_empty() {
        col = col.child(
            text(first_line(&prompt, 160))
                .font(font(11.5, 400.0))
                .color(p.text)
                .w_full(),
        );
    }
    if let Some(progress) = &item.progress {
        if !progress.trim().is_empty() {
            col = col.child(
                text(progress.clone())
                    .font(font(10.5, 400.0))
                    .color(p.text_dim)
                    .w_full()
                    .wrap(),
            );
        }
    }
    if let Some(result) = &item.result {
        if !result.trim().is_empty() {
            col = col.child(body_block(clip_lines(result, 30), false, p));
        }
    }
    col
}

fn generic_item(item: &TurnItem, expanded: bool, p: &Palette) -> El {
    let mut col = col()
        .key(format!("item-{}", item.id))
        .w_full()
        .gap(4.0)
        .child(activity_header(
            item,
            &item.display_title(),
            &item.status,
            expanded,
            p,
        ));
    if expanded {
        if let Some(body) = item.body() {
            col = col.child(body_block(body, false, p));
        }
    }
    col
}

/// A message row reconstructed from a turn item when the projection omitted its message body.
fn item_body(item: &TurnItem, text: &str, p: &Palette) -> El {
    let message = Message {
        id: item.message_id.clone().unwrap_or_else(|| item.id.clone()),
        role: if item.kind == "user_message" {
            "user".to_owned()
        } else {
            "assistant".to_owned()
        },
        text: text.to_owned(),
        streaming: item.streaming,
        created_at: item.started_at.clone().unwrap_or_default(),
        ..Message::default()
    };
    message_view(&message, p)
}

fn first_line(text: &str, max: usize) -> String {
    let line = text.lines().next().unwrap_or(text);
    if line.chars().count() <= max {
        line.to_owned()
    } else {
        let mut cut: String = line.chars().take(max).collect();
        cut.push('…');
        cut
    }
}

fn clip_lines(text: &str, max: usize) -> String {
    let mut lines = text.lines();
    let mut output = String::new();
    let mut shown = 0;
    let mut total = 0;
    for line in lines.by_ref() {
        total += 1;
        if shown < max {
            if shown > 0 {
                output.push('\n');
            }
            output.push_str(line);
            shown += 1;
        }
    }
    if total > max {
        output.push_str(&format!("\n… {} more lines", total - max));
    }
    output
}

fn composer(app: &App, p: &Palette) -> El {
    let connected = app.connected();
    let empty = app.composer.text.trim().is_empty();
    let thread = app.selected_thread();
    let stopping = empty && thread.is_some_and(ThreadShell::is_busy);
    let enabled = connected && (!empty || stopping);
    let input = text_input(&app.composer, font(14.0, 400.0))
        .key("composer")
        .label("Message T3 Code")
        .placeholder(
            if connected {
                "Ask anything…"
            } else {
                "Reconnecting…"
            },
            p.text_faint,
        )
        .color(p.text)
        .w_full()
        .h(76.0)
        .padding(16.0)
        .disabled(!connected)
        .on_edit(|s: &mut App| &mut s.composer)
        .on_submit(|s: &mut App, _| s.send_message());
    let send = el()
        .key("send")
        .role("button")
        .label(if stopping {
            "Interrupt"
        } else {
            "Send message"
        })
        .size(28.0, 28.0)
        .center()
        .radius(14.0)
        .fill(if enabled { p.primary } else { p.selected })
        .hover(if enabled { p.hover } else { p.selected })
        .disabled(!enabled)
        .child(if stopping {
            el().size(8.0, 8.0).radius(1.5).fill(p.on_primary)
        } else {
            rune::icon(&icons::ARROW_UP, 16.0).color(if enabled {
                p.on_primary
            } else {
                p.text_faint
            })
        })
        .on_press(move |s: &mut App| {
            if stopping {
                s.stop_thread();
            } else {
                s.send_message();
            }
        });
    let mut controls = row().w_full().px(8.0).pb(8.0).gap(8.0).center_y();
    controls = controls.child(model_trigger(app, p));
    controls = controls.child(el().grow(1.0)).child(send);
    let mut shell = col().w_full().max_w(736.0).gap(8.0).child(
        col()
            .w_full()
            .radius(16.0)
            .fill(p.composer)
            .border(1.0, p.border)
            .child(input)
            .child(controls),
    );
    if let Some(thread) = thread {
        let mut context = row().w_full().px(8.0).gap(8.0).center_y();
        if let Some(project) = app
            .shell
            .as_ref()
            .and_then(|shell| shell.project(&thread.project_id))
        {
            context = context.child(
                text(project.display_title().to_owned())
                    .font(font(11.0, 400.0))
                    .color(p.text_faint)
                    .truncate(),
            );
        }
        if let Some(branch) = &thread.branch {
            context = context
                .child(rune::icon(&icons::GIT_BRANCH, 12.0).color(p.text_faint))
                .child(text("/").font(font(11.0, 400.0)).color(p.text_faint))
                .child(
                    text(branch.clone())
                        .font(font(11.0, 400.0).mono())
                        .color(p.text_faint)
                        .truncate(),
                );
        }
        shell = shell.child(context);
    }
    if let Some(notice) = &app.notice {
        shell = shell.child(
            text(notice.clone())
                .font(font(11.0, 500.0))
                .color(if app.notice_error {
                    p.danger
                } else {
                    p.success
                })
                .w_full()
                .wrap(),
        );
    } else if app.pending_send.is_some() {
        shell = shell.child(text("Sending…").font(font(11.0, 400.0)).color(p.text_faint));
    }
    col()
        .w_full()
        .shrink_by(0.0)
        .px(12.0)
        .pt(8.0)
        .pb(16.0)
        .items_center()
        .child(shell)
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
        .hard_breaks(true)
        .build(&kit)
        .w_full()
}
