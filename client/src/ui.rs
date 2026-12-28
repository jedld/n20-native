use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts, EguiTextureHandle};
use serde_json::{json, Value};

use crate::scene::refresh_map;
use crate::state::{MapState, Net, ServerUrl, SessionState, UiState};
use crate::theme::{self, DANGER, GOLD, GOLD_SOFT, INK, MUTED, PANEL, PANEL_RAISED, PARCHMENT};

pub fn draw_ui(
    mut contexts: EguiContexts,
    mut session: ResMut<SessionState>,
    mut map: ResMut<MapState>,
    mut ui: ResMut<UiState>,
    net: Res<Net>,
    server: Res<ServerUrl>,
    mut images: ResMut<Assets<Image>>,
) {
    let ctx = {
        let Ok(ctx) = contexts.ctx_mut() else { return };
        ctx.clone()
    };
    if !ui.theme_ready {
        theme::apply(&ctx);
        ui.theme_ready = true;
        // Fonts bind on the next egui pass; drawing custom families now panics.
        return;
    }
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    if !session.logged_in {
        draw_login_or_select(&ctx, &mut viewport_ui, &mut session, &mut map, &mut ui, &net, &server.0);
        return;
    }

    draw_top_bar(&mut viewport_ui, &mut session, &mut map, &mut ui, &net);
    draw_action_bar(&ctx, &mut contexts, &mut images, &mut viewport_ui, &map, &mut ui, &net);
    draw_turn_panel(&mut viewport_ui, &ui, &net);
    draw_tool_windows(&ctx, &mut map, &mut ui, &net, session.is_dm());
}

fn draw_login_or_select(
    _ctx: &egui::Context,
    viewport_ui: &mut egui::Ui,
    session: &mut SessionState,
    map: &mut MapState,
    ui: &mut UiState,
    net: &Net,
    server: &str,
) {
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE.fill(INK))
        .show(viewport_ui, |ui_panel| {
            paint_login_backdrop(ui_panel);
            ui_panel.vertical_centered(|ui_panel| {
                ui_panel.add_space((ui_panel.available_height() * 0.12).clamp(36.0, 96.0));
                if session.needs_character {
                    character_select_card(ui_panel, session, map, ui, net);
                } else {
                    login_card(ui_panel, session, map, ui, net, server);
                }
            });
        });
}

fn paint_login_backdrop(ui: &mut egui::Ui) {
    let rect = ui.max_rect();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, INK);
    painter.circle_filled(
        rect.center() + egui::vec2(0.0, -40.0),
        280.0,
        egui::Color32::from_rgba_unmultiplied(180, 140, 50, 22),
    );
    painter.circle_filled(
        rect.left_top() + egui::vec2(80.0, 60.0),
        180.0,
        egui::Color32::from_rgba_unmultiplied(90, 40, 30, 28),
    );
}

fn login_card(
    ui: &mut egui::Ui,
    session: &mut SessionState,
    map: &mut MapState,
    chrome: &mut UiState,
    net: &Net,
    server: &str,
) {
    card_frame().show(ui, |ui| {
        ui.set_width(380.0);
        ui.with_layout(egui::Layout::top_down(egui::Align::LEFT), |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("NATURAL 20")
                    .font(theme::title_font(34.0))
                    .color(GOLD),
            );
            ui.label(egui::RichText::new("Native tabletop").color(MUTED).size(14.0));
        });
        ui.add_space(18.0);
        ui.label(egui::RichText::new("Username").color(GOLD_SOFT).size(13.0));
        let user = ui.add(
            egui::TextEdit::singleline(&mut session.username)
                .hint_text("Enter username")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(6.0);
        ui.label(egui::RichText::new("Password").color(GOLD_SOFT).size(13.0));
        let pass = ui.add(
            egui::TextEdit::singleline(&mut session.password)
                .password(true)
                .hint_text("Password")
                .desired_width(f32::INFINITY),
        );
        ui.add_space(16.0);
        let clicked = ui
            .add(
                egui::Button::new(egui::RichText::new("Enter the table").color(INK).strong())
                    .fill(GOLD)
                    .min_size(egui::vec2(ui.available_width(), 38.0)),
            )
            .clicked();
        let enter = ui.input(|input| input.key_pressed(egui::Key::Enter));
        if (clicked || enter) && !session.username.is_empty() && !session.password.is_empty() {
            try_login(session, map, chrome, net);
        }
        let _ = (user, pass);
        if !session.error.is_empty() {
            ui.add_space(10.0);
            egui::Frame::new()
                .fill(egui::Color32::from_rgb(62, 28, 28))
                .corner_radius(6)
                .inner_margin(8)
                .show(ui, |ui| {
                    ui.colored_label(DANGER, friendly_error(&session.error));
                });
        }
        ui.add_space(14.0);
        ui.vertical_centered(|ui| {
            ui.label(egui::RichText::new(server).color(MUTED).size(12.0));
        });
        });
    });
}

pub fn autologin_from_env(
    mut session: ResMut<SessionState>,
    mut map: ResMut<MapState>,
    mut ui: ResMut<UiState>,
    net: Res<Net>,
    mut frames: Local<u32>,
) {
    if session.logged_in || session.needs_character || !ui.theme_ready {
        return;
    }
    let Ok(username) = std::env::var("N20_NATIVE_USER") else { return };
    let Ok(password) = std::env::var("N20_NATIVE_PASSWORD") else { return };
    if username.is_empty() || password.is_empty() {
        return;
    }
    *frames = frames.saturating_add(1);
    // Delay until the login card has been on screen long enough to screenshot.
    if std::env::var("N20_NATIVE_SCREENSHOT_DIR").is_ok() && *frames < 45 {
        return;
    }
    session.username = username;
    session.password = password;
    try_login(&mut session, &mut map, &mut ui, &net);
    if session.logged_in && std::env::var("N20_NATIVE_SCREENSHOT_DIR").is_ok() {
        select_screenshot_actor(&mut map, &mut ui, &net);
    }
}

