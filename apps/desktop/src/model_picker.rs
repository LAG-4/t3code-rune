use crate::{
    app::App,
    icons,
    theme::Palette,
    ui::{divider, font},
};
use rune::{Color, El, ScrollSpec, col, el, row, text, text_input};

fn provider_icon(provider: &t3_contracts::Provider, size: f32, p: &Palette) -> El {
    match provider.driver.as_str() {
        "codex" | "openai" => rune::icon(&icons::OPENAI, size).color(p.text),
        "claude" | "claudeAgent" | "anthropic" => {
            rune::icon(&icons::CLAUDE, size).color(rune::color::hex("#d97757").unwrap_or(p.text))
        }
        "opencode" => rune::icon(&icons::OPENCODE, size).color(p.text),
        "cursor" => rune::icon(&icons::CURSOR, size).color(p.text),
        _ => text(provider.display_name().chars().take(2).collect::<String>())
            .font(font(size * 0.6, 600.0))
            .color(p.text_dim),
    }
}

pub fn trigger(app: &App, p: &Palette) -> El {
    let selection = app.active_model();
    let provider = selection.as_ref().and_then(|selection| {
        app.providers
            .iter()
            .find(|provider| provider.instance_id == selection.instance_id)
    });
    let label = selection
        .as_ref()
        .map(|selection| {
            provider
                .and_then(|provider| {
                    provider
                        .models
                        .iter()
                        .find(|model| model.slug == selection.model)
                })
                .map(|model| model.display_name().to_owned())
                .unwrap_or_else(|| selection.model.clone())
        })
        .unwrap_or_else(|| "Select model".to_owned());
    let mut trigger = row()
        .key("model-trigger")
        .role("button")
        .focusable(true)
        .press_on_return()
        .label(format!("Select model: {label}"))
        .h(28.0)
        .px(8.0)
        .gap(6.0)
        .center_y()
        .radius(6.0)
        .hover(p.hover)
        .fill(if app.model_picker.is_some() {
            p.selected
        } else {
            Color::TRANSPARENT
        })
        .disabled(!app.connected())
        .on_press(|s: &mut App| {
            if s.model_picker.is_some() {
                s.model_picker = None;
            } else {
                s.open_model_picker();
            }
        });
    if let Some(provider) = provider {
        trigger = trigger.child(provider_icon(provider, 16.0, p));
    }
    trigger = trigger.child(
        text(label)
            .font(font(12.0, 500.0))
            .color(p.text_dim)
            .truncate(),
    );
    let selection = app.active_model();
    let descriptors = app.active_descriptors();
    if let Some(descriptor) = descriptors
        .iter()
        .find(|descriptor| descriptor.is_reasoning())
    {
        let value = descriptor.value(selection.as_ref());
        if let Some(choice) = descriptor.options.iter().find(|choice| {
            value.as_ref().and_then(serde_json::Value::as_str) == Some(choice.id.as_str())
        }) {
            trigger = trigger.child(
                text(choice.label.clone())
                    .font(font(12.0, 400.0))
                    .color(p.text_dim),
            );
        }
    }
    if descriptors.iter().any(|descriptor| {
        matches!(descriptor.id.as_str(), "serviceTier" | "fastMode")
            && descriptor.value(selection.as_ref()).is_some_and(|value| {
                value == serde_json::Value::Bool(true) || value.as_str() == Some("fast")
            })
    }) {
        trigger = trigger.child(rune::icon(&icons::ZAP, 12.0).color(p.text_dim));
    }
    trigger.child(
        rune::icon(
            if app.model_picker.is_some() {
                &icons::CHEVRON_UP
            } else {
                &icons::CHEVRON_DOWN
            },
            12.0,
        )
        .color(p.text_faint),
    )
}