fn select_screenshot_actor(map: &mut MapState, ui: &mut UiState, net: &Net) {
    let Ok(state) = net.0.get("/api/v1/map_state") else { return };
    let Some(entities) = state.get("entities").and_then(|v| v.as_array()) else { return };
    let preferred = std::env::var("N20_NATIVE_SELECT").ok();
    let chosen = entities.iter().find(|entity| {
        preferred.as_deref().is_some_and(|want| {
            entity.get("uid").and_then(|v| v.as_str()) == Some(want)
                || entity.get("name").and_then(|v| v.as_str()) == Some(want)
        })
    }).or_else(|| {
        entities.iter().find(|entity| entity.get("name").and_then(|v| v.as_str()) == Some("Crysania"))
    }).or_else(|| entities.first());
    let Some(entity) = chosen else { return };
    let Some(uid) = entity.get("uid").and_then(|v| v.as_str()) else { return };
    map.selected_uid = Some(uid.to_string());
    if let Ok(actions) = net.0.get(&format!("/api/v1/actions?id={uid}")) {
        ui.actions = actions;
    }
    if let Ok(sheet) = net.0.get(&format!("/api/v1/sheet?id={uid}")) {
        ui.sheet = sheet;
    }
    map.raw = state;
    map.dirty = true;
}

fn try_login(session: &mut SessionState, map: &mut MapState, ui: &mut UiState, net: &Net) {
    match net.0.login(&session.username, &session.password) {
        Ok(payload) => {
            session.status = payload
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("ok")
                .to_string();
            session.needs_character = session.status == "character_selection_required";
            session.role = payload
                .get("role")
                .and_then(|v| v.as_array())
                .map(|rows| {
                    rows.iter()
                        .filter_map(|v| v.as_str().map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            session.logged_in = !session.needs_character;
            session.error.clear();
            session.password.clear();
            if session.needs_character {
                if let Ok(choices) = net.0.get("/api/v1/character_selection") {
                    ui.character_choices = choices;
                }
            } else {
                refresh_map(&net.0, map);
                refresh_chrome(&net.0, ui);
            }
        }
        Err(err) => session.error = err.to_string(),
    }
}

fn character_select_card(
    ui: &mut egui::Ui,
    session: &mut SessionState,
    map: &mut MapState,
    chrome: &mut UiState,
    net: &Net,
) {
    card_frame().show(ui, |ui| {
        ui.set_width(420.0);
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new("Choose a character")
                    .font(theme::title_font(26.0))
                    .color(GOLD),
            );
            ui.label(
                egui::RichText::new(format!("Signed in as {}", session.username))
                    .color(MUTED)
                    .size(13.0),
            );
        });
        ui.add_space(12.0);
        let players = chrome
            .character_choices
            .get("player_characters")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if players.is_empty() {
            ui.label(egui::RichText::new("No characters are available for this account.").color(MUTED));
        }
        for row in players {
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("Adventurer").to_string();
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(&name).color(PARCHMENT))
                        .fill(PANEL_RAISED)
                        .min_size(egui::vec2(ui.available_width(), 36.0)),
                )
                .clicked()
            {
                match net.0.post("/api/v1/select_character", json!({"character": name})) {
                    Ok(_) => {
                        session.needs_character = false;
                        session.logged_in = true;
                        session.error.clear();
                        refresh_map(&net.0, map);
                        refresh_chrome(&net.0, chrome);
                    }
                    Err(err) => session.error = err.to_string(),
                }
            }
        }
        if !session.error.is_empty() {
            ui.add_space(8.0);
            ui.colored_label(DANGER, friendly_error(&session.error));
        }
        ui.add_space(8.0);
        if ui.button("Back to login").clicked() {
            let _ = net.0.logout();
            session.needs_character = false;
            session.logged_in = false;
        }
    });
}

fn draw_top_bar(
    viewport_ui: &mut egui::Ui,
    session: &mut SessionState,
    map: &mut MapState,
    ui: &mut UiState,
    net: &Net,
) {
    egui::Panel::top("top")
        .frame(egui::Frame::NONE.fill(PANEL).inner_margin(egui::Margin::symmetric(12, 8)))
        .show(viewport_ui, |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                ui_panel.label(
                    egui::RichText::new("NATURAL 20")
                        .font(theme::title_font(18.0))
                        .color(GOLD),
                );
                ui_panel.separator();
                ui_panel.label(
                    egui::RichText::new(format!(
                        "{}  ·  {}",
                        session.username,
                        if session.role.is_empty() {
                            "player".into()
                        } else {
                            session.role.join(", ")
                        }
                    ))
                    .color(PARCHMENT),
                );
                ui_panel.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui_panel| {
                    if ui_panel.button("Log out").clicked() {
                        let _ = net.0.logout();
                        session.logged_in = false;
                        session.needs_character = false;
                        session.role.clear();
                        map.raw = Value::Null;
                        map.dirty = true;
                        map.selected_uid = None;
                    }
                    if session.is_dm() && ui_panel.button("Start battle").clicked() {
                        let _ = net.0.post("/api/v1/start", json!({}));
                    }
                    if ui_panel
                        .add(egui::Button::new(egui::RichText::new("End turn").color(INK)).fill(GOLD))
                        .clicked()
                    {
                        let _ = net.0.post("/api/v1/end_turn", json!({}));
                        refresh_map(&net.0, map);
                        refresh_chrome(&net.0, ui);
                    }
                    if ui_panel.button("Refresh").clicked() {
                        refresh_map(&net.0, map);
                        refresh_chrome(&net.0, ui);
                    }
                });
            });
            ui_panel.add_space(4.0);
            ui_panel.horizontal_wrapped(|ui_panel| {
                nav_toggle(ui_panel, "Combat log", &mut ui.show_log);
                nav_toggle(ui_panel, "Sheet", &mut ui.show_sheet);
                nav_toggle(ui_panel, "Talk", &mut ui.show_chat);
                nav_toggle(ui_panel, "Notebook", &mut ui.show_notebook);
                nav_toggle(ui_panel, "Builder", &mut ui.show_builder);
                nav_toggle(ui_panel, "Merchant", &mut ui.show_merchant);
                if session.is_dm() {
                    nav_toggle(ui_panel, "DM", &mut ui.show_dm);
                    nav_toggle(ui_panel, "Edit", &mut ui.show_edit);
                }
            });
        });
}

fn draw_action_bar(
    ctx: &egui::Context,
    contexts: &mut EguiContexts,
    images: &mut Assets<Image>,
    viewport_ui: &mut egui::Ui,
    map: &MapState,
    ui: &mut UiState,
    net: &Net,
) {
    if ui.action_tab.is_empty() {
        ui.action_tab = std::env::var("N20_NATIVE_ACTION_TAB").unwrap_or_else(|_| "common".into());
    }
    if ui.spell_level.is_empty() {
        ui.spell_level = "0".into();
    }
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        ui.pending_action = None;
        ui.target_preview = Value::Null;
    }

    egui::Panel::bottom("actions")
        .frame(
            egui::Frame::NONE
                .fill(PANEL)
                .stroke(egui::Stroke::new(1.0, theme::LINE))
                .inner_margin(egui::Margin::symmetric(12, 8)),
        )
        .show(viewport_ui, |ui_panel| {
            if map.selected_uid.is_none() {
                ui_panel.horizontal(|ui_panel| {
                    ui_panel.label(egui::RichText::new("Actions").font(theme::title_font(16.0)).color(GOLD));
                    ui_panel.label(
                        egui::RichText::new("Select a token to ready that creature's actions.")
                            .color(MUTED)
                            .size(13.0),
                    );
                });
                return;
            }

            draw_action_header(ui_panel, map, ui);
            ui_panel.add_space(6.0);
            draw_action_tabs(ui_panel, ui);
            ui_panel.add_space(6.0);

            match ui.action_tab.as_str() {
                "spells" => draw_spell_flyout(ui_panel, contexts, images, map, ui, net),
                "items" => draw_item_flyout(ui_panel, contexts, images, map, ui, net),
                "actions" => draw_action_tiles(
                    ui_panel,
                    contexts,
                    images,
                    map,
                    ui,
                    net,
                    ui.actions.get("combat_actions").cloned(),
                ),
                "interact" => draw_action_tiles(
                    ui_panel,
                    contexts,
                    images,
                    map,
                    ui,
                    net,
                    ui.actions.get("interact_actions").cloned(),
                ),
                _ => draw_action_tiles(
                    ui_panel,
                    contexts,
                    images,
                    map,
                    ui,
                    net,
                    ui.actions.get("common_actions").cloned(),
                ),
            }

            draw_pending_prompt(ui_panel, ui, net);
            if let Some(err) = ui.actions.get("error").and_then(|v| v.as_str()) {
                ui_panel.colored_label(DANGER, err);
            }
        });
}

fn draw_action_header(ui: &mut egui::Ui, map: &MapState, ui_state: &mut UiState) {
    let entity = ui_state.actions.get("entity").cloned().unwrap_or(Value::Null);
    let name = entity
        .get("label")
        .or_else(|| entity.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("Selected creature");
    let hp = entity.get("hp").and_then(|v| v.as_i64());
    let max_hp = entity.get("max_hp").and_then(|v| v.as_i64());
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(name).font(theme::title_font(16.0)).color(GOLD));
        if let (Some(hp), Some(max_hp)) = (hp, max_hp) {
            ui.label(egui::RichText::new(format!("{hp} / {max_hp} HP")).color(PARCHMENT).size(13.0));
        }
        let _ = map;
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui_state.actions.get("has_melee_knockout").and_then(|v| v.as_bool()).unwrap_or(false) {
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(egui::RichText::new("Melee").color(MUTED).size(12.0));
                    if ui
                        .selectable_label(!ui_state.knock_unconscious, "Kill")
                        .clicked()
                    {
                        ui_state.knock_unconscious = false;
                    }
                    if ui
                        .selectable_label(ui_state.knock_unconscious, "Knock")
                        .clicked()
                    {
                        ui_state.knock_unconscious = true;
                    }
                });
            }
        });
    });
}

fn draw_action_tabs(ui: &mut egui::Ui, state: &mut UiState) {
    let tabs = [
        ("common", "Common", true),
        (
            "actions",
            "Actions",
            has_rows(state.actions.get("combat_actions")),
        ),
        (
            "spells",
            "Spells",
            state
                .actions
                .get("castable_spells_by_level")
                .and_then(|v| v.as_object())
                .map(|rows| !rows.is_empty())
                .unwrap_or(false),
        ),
        ("items", "Items", has_rows(state.actions.get("usable_items"))),
        (
            "interact",
            "Interact",
            has_rows(state.actions.get("interact_actions")),
        ),
    ];
    ui.horizontal(|ui| {
        for (id, label, visible) in tabs {
            if !visible {
                continue;
            }
            let selected = state.action_tab == id;
            let button = egui::Button::new(
                egui::RichText::new(label)
                    .color(if selected { INK } else { PARCHMENT })
                    .strong(),
            )
            .fill(if selected { GOLD } else { PANEL_RAISED })
            .min_size(egui::vec2(78.0, 26.0));
            if ui.add(button).clicked() {
                state.action_tab = id.into();
            }
        }
        ui.label(
            egui::RichText::new("Click a tile, then a target on the map.")
                .color(MUTED)
                .size(12.0),
        );
    });
}