pub fn view(app: &App, p: &Palette) -> El {
    let picker = app.model_picker.as_ref().expect("an open model picker");
    let active = app.active_model();
    let choices = app.model_choices();
    let mut rail = col()
        .key("model-providers")
        .w(44.0)
        .h_full()
        .shrink_by(0.0)
        .padding(4.0)
        .gap(4.0)
        .fill(if p.dark { p.text.alpha(0.009) } else { p.hover });
    rail = rail
        .child(
            el().key("model-provider-favorites")
                .role("button")
                .focusable(true)
                .press_on_return()
                .label("Favorites")
                .size(36.0, 36.0)
                .center()
                .radius(6.0)
                .hover(p.hover)
                .child(rune::icon(&icons::STAR_FILLED, 20.0).color(p.text))
                .on_press(|s: &mut App| {
                    if let Some(picker) = &mut s.model_picker {
                        picker.instance_id = "favorites".to_owned();
                        picker.query.clear();
                        picker.highlighted = 0;
                    }
                }),
        )
        .child(divider(p));
    for provider in &app.providers {
        let id = provider.instance_id.clone();
        let selected = picker.instance_id == id;
        rail = rail.child(
            row()
                .key(format!("model-provider-{id}"))
                .role("button")
                .focusable(true)
                .press_on_return()
                .label(provider.display_name().to_owned())
                .size(36.0, 36.0)
                .center_y()
                .radius(6.0)
                .hover(p.hover)
                .disabled(!provider.usable())
                .child(el().grow(1.0))
                .child(provider_icon(provider, 20.0, p))
                .child(el().grow(1.0))
                .child(el().w(3.0).h(20.0).radius(2.0).fill(if selected {
                    rune::color::hex("#3b72f6").unwrap_or(p.text)
                } else {
                    Color::TRANSPARENT
                }))
                .on_press(move |s: &mut App| {
                    if let Some(picker) = &mut s.model_picker {
                        picker.instance_id = id.clone();
                        picker.query.clear();
                        picker.highlighted = 0;
                    }
                }),
        );
    }
    rail = rail.child(el().grow(1.0)).child(
        el().key("add-provider")
            .role("button")
            .focusable(true)
            .press_on_return()
            .label("Add provider in server settings")
            .size(36.0, 36.0)
            .center()
            .radius(6.0)
            .hover(p.hover)
            .child(rune::icon(&icons::PLUS, 20.0).color(p.text_dim))
            .on_press(|s: &mut App, tx: &mut rune::Tx| {
                if let Ok(mut url) = url_for_settings(s) {
                    url.set_path("/settings/providers");
                    url.set_query(None);
                    url.set_fragment(None);
                    if let Err(error) = tx.open_url(url.as_str()) {
                        s.notice = Some(error.to_string());
                        s.notice_error = true;
                    }
                }
            }),
    );
    let input = row()
        .w_full()
        .h(43.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides(
            [0.0, 0.0, 1.0, 0.0],
            rune::color::hex("#3b72f6").unwrap_or(p.border),
        )
        .child(rune::icon(&icons::SEARCH, 16.0).color(p.text_faint))
        .child(
            text_input(&picker.query, font(14.0, 400.0))
                .key("model-search")
                .label("Search models")
                .placeholder("Search models...", p.text_faint)
                .color(p.text)
                .grow(1.0)
                .h(36.0)
                .padding(8.0)
                .single_line()
                .on_edit(|s: &mut App| &mut s.model_picker.as_mut().expect("an open picker").query)
                .on_input_change(|s: &mut App, _| {
                    if let Some(picker) = &mut s.model_picker {
                        picker.highlighted = 0;
                    }
                })
                .on_submit(|s: &mut App, _| s.choose_highlighted_model()),
        );
    let mut list = col().w_full().px(8.0).py(6.0).gap(2.0);
    if choices.is_empty() {
        list = list.child(
            text("No models found")
                .font(font(12.0, 400.0))
                .color(p.text_faint)
                .padding(12.0),
        );
    }
    for (index, (provider, model)) in choices.iter().enumerate() {
        let id = provider.instance_id.clone();
        let slug = model.slug.clone();
        let fav_id = id.clone();
        let fav_slug = slug.clone();
        let selected = active
            .as_ref()
            .is_some_and(|active| active.instance_id == id && active.model == slug);
        let favorite = app.is_model_favorite(&id, &slug);
        let hover_key = format!("{id}:{slug}");
        let star_visible = favorite
            || index == picker.highlighted
            || picker.hovered_model.as_deref() == Some(hover_key.as_str());
        let mut item = row()
            .key(format!("model-choice-{id}-{slug}"))
            .role("button")
            .focusable(true)
            .press_on_return()
            .label(format!(
                "{}: {}",
                provider.display_name(),
                model.display_name()
            ))
            .w_full()
            .h(32.0)
            .px(8.0)
            .gap(8.0)
            .center_y()
            .radius(6.0)
            .fill(if selected || index == picker.highlighted {
                p.text.alpha(0.09)
            } else {
                Color::TRANSPARENT
            })
            .hover(p.hover)
            .on_hover_change(move |s: &mut App, inside, _| {
                if let Some(picker) = &mut s.model_picker {
                    if inside {
                        picker.hovered_model = Some(hover_key.clone());
                    } else if picker.hovered_model.as_ref() == Some(&hover_key) {
                        picker.hovered_model = None;
                    }
                }
            })
            .on_press(move |s: &mut App| s.select_model(&id, &slug))
            .child(provider_icon(provider, 16.0, p))
            .child(
                text(model.display_name().to_owned())
                    .font(font(14.0, 400.0))
                    .color(p.text)
                    .truncate(),
            );
        if selected {
            item = item.child(rune::icon(&icons::CHECK, 14.0).color(p.text_dim));
        }
        item = item.child(el().grow(1.0)).child(
            el().key(format!("model-favorite-{fav_id}-{fav_slug}"))
                .role("button")
                .focusable(true)
                .press_on_return()
                .label(if favorite {
                    "Remove favorite"
                } else {
                    "Add favorite"
                })
                .size(24.0, 24.0)
                .center()
                .radius(4.0)
                .hover(p.hover)
                .child(
                    rune::icon(
                        if favorite {
                            &icons::STAR_FILLED
                        } else {
                            &icons::STAR
                        },
                        14.0,
                    )
                    .color(if favorite { p.warning } else { p.text_faint })
                    .opacity(if star_visible { 1.0 } else { 0.0 }),
                )
                .on_press(move |s: &mut App| s.toggle_model_favorite(&fav_id, &fav_slug)),
        );
        if index < 9 {
            item = item.child(
                text(format!(
                    "{}{}",
                    if cfg!(target_os = "macos") {
                        "⌘"
                    } else {
                        "Ctrl+"
                    },
                    index + 1
                ))
                .font(font(11.0, 500.0))
                .color(p.text_dim)
                .px(4.0)
                .py(3.0)
                .radius(4.0)
                .fill(p.hover),
            );
        }
        list = list.child(item);
    }
    if picker.instance_id != "favorites"
        && picker.query.text.is_empty()
        && app.providers.iter().any(|provider| {
            provider.instance_id == picker.instance_id
                && provider.models.iter().any(|model| model.is_legacy)
        })
    {
        list = list.child(
            row()
                .role("button")
                .focusable(true)
                .press_on_return()
                .label(if picker.show_legacy {
                    "Show less"
                } else {
                    "Show more"
                })
                .w_full()
                .h(32.0)
                .px(8.0)
                .center_y()
                .radius(6.0)
                .hover(p.hover)
                .child(
                    text(if picker.show_legacy {
                        "Show less"
                    } else {
                        "Show more"
                    })
                    .font(font(14.0, 400.0))
                    .color(p.text_dim),
                )
                .on_press(|s: &mut App| {
                    if let Some(picker) = &mut s.model_picker {
                        picker.show_legacy = !picker.show_legacy;
                    }
                }),
        );
    }
    col()
        .key("model-picker")
        .w(552.0)
        .h(390.0)
        .radius(10.0)
        .fill(p.card)
        .border(1.0, p.border)
        .shadow(0.0, 12.0, Color::BLACK.alpha(0.35))
        .on_press(|_s: &mut App| {})
        .anchored_fit("model-trigger", rune::Side::Top, rune::Align::Start, 8.0)
        .child(
            row()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .child(
                    row()
                        .w(360.0)
                        .h_full()
                        .min_h(0.0)
                        .shrink_by(0.0)
                        .child(rail)
                        .child(
                            col()
                                .grow(1.0)
                                .h_full()
                                .min_h(0.0)
                                .shrink()
                                .border_sides([0.0, 0.0, 0.0, 1.0], p.border)
                                .child(input)
                                .child(
                                    col()
                                        .key("model-list")
                                        .w_full()
                                        .grow(1.0)
                                        .min_h(0.0)
                                        .scroll(ScrollSpec {
                                            stick_bottom: false,
                                        })
                                        .child(list),
                                ),
                        ),
                )
                .child(model_effort_column(app, p)),
        )
        .child(model_picker_footer(app, p))
}

fn url_for_settings(app: &App) -> Result<url::Url, url::ParseError> {
    let raw = app.status.url.as_deref().unwrap_or(&app.connect.url.text);
    let mut url = url::Url::parse(raw)?;
    let scheme = if url.scheme() == "wss" {
        "https"
    } else if url.scheme() == "ws" {
        "http"
    } else {
        url.scheme()
    }
    .to_owned();
    let _ = url.set_scheme(&scheme);
    Ok(url)
}

fn model_effort_column(app: &App, p: &Palette) -> El {
    let selection = app.active_model();
    let descriptors = app.active_descriptors();
    let effort = descriptors
        .iter()
        .find(|descriptor| descriptor.is_reasoning());
    let model_label = selection
        .as_ref()
        .and_then(|selection| {
            app.providers
                .iter()
                .find(|provider| provider.instance_id == selection.instance_id)
                .and_then(|provider| {
                    provider
                        .models
                        .iter()
                        .find(|model| model.slug == selection.model)
                })
        })
        .map(|model| model.display_name().to_owned())
        .unwrap_or_default();
    let mut levels = col().w_full().gap(2.0).px(8.0).pt(10.0).pb(6.0);
    if let Some(effort) = effort {
        let value = effort.value(selection.as_ref());
        let options = if effort.kind == "boolean" {
            vec![
                t3_contracts::ProviderOptionChoice {
                    id: "true".to_owned(),
                    label: "On".to_owned(),
                    ..Default::default()
                },
                t3_contracts::ProviderOptionChoice {
                    id: "false".to_owned(),
                    label: "Off".to_owned(),
                    ..Default::default()
                },
            ]
        } else {
            effort.options.clone()
        };
        for choice in &options {
            if effort.prompt_injected_values.contains(&choice.id) {
                continue;
            }
            let id = effort.id.clone();
            let choice_value = if effort.kind == "boolean" {
                serde_json::Value::Bool(choice.id == "true")
            } else {
                serde_json::Value::String(choice.id.clone())
            };
            let selected = value == Some(choice_value.clone());
            let mut level = row()
                .key(format!("effort-{}", choice.id))
                .role("radio")
                .focusable(true)
                .press_on_return()
                .checked(selected)
                .label(choice.label.clone())
                .w_full()
                .h(32.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(4.0)
                .hover(p.hover)
                .on_press(move |s: &mut App| s.set_model_option(&id, choice_value.clone()))
                .child(
                    text(choice.label.clone())
                        .font(font(14.0, 400.0))
                        .color(p.text)
                        .grow(1.0),
                );
            if selected {
                level = level.child(rune::icon(&icons::CHECK, 14.0).color(p.text));
            } else if choice.is_default {
                level = level.child(text("Default").font(font(12.0, 400.0)).color(p.text_faint));
            }
            levels = levels.child(level);
        }
    } else {
        levels = levels.child(
            text("No effort levels")
                .font(font(14.0, 400.0))
                .color(p.text_faint)
                .px(8.0)
                .py(8.0),
        );
    }
    for descriptor in descriptors.iter().filter(|descriptor| {
        !descriptor.is_reasoning()
            && !matches!(
                descriptor.id.as_str(),
                "serviceTier" | "fastMode" | "ultracode"
            )
    }) {
        let value = descriptor.value(selection.as_ref());
        let label = if descriptor.kind == "boolean" {
            if value == Some(serde_json::Value::Bool(true)) {
                "On".to_owned()
            } else {
                "Off".to_owned()
            }
        } else {
            descriptor
                .options
                .iter()
                .find(|choice| {
                    value.as_ref().and_then(serde_json::Value::as_str) == Some(choice.id.as_str())
                })
                .map(|choice| choice.label.clone())
                .unwrap_or_default()
        };
        let id = descriptor.id.clone();
        let boolean = descriptor.kind == "boolean";
        let checked = value == Some(serde_json::Value::Bool(true));
        let focus_id = value
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned();
        levels = levels.child(divider(p)).child(
            row()
                .key(format!("option-{id}"))
                .role("button")
                .focusable(true)
                .press_on_return()
                .label(format!("{}: {label}", descriptor.label))
                .w_full()
                .h(48.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(4.0)
                .hover(p.hover)
                .child(
                    col()
                        .grow(1.0)
                        .gap(2.0)
                        .child(
                            text(descriptor.label.clone())
                                .font(font(12.0, 400.0))
                                .color(p.text_dim),
                        )
                        .child(text(label).font(font(14.0, 400.0)).color(p.text)),
                )
                .child(rune::icon(&icons::CHEVRON_RIGHT, 14.0).color(p.text_dim))
                .on_press(move |s: &mut App, tx: &mut rune::Tx| {
                    if boolean {
                        s.set_model_option(&id, serde_json::Value::Bool(!checked));
                    } else if let Some(picker) = &mut s.model_picker {
                        picker.option_menu = Some(id.clone());
                        tx.focus(format!("option-choice-{id}-{focus_id}"), true);
                    }
                }),
        );
    }
    col()
        .key("model-effort")
        .on_key(|s: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            if event.key == rune::Key::Left {
                tx.focus("model-search", false);
                return true;
            }
            let keys: Vec<String> = s
                .active_descriptors()
                .iter()
                .find(|descriptor| descriptor.is_reasoning())
                .map(|descriptor| {
                    descriptor
                        .options
                        .iter()
                        .filter(|choice| !descriptor.prompt_injected_values.contains(&choice.id))
                        .map(|choice| format!("effort-{}", choice.id))
                        .collect()
                })
                .unwrap_or_default();
            move_option_focus(&keys, event, tx)
        })
        .w(192.0)
        .h_full()
        .min_h(0.0)
        .shrink_by(0.0)
        .border_sides([0.0, 0.0, 0.0, 1.0], p.border)
        .child(
            row()
                .w_full()
                .h(43.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], p.border)
                .child(
                    text(
                        effort
                            .map(|descriptor| descriptor.label.clone())
                            .unwrap_or_else(|| "Effort".to_owned()),
                    )
                    .font(font(14.0, 400.0))
                    .color(p.text_dim),
                )
                .child(
                    text(model_label)
                        .font(font(12.0, 400.0))
                        .color(p.text_faint)
                        .grow(1.0)
                        .truncate(),
                ),
        )
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec {
                    stick_bottom: false,
                })
                .child(levels),
        )
}