fn has_rows(value: Option<&Value>) -> bool {
    value.and_then(|v| v.as_array()).map(|rows| !rows.is_empty()).unwrap_or(false)
}

fn draw_action_tiles(
    ui: &mut egui::Ui,
    contexts: &mut EguiContexts,
    images: &mut Assets<Image>,
    map: &MapState,
    state: &mut UiState,
    net: &Net,
    actions: Option<Value>,
) {
    let rows = actions.and_then(|v| v.as_array().cloned()).unwrap_or_default();
    if rows.is_empty() {
        ui.label(egui::RichText::new("No actions in this group.").color(MUTED));
        return;
    }
    egui::ScrollArea::horizontal().max_height(86.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            for action in rows {
                let title = short_action_label(&action);
                let tooltip = action
                    .get("label")
                    .or_else(|| action.get("button_label"))
                    .and_then(|v| v.as_str())
                    .unwrap_or(&title)
                    .to_string();
                let disabled = action.get("disabled").and_then(|v| v.as_bool()).unwrap_or(false);
                let bonus = action.get("as_bonus_action").and_then(|v| v.as_bool()).unwrap_or(false);
                let icon = action_icon_path(&action);
                let texture = icon_texture(contexts, images, state, net, &icon);
                if action_tile(ui, &title, &tooltip, texture, bonus, disabled).clicked() && !disabled {
                    begin_action(&net.0, map, state, &action);
                }
            }
        });
    });
}

fn draw_spell_flyout(
    ui: &mut egui::Ui,
    contexts: &mut EguiContexts,
    images: &mut Assets<Image>,
    map: &MapState,
    state: &mut UiState,
    net: &Net,
) {
    let Some(levels) = state.actions.get("castable_spells_by_level").cloned() else {
        ui.label(egui::RichText::new("No spells ready.").color(MUTED));
        return;
    };
    let Some(levels) = levels.as_object() else { return };
    let mut keys: Vec<String> = levels.keys().cloned().collect();
    keys.sort_by_key(|key| key.parse::<i32>().unwrap_or(99));
    if !keys.iter().any(|key| key == &state.spell_level) {
        state.spell_level = keys.first().cloned().unwrap_or_else(|| "0".into());
    }
    ui.horizontal(|ui| {
        for key in &keys {
            let label = if key == "0" {
                "Cantrips".to_string()
            } else {
                format!("Level {key}")
            };
            let selected = state.spell_level == *key;
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(label).color(if selected { INK } else { GOLD_SOFT }))
                        .fill(if selected { GOLD_SOFT } else { PANEL_RAISED }),
                )
                .clicked()
            {
                state.spell_level = key.clone();
            }
        }
    });
    ui.add_space(4.0);
    let spells = levels
        .get(&state.spell_level)
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    egui::ScrollArea::horizontal().max_height(86.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            for spell in spells {
                let spell_id = spell_id(&spell);
                let title = pretty_name(&spell_id);
                let texture = icon_texture(
                    contexts,
                    images,
                    state,
                    net,
                    &format!("/spells/spell_{spell_id}.png"),
                );
                if action_tile(ui, &title, &title, texture, false, false).clicked() {
                    let at_level = state.spell_level.parse::<i32>().unwrap_or(0);
                    begin_action(
                        &net.0,
                        map,
                        state,
                        &json!({"class": "SpellAction", "opts": {"spell": spell_id, "at_level": at_level}}),
                    );
                }
            }
        });
    });
}

fn draw_item_flyout(
    ui: &mut egui::Ui,
    contexts: &mut EguiContexts,
    images: &mut Assets<Image>,
    map: &MapState,
    state: &mut UiState,
    net: &Net,
) {
    let items = state
        .actions
        .get("usable_items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if items.is_empty() {
        ui.label(egui::RichText::new("No usable items.").color(MUTED));
        return;
    }
    egui::ScrollArea::horizontal().max_height(86.0).show(ui, |ui| {
        ui.horizontal(|ui| {
            for item in items {
                let Some(name) = item.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()) else {
                    continue;
                };
                let title = item
                    .get("label")
                    .and_then(|v| v.as_str())
                    .map(pretty_name)
                    .unwrap_or_else(|| pretty_name(&name));
                let image = item.get("image").and_then(|v| v.as_str()).unwrap_or(&name);
                let qty = item.get("qty").and_then(|v| v.as_i64()).unwrap_or(1);
                let tooltip = if qty > 1 {
                    format!("{title}  x{qty}")
                } else {
                    title.clone()
                };
                let texture = icon_texture(
                    contexts,
                    images,
                    state,
                    net,
                    &format!("/assets/items/{image}.png"),
                );
                if action_tile(ui, &title, &tooltip, texture, false, false).clicked() {
                    begin_action(
                        &net.0,
                        map,
                        state,
                        &json!({"class": "UseItemAction", "opts": {"item": name}}),
                    );
                }
            }
        });
    });
}

fn draw_pending_prompt(ui: &mut egui::Ui, state: &mut UiState, net: &Net) {
    let pending_kind = state
        .pending_action
        .as_ref()
        .and_then(|v| v.get("type"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if pending_kind.is_empty() {
        return;
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.colored_label(GOLD_SOFT, pending_hint(&pending_kind));
        if pending_kind == "select_slider" {
            ui.add(egui::Slider::new(&mut state.slider_value, 5.0..=60.0).text("size"));
            if ui.button("Confirm size").clicked() {
                if let Some(mut body) = state.pending_action.clone() {
                    body["opts"]["size"] = json!(state.slider_value as i32);
                    if let Ok(response) = net.0.post("/api/v1/action", body.clone()) {
                        state.pending_action = if response.get("status").and_then(|v| v.as_str()) == Some("ok") {
                            None
                        } else {
                            Some(response)
                        };
                    }
                }
            }
        }
        if pending_kind == "text_input" {
            ui.text_edit_singleline(&mut state.text_input);
            if ui.button("Send").clicked() {
                if let Some(mut body) = state.pending_action.clone() {
                    body["opts"]["message"] = json!(state.text_input.clone());
                    let _ = net.0.post("/api/v1/action", body);
                    state.pending_action = None;
                }
            }
        }
        if ui.button("Cancel").clicked() {
            state.pending_action = None;
        }
    });
}

fn pending_hint(kind: &str) -> String {
    match kind {
        "select_target" | "select_targets" => "Choose a target on the map.".into(),
        "select_square" | "select_empty_space" => "Choose a square on the map.".into(),
        "select_cone" | "select_cube" => "Choose a direction on the map.".into(),
        "select_slider" => "Choose a size, then confirm.".into(),
        "text_input" => "Enter the message text.".into(),
        other => format!("Finish targeting ({other}). Esc cancels."),
    }
}

fn action_tile(
    ui: &mut egui::Ui,
    title: &str,
    tooltip: &str,
    texture: Option<egui::TextureId>,
    bonus: bool,
    disabled: bool,
) -> egui::Response {
    let size = egui::vec2(78.0, 82.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let fill = if disabled {
        egui::Color32::from_rgb(28, 24, 30)
    } else if hovered {
        egui::Color32::from_rgb(78, 60, 28)
    } else {
        PANEL_RAISED
    };
    ui.painter().rect(
        rect,
        8.0,
        fill,
        egui::Stroke::new(1.0, if hovered { GOLD } else { theme::LINE }),
        egui::StrokeKind::Inside,
    );
    let icon_rect = egui::Rect::from_center_size(rect.center_top() + egui::vec2(0.0, 28.0), egui::vec2(44.0, 44.0));
    if let Some(texture) = texture {
        ui.painter().image(
            texture,
            icon_rect,
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
            if disabled {
                egui::Color32::from_gray(120)
            } else {
                egui::Color32::WHITE
            },
        );
    } else {
        ui.painter().text(
            icon_rect.center(),
            egui::Align2::CENTER_CENTER,
            initials(title),
            egui::FontId::proportional(16.0),
            GOLD_SOFT,
        );
    }
    if bonus {
        ui.painter().text(
            rect.left_top() + egui::vec2(6.0, 4.0),
            egui::Align2::LEFT_TOP,
            "B",
            egui::FontId::proportional(10.0),
            GOLD,
        );
    }
    ui.painter().text(
        rect.center_bottom() - egui::vec2(0.0, 8.0),
        egui::Align2::CENTER_BOTTOM,
        truncate_label(title, 13),
        egui::FontId::proportional(10.0),
        if disabled { MUTED } else { PARCHMENT },
    );
    response.on_hover_text(tooltip)
}

fn icon_texture(
    contexts: &mut EguiContexts,
    images: &mut Assets<Image>,
    state: &mut UiState,
    net: &Net,
    path: &str,
) -> Option<egui::TextureId> {
    if path.is_empty() {
        return None;
    }
    if let Some(handle) = state.icons.get(path) {
        if let Some(id) = contexts.image_id(handle.id()) {
            return Some(id);
        }
        return Some(contexts.add_image(EguiTextureHandle::Strong(handle.clone())));
    }
    let bytes = net.0.download(path).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let handle = images.add(Image::from_dynamic(dyn_img, true, RenderAssetUsages::default()));
    let id = contexts.add_image(EguiTextureHandle::Strong(handle.clone()));
    state.icons.insert(path.to_string(), handle);
    Some(id)
}

fn action_icon_path(action: &Value) -> String {
    if let Some(using) = action.get("using").and_then(|v| v.as_str()) {
        return format!("/assets/items/{using}.png");
    }
    let slug = action
        .get("button_image")
        .or_else(|| action.get("action_type"))
        .and_then(|v| v.as_str())
        .unwrap_or("attack");
    format!("/actions/{slug}.png")
}

fn short_action_label(action: &Value) -> String {
    if let Some(using) = action.get("using").and_then(|v| v.as_str()) {
        let mut name = pretty_name(using);
        if action.get("thrown").and_then(|v| v.as_bool()).unwrap_or(false) {
            name.push_str(" Throw");
        }
        return name;
    }
    let raw = action
        .get("button_label")
        .or_else(|| action.get("label"))
        .and_then(|v| v.as_str())
        .unwrap_or("Action");
    let trimmed = raw.split(" -> ").next().unwrap_or(raw);
    pretty_name(trimmed)
}

fn spell_id(spell: &Value) -> String {
    spell
        .as_str()
        .map(|s| s.to_string())
        .or_else(|| {
            spell
                .get("id")
                .or_else(|| spell.get("name"))
                .or_else(|| spell.get("label"))
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| "spell".into())
}

fn pretty_name(raw: &str) -> String {
    raw.replace('_', " ")
        .split_whitespace()
        .map(|word| {
            let mut chars = word.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn truncate_label(label: &str, max_chars: usize) -> String {
    let count = label.chars().count();
    if count <= max_chars {
        label.to_string()
    } else {
        format!("{}…", label.chars().take(max_chars.saturating_sub(1)).collect::<String>())
    }
}

fn initials(label: &str) -> String {
    label
        .split_whitespace()
        .take(2)
        .filter_map(|word| word.chars().next())
        .collect::<String>()
        .to_uppercase()
}

fn draw_turn_panel(viewport_ui: &mut egui::Ui, ui: &UiState, net: &Net) {
    egui::Panel::right("turn")
        .default_size(250.0)
        .frame(egui::Frame::NONE.fill(PANEL).inner_margin(12))
        .show(viewport_ui, |ui_panel| {
            ui_panel.label(egui::RichText::new("Turn order").font(theme::title_font(18.0)).color(GOLD));
            if let Some(round) = ui.turn.get("round").and_then(|v| v.as_i64()) {
                if ui.turn.get("battle").and_then(|v| v.as_bool()).unwrap_or(false) {
                    ui_panel.label(egui::RichText::new(format!("Round {round}")).color(MUTED).size(12.0));
                }
            }
            ui_panel.add_space(6.0);
            if let Some(order) = ui.turn_order.get("order").and_then(|v| v.as_array()) {
                if order.is_empty() {
                    ui_panel.label(egui::RichText::new("No battle in progress.").color(MUTED));
                }
                let current = ui
                    .turn
                    .get("current")
                    .and_then(|v| v.get("uid"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                for row in order {
                    let name = row.get("label").or_else(|| row.get("name")).and_then(|v| v.as_str()).unwrap_or("?");
                    let uid = row.get("uid").and_then(|v| v.as_str()).unwrap_or("");
                    let hp = row.get("hp").and_then(|v| v.as_i64()).unwrap_or(0);
                    let max_hp = row.get("max_hp").and_then(|v| v.as_i64()).unwrap_or(hp.max(1));
                    let active = !current.is_empty() && uid == current;
                    egui::Frame::new()
                        .fill(if active { Color32Ext::ACTIVE } else { PANEL_RAISED })
                        .stroke(egui::Stroke::new(1.0, if active { GOLD } else { theme::LINE }))
                        .corner_radius(6)
                        .inner_margin(8)
                        .show(ui_panel, |ui_panel| {
                            ui_panel.label(egui::RichText::new(name).color(if active { GOLD_SOFT } else { PARCHMENT }));
                            let frac = if max_hp > 0 { hp as f32 / max_hp as f32 } else { 0.0 };
                            ui_panel.add(
                                egui::ProgressBar::new(frac.clamp(0.0, 1.0))
                                    .desired_width(ui_panel.available_width())
                                    .text(format!("{hp} / {max_hp}")),
                            );
                        });
                    ui_panel.add_space(4.0);
                }
            }
            ui_panel.separator();
            if ui.reaction.get("pending").and_then(|v| v.as_bool()).unwrap_or(false) {
                ui_panel.label(egui::RichText::new("Reaction").font(theme::title_font(16.0)).color(GOLD));
                if let Some(options) = ui.reaction.get("options").and_then(|v| v.as_array()) {
                    for option in options {
                        let id = option.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let label = option.get("label").and_then(|v| v.as_str()).unwrap_or(id);
                        if ui_panel.button(label).clicked() {
                            let _ = net.0.post("/api/v1/reaction", json!({"reaction": id}));
                        }
                    }
                }
                if ui_panel.button("Pass").clicked() {
                    let _ = net.0.post("/api/v1/reaction", json!({"reaction": "no-reaction"}));
                }
            }
            if ui.legendary.get("pending").and_then(|v| v.as_bool()).unwrap_or(false) {
                ui_panel.label(egui::RichText::new("Legendary action").color(GOLD));
                ui_panel.label(format!(
                    "{} remaining",
                    ui.legendary.get("remaining").and_then(|v| v.as_i64()).unwrap_or(0)
                ));
                if ui_panel.button("End legendary phase").clicked() {
                    let _ = net.0.post("/api/v1/end_turn", json!({}));
                }
            }
            if ui.bardic.get("pending").and_then(|v| v.as_bool()).unwrap_or(false) {
                ui_panel.label(egui::RichText::new("Bardic Inspiration").color(GOLD));
                if ui_panel.button("Use die").clicked() {
                    let _ = net.0.post("/api/v1/bardic_inspiration", json!({"use": true}));
                }
                if ui_panel.button("Skip").clicked() {
                    let _ = net.0.post("/api/v1/bardic_inspiration", json!({"use": false}));
                }
            }
        });
}

fn draw_tool_windows(
    ctx: &egui::Context,
    map: &mut MapState,
    ui: &mut UiState,
    net: &Net,
    _is_dm: bool,
) {
    if ui.show_log {
        tool_window(ctx, "Combat log", |ui_panel| {
            egui::ScrollArea::vertical().max_height(260.0).show(ui_panel, |ui_panel| {
                if ui.combat_log.is_empty() {
                    ui_panel.label(egui::RichText::new("The table is quiet.").color(MUTED));
                }
                for line in &ui.combat_log {
                    ui_panel.label(line);
                }
            });
        });
    }
    if ui.show_sheet {
        tool_window(ctx, "Sheet", |ui_panel| draw_sheet(ui_panel, &ui.sheet));
    }
    if ui.show_chat {
        tool_window(ctx, "Talk", |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                ui_panel.label("Target");
                ui_panel.text_edit_singleline(&mut ui.talk_target);
            });
            egui::ScrollArea::vertical().max_height(180.0).show(ui_panel, |ui_panel| {
                for line in &ui.chat_log {
                    ui_panel.label(line);
                }
            });
            ui_panel.text_edit_singleline(&mut ui.chat_input);
            if ui_panel.button("Send").clicked() && !ui.chat_input.is_empty() {
                let target = if ui.talk_target.is_empty() {
                    map.selected_uid.clone().unwrap_or_default()
                } else {
                    ui.talk_target.clone()
                };
                let message = ui.chat_input.clone();
                let _ = net.0.post("/api/v1/talk", json!({"entity_id": target, "message": message}));
                ui.chat_log.push(format!("You: {}", message));
                ui.chat_input.clear();
            }
        });
    }
    if ui.show_notebook {
        tool_window(ctx, "Notebook", |ui_panel| {
            if ui_panel.button("Reload").clicked() {
                if let Ok(value) = net.0.get("/api/v1/notebook") {
                    ui.notebook = value;
                }
            }
            draw_value_summary(ui_panel, &ui.notebook);
        });
    }
    if ui.show_builder {
        tool_window(ctx, "Character builder", |ui_panel| {
            if ui_panel.button("Load catalogs").clicked() {
                if let Ok(value) = net.0.get("/api/v1/character_builder") {
                    ui.builder = value;
                }
            }
            draw_value_summary(ui_panel, &ui.builder);
        });
    }
    if ui.show_merchant {
        tool_window(ctx, "Merchant", |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                ui_panel.label("Merchant");
                ui_panel.text_edit_singleline(&mut ui.merchant_uid);
            });
            if ui_panel.button("Open shop").clicked() {
                let buyer = map.selected_uid.clone().unwrap_or_default();
                if let Ok(value) = net.0.get(&format!(
                    "/api/v1/merchant?merchant_uid={}&buyer_uid={}",
                    ui.merchant_uid, buyer
                )) {
                    ui.merchant = value;
                }
            }
            draw_value_summary(ui_panel, &ui.merchant);
        });
    }
    if ui.show_edit {
        tool_window(ctx, "Edit tools", |ui_panel| {
            if ui_panel.button("Toggle edit mode").clicked() {
                let enabled = !ui.edit_session.get("edit_mode").and_then(|v| v.as_bool()).unwrap_or(false);
                let _ = net.0.post("/api/v1/edit/session", json!({"enabled": enabled}));
                if let Ok(value) = net.0.get("/api/v1/edit/session") {
                    ui.edit_session = value;
                }
            }
            if ui_panel.button("Reload elevation").clicked() {
                if let Ok(value) = net.0.get("/api/v1/edit/elevation") {
                    ui.edit_session = value;
                }
            }
            ui_panel.label("Select a square, then raise it from here.");
            if let Some((x, y)) = map.selected_square {
                if ui_panel.button("Raise selected tile +5 ft").clicked() {
                    let _ = net.0.post(
                        "/api/v1/edit/elevation/tiles",
                        json!({"op": "set", "tiles": [{"x": x, "y": y, "elevation": 5}]}),
                    );
                    refresh_map(&net.0, map);
                }
            }
        });
    }
    if ui.show_dm {
        tool_window(ctx, "DM console", |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                if ui_panel.button("Load NPC catalog").clicked() {
                    if let Ok(value) = net.0.get("/api/v1/available_npcs") {
                        ui.dm_npcs = value;
                    }
                }
                if ui_panel.button("Save game").clicked() {
                    let _ = net.0.post("/api/v1/admin/save", json!({}));
                }
                if ui_panel.button("List maps").clicked() {
                    if let Ok(value) = net.0.get("/api/v1/maps") {
                        ui.maps = value;
                    }
                }
            });
            draw_value_summary(ui_panel, &ui.dm_npcs);
            ui_panel.separator();
            draw_value_summary(ui_panel, &ui.maps);
            if let Some((x, y)) = map.selected_square {
                ui_panel.label(format!("Selected square {x},{y}"));
                if ui_panel.button("Spawn first NPC here").clicked() {
                    if let Some(first) = first_npc_type(&ui.dm_npcs) {
                        let _ = net.0.post("/api/v1/spawn_npc", json!({"npc_type": first, "x": x, "y": y}));
                        refresh_map(&net.0, map);
                    }
                }
            }
        });
    }
}