fn runtime_mode_label(mode: &str) -> &str {
    match mode {
        "full-access" => "Full access",
        "auto" => "Auto",
        "auto-accept-edits" => "Accept edits",
        "approval-required" => "Ask first",
        _ => mode,
    }
}

fn model_picker_footer(app: &App, p: &Palette) -> El {
    let selection = app.active_model();
    let mut footer = row()
        .key("model-picker-footer")
        .w_full()
        .h(44.0)
        .shrink_by(0.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .border_sides([1.0, 0.0, 0.0, 0.0], p.border);
    for descriptor in app.active_descriptors().iter().filter(|descriptor| {
        matches!(
            descriptor.id.as_str(),
            "serviceTier" | "fastMode" | "ultracode"
        )
    }) {
        let value = descriptor.value(selection.as_ref());
        if descriptor.id == "ultracode" {
            let enabled = value == Some(serde_json::Value::Bool(true));
            let id = descriptor.id.clone();
            footer = footer.child(
                row()
                    .role("button")
                    .focusable(true)
                    .press_on_return()
                    .label(descriptor.label.clone())
                    .h(28.0)
                    .px(8.0)
                    .gap(4.0)
                    .center_y()
                    .radius(6.0)
                    .fill(if enabled { p.selected } else { p.hover })
                    .child(
                        text(descriptor.label.clone())
                            .font(font(12.0, 400.0))
                            .color(p.text_dim),
                    )
                    .on_press(move |s: &mut App| {
                        s.set_model_option(&id, serde_json::Value::Bool(!enabled))
                    }),
            );
            continue;
        }
        let choices: Vec<(String, String, serde_json::Value)> = if descriptor.kind == "boolean" {
            vec![
                (
                    "off".to_owned(),
                    "Standard".to_owned(),
                    serde_json::Value::Bool(false),
                ),
                (
                    "on".to_owned(),
                    "Fast".to_owned(),
                    serde_json::Value::Bool(true),
                ),
            ]
        } else {
            descriptor
                .options
                .iter()
                .map(|choice| {
                    (
                        choice.id.clone(),
                        choice.label.clone(),
                        serde_json::Value::String(choice.id.clone()),
                    )
                })
                .collect()
        };
        let mut segments = row().radius(8.0).padding(2.0).fill(p.hover);
        for (key, label, choice_value) in choices {
            let selected = value == Some(choice_value.clone());
            let id = descriptor.id.clone();
            let mut button = row()
                .key(format!("speed-{key}"))
                .role("radio")
                .focusable(true)
                .press_on_return()
                .checked(selected)
                .label(label.clone())
                .h(24.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .fill(if selected {
                    p.selected
                } else {
                    Color::TRANSPARENT
                })
                .hover(p.hover)
                .on_press(move |s: &mut App| s.set_model_option(&id, choice_value.clone()));
            if label == "Fast" || label == "Ultrafast" {
                button = button.child(rune::icon(&icons::ZAP, 12.0).color(p.text_dim));
            }
            segments = segments.child(button.child(
                text(label).font(font(12.0, 400.0)).color(if selected {
                    p.text
                } else {
                    p.text_dim
                }),
            ));
        }
        footer = footer.child(segments);
    }
    footer.child(el().grow(1.0)).child(
        row()
            .key("option-permissions")
            .role("button")
            .focusable(true)
            .press_on_return()
            .label("Permissions")
            .h(28.0)
            .px(8.0)
            .gap(6.0)
            .center_y()
            .radius(6.0)
            .hover(p.hover)
            .child(rune::icon(&icons::SHIELD_OFF, 14.0).color(p.text_dim))
            .child(
                text(runtime_mode_label(app.current_runtime_mode()).to_owned())
                    .font(font(12.0, 400.0))
                    .color(p.text_dim),
            )
            .child(rune::icon(&icons::CHEVRON_UP, 12.0).color(p.text_dim))
            .on_press(|s: &mut App, tx: &mut rune::Tx| {
                let mode = s.current_runtime_mode().to_owned();
                if let Some(picker) = &mut s.model_picker {
                    picker.option_menu = Some("permissions".to_owned());
                }
                tx.focus(format!("permission-{mode}"), true);
            }),
    )
}

fn option_keys(app: &App) -> Vec<String> {
    let Some(menu) = app
        .model_picker
        .as_ref()
        .and_then(|picker| picker.option_menu.as_ref())
    else {
        return Vec::new();
    };
    if menu == "permissions" {
        [
            "approval-required",
            "auto-accept-edits",
            "auto",
            "full-access",
        ]
        .iter()
        .map(|mode| format!("permission-{mode}"))
        .collect()
    } else {
        app.active_descriptors()
            .iter()
            .find(|descriptor| &descriptor.id == menu)
            .map(|descriptor| {
                descriptor
                    .options
                    .iter()
                    .filter(|choice| !descriptor.prompt_injected_values.contains(&choice.id))
                    .map(|choice| format!("option-choice-{}-{}", descriptor.id, choice.id))
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn move_option_focus(keys: &[String], event: &rune::KeyEvent, tx: &mut rune::Tx) -> bool {
    let delta = match event.key {
        rune::Key::Up => -1,
        rune::Key::Down => 1,
        _ => return false,
    };
    if keys.is_empty() {
        return false;
    }
    let index = keys
        .iter()
        .position(|key| Some(key.as_str()) == tx.focused())
        .unwrap_or(0);
    let next = index.saturating_add_signed(delta).min(keys.len() - 1);
    tx.focus(keys[next].clone(), true);
    tx.scroll_into_view(keys[next].clone());
    true
}

pub fn option_popup(app: &App, p: &Palette) -> El {
    let Some(menu) = app
        .model_picker
        .as_ref()
        .and_then(|picker| picker.option_menu.as_ref())
    else {
        return el();
    };
    let mut list = col()
        .key("model-option-popup")
        .on_key(|s: &mut App, event: &rune::KeyEvent, tx: &mut rune::Tx| {
            let keys = option_keys(s);
            move_option_focus(&keys, event, tx)
        })
        .w(200.0)
        .padding(4.0)
        .gap(2.0)
        .radius(8.0)
        .fill(p.card)
        .border(1.0, p.border)
        .shadow(0.0, 8.0, Color::BLACK.alpha(0.3))
        .on_press(|_s: &mut App| {});
    if menu == "permissions" {
        for mode in [
            "approval-required",
            "auto-accept-edits",
            "auto",
            "full-access",
        ] {
            let mut item = row()
                .key(format!("permission-{mode}"))
                .role("radio")
                .focusable(true)
                .press_on_return()
                .checked(app.current_runtime_mode() == mode)
                .label(runtime_mode_label(mode))
                .w_full()
                .h(32.0)
                .px(8.0)
                .gap(8.0)
                .center_y()
                .radius(4.0)
                .hover(p.hover)
                .child(
                    text(runtime_mode_label(mode))
                        .font(font(14.0, 400.0))
                        .color(p.text)
                        .grow(1.0),
                )
                .on_press(move |s: &mut App| s.change_runtime_mode(mode));
            if app.current_runtime_mode() == mode {
                item = item.child(rune::icon(&icons::CHECK, 14.0).color(p.text));
            }
            list = list.child(item);
        }
        list.anchored_fit("option-permissions", rune::Side::Top, rune::Align::End, 6.0)
    } else {
        if let Some(descriptor) = app
            .active_descriptors()
            .iter()
            .find(|descriptor| &descriptor.id == menu)
        {
            let value = descriptor.value(app.active_model().as_ref());
            for choice in &descriptor.options {
                if descriptor.prompt_injected_values.contains(&choice.id) {
                    continue;
                }
                let id = descriptor.id.clone();
                let choice_id = choice.id.clone();
                let mut item = row()
                    .key(format!("option-choice-{id}-{choice_id}"))
                    .role("radio")
                    .focusable(true)
                    .press_on_return()
                    .checked(
                        value.as_ref().and_then(serde_json::Value::as_str)
                            == Some(choice.id.as_str()),
                    )
                    .label(choice.label.clone())
                    .w_full()
                    .h(32.0)
                    .px(8.0)
                    .gap(8.0)
                    .center_y()
                    .radius(4.0)
                    .hover(p.hover)
                    .child(
                        text(choice.label.clone())
                            .font(font(14.0, 400.0))
                            .color(p.text)
                            .grow(1.0),
                    )
                    .on_press(move |s: &mut App| {
                        s.set_model_option(&id, serde_json::Value::String(choice_id.clone()))
                    });
                if value.as_ref().and_then(serde_json::Value::as_str) == Some(choice.id.as_str()) {
                    item = item.child(rune::icon(&icons::CHECK, 14.0).color(p.text));
                }
                list = list.child(item);
            }
        }
        list.anchored_fit(
            format!("option-{menu}"),
            rune::Side::Right,
            rune::Align::Start,
            6.0,
        )
    }
}