fn draw_sheet(ui: &mut egui::Ui, sheet: &Value) {
    let entity = sheet.get("entity").cloned().unwrap_or(Value::Null);
    let name = entity
        .get("label")
        .or_else(|| entity.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("No character selected");
    ui.label(egui::RichText::new(name).font(theme::title_font(20.0)).color(GOLD));
    let hp = entity.get("hp").and_then(|v| v.as_i64());
    let max_hp = entity.get("max_hp").and_then(|v| v.as_i64());
    if let (Some(hp), Some(max_hp)) = (hp, max_hp) {
        ui.label(format!("HP  {hp} / {max_hp}"));
    }
    if let Some(character) = sheet.get("character") {
        if let Some(ac) = character.get("ac") {
            ui.label(format!("AC  {ac}"));
        }
        if let Some(speed) = character.get("speed") {
            ui.label(format!("Speed  {speed}"));
        }
        if let Some(race) = character.get("race").and_then(|v| v.as_str()) {
            ui.label(format!("Race  {race}"));
        }
        if let Some(classes) = character.get("classes").and_then(|v| v.as_str()) {
            ui.label(classes);
        }
        if let Some(abilities) = character.get("ability").and_then(|v| v.as_object()) {
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                for key in ["str", "dex", "con", "int", "wis", "cha"] {
                    if let Some(score) = abilities.get(key) {
                        ui.label(format!("{} {score}", key.to_uppercase()));
                    }
                }
            });
        }
    }
    if let Some(equipped) = sheet.get("equipped").and_then(|v| v.as_array()) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Equipped").color(GOLD_SOFT));
        for item in equipped {
            ui.label(item_label(item));
        }
    }
    if let Some(inventory) = sheet.get("inventory").and_then(|v| v.as_array()) {
        ui.add_space(8.0);
        ui.label(egui::RichText::new("Inventory").color(GOLD_SOFT));
        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
            for item in inventory {
                ui.label(item_label(item));
            }
        });
    }
}

fn draw_value_summary(ui: &mut egui::Ui, value: &Value) {
    if value.is_null() {
        ui.label(egui::RichText::new("Nothing loaded yet.").color(MUTED));
        return;
    }
    match value {
        Value::Array(rows) => {
            ui.label(format!("{} entries", rows.len()));
            for row in rows.iter().take(24) {
                ui.label(item_label(row));
            }
        }
        Value::Object(map) => {
            for (key, entry) in map.iter().take(16) {
                ui.label(format!("{key}: {}", short_value(entry)));
            }
        }
        other => {
            ui.label(other.to_string());
        }
    }
}

fn item_label(value: &Value) -> String {
    value
        .get("label")
        .or_else(|| value.get("name"))
        .or_else(|| value.get("title"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| short_value(value))
}

fn short_value(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Number(num) => num.to_string(),
        Value::Bool(flag) => flag.to_string(),
        Value::Array(rows) => format!("{} items", rows.len()),
        Value::Object(_) => "…".into(),
        Value::Null => "—".into(),
    }
}

fn tool_window(ctx: &egui::Context, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Window::new(title)
        .default_width(320.0)
        .default_pos([16.0, 108.0])
        .frame(
            egui::Frame::window(ctx.style_of(ctx.theme()).as_ref())
                .fill(PANEL_RAISED)
                .stroke(egui::Stroke::new(1.0, theme::LINE)),
        )
        .show(ctx, add);
}

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL_RAISED)
        .stroke(egui::Stroke::new(1.5, GOLD))
        .corner_radius(12)
        .inner_margin(28)
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 32,
            spread: 0,
            color: egui::Color32::from_black_alpha(140),
        })
}

fn nav_toggle(ui: &mut egui::Ui, label: &str, flag: &mut bool) {
    if ui.selectable_label(*flag, label).clicked() {
        *flag = !*flag;
    }
}

fn friendly_error(raw: &str) -> String {
    if raw.contains("401") || raw.to_lowercase().contains("invalid") {
        "Those credentials were not accepted.".into()
    } else if raw.contains("Connection refused") || raw.contains("error sending request") {
        "The table server is not reachable.".into()
    } else {
        raw.to_string()
    }
}

fn begin_action(client: &crate::net::ApiClient, map: &MapState, ui: &mut UiState, action: &Value) {
    let Some(uid) = map.selected_uid.clone() else { return };
    let class_name = action.get("class").and_then(|v| v.as_str()).unwrap_or("AttackAction");
    let mut opts = action.get("opts").cloned().unwrap_or(json!({}));
    if ui.knock_unconscious {
        opts["knock_unconscious"] = json!(true);
    }
    let body = json!({
        "id": uid,
        "action": class_name,
        "opts": opts,
    });
    match client.post("/api/v1/action", body.clone()) {
        Ok(response) => {
            if response.get("status").and_then(|v| v.as_str()) == Some("ok") {
                ui.pending_action = None;
            } else {
                let mut pending = body;
                if let Some(kind) = response.get("type") {
                    pending["type"] = kind.clone();
                }
                ui.pending_action = Some(pending);
            }
            if let Ok(actions) = client.get(&format!("/api/v1/actions?id={uid}")) {
                ui.actions = actions;
            }
        }
        Err(err) => ui.actions = json!({"error": err.to_string()}),
    }
}

fn refresh_chrome(client: &crate::net::ApiClient, ui: &mut UiState) {
    if let Ok(turn) = client.get("/api/v1/turn") {
        ui.turn = turn;
    }
    if let Ok(order) = client.get("/api/v1/turn_order") {
        ui.turn_order = order;
    }
    if let Ok(log) = client.get("/api/v1/combat-log") {
        ui.combat_log = log
            .get("combat_log")
            .and_then(|v| v.as_array())
            .map(|rows| {
                rows.iter()
                    .filter_map(|row| row.get("message").and_then(|v| v.as_str()).map(|s| s.to_string()))
                    .collect()
            })
            .unwrap_or_default();
    }
    if let Ok(reaction) = client.get("/api/v1/reaction") {
        ui.reaction = reaction;
    }
    if let Ok(legendary) = client.get("/api/v1/legendary") {
        ui.legendary = legendary;
    }
    if let Ok(bardic) = client.get("/api/v1/bardic_inspiration") {
        ui.bardic = bardic;
    }
}

fn first_npc_type(catalog: &Value) -> Option<String> {
    if let Some(arr) = catalog.as_array() {
        return arr.first().and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.get("type").or_else(|| v.get("name")).and_then(|x| x.as_str()).map(|s| s.to_string()))
        });
    }
    if let Some(arr) = catalog.get("npcs").and_then(|v| v.as_array()) {
        return arr.first().and_then(|v| {
            v.as_str()
                .map(|s| s.to_string())
                .or_else(|| v.get("type").or_else(|| v.get("name")).and_then(|x| x.as_str()).map(|s| s.to_string()))
        });
    }
    None
}

struct Color32Ext;
impl Color32Ext {
    const ACTIVE: egui::Color32 = egui::Color32::from_rgb(58, 46, 24);
}

pub fn poll_events(
    time: Res<Time>,
    net: Res<Net>,
    session: Res<SessionState>,
    mut map: ResMut<MapState>,
    mut ui: ResMut<UiState>,
) {
    if !session.logged_in {
        return;
    }
    ui.last_poll += time.delta_secs();
    if ui.last_poll < 0.35 {
        return;
    }
    ui.last_poll = 0.0;
    if let Ok(payload) = net.0.get(&format!("/api/v1/events?after={}", ui.events_after)) {
        if let Some(next) = payload.get("next").and_then(|v| v.as_i64()) {
            ui.events_after = next;
        }
        let mut refresh = false;
        if let Some(events) = payload.get("events").and_then(|v| v.as_array()) {
            for event in events {
                let inner = event.get("payload").cloned().unwrap_or(Value::Null);
                let kind = inner.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if matches!(kind, "refresh_map" | "refresh_tiles" | "move" | "turn" | "initiative" | "reaction") {
                    refresh = true;
                }
                if kind == "conversation" {
                    if let Some(message) = inner.get("message").and_then(|v| v.as_str()) {
                        ui.chat_log.push(message.to_string());
                    }
                }
            }
        }
        if refresh {
            refresh_map(&net.0, &mut map);
            refresh_chrome(&net.0, &mut ui);
        }
    }
}
