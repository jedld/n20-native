use bevy::prelude::*;
use bevy_egui::{egui, EguiContexts};
use serde_json::{json, Value};

use crate::scene::refresh_map;
use crate::state::{MapState, Net, SessionState, UiState};

pub fn draw_ui(
    mut contexts: EguiContexts,
    mut session: ResMut<SessionState>,
    mut map: ResMut<MapState>,
    mut ui: ResMut<UiState>,
    net: Res<Net>,
) {
    let Ok(ctx) = contexts.ctx_mut() else { return };
    let mut viewport_ui = egui::Ui::new(
        ctx.clone(),
        "viewport".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );

    if !session.logged_in {
        egui::CentralPanel::default().show(&mut viewport_ui, |ui_panel| {
            ui_panel.vertical_centered(|ui_panel| {
                ui_panel.add_space(80.0);
                ui_panel.heading("Natural20");
                ui_panel.label("Native tabletop");
                ui_panel.add_space(16.0);
                ui_panel.horizontal(|ui_panel| {
                    ui_panel.label("Username");
                    ui_panel.text_edit_singleline(&mut session.username);
                });
                ui_panel.horizontal(|ui_panel| {
                    ui_panel.label("Password");
                    ui_panel.add(egui::TextEdit::singleline(&mut session.password).password(true));
                });
                if ui_panel.button("Login").clicked() {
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
                            if session.needs_character {
                                if let Ok(choices) = net.0.get("/api/v1/character_selection") {
                                    ui.character_choices = choices;
                                }
                            } else {
                                refresh_map(&net.0, &mut map);
                                refresh_chrome(&net.0, &mut ui);
                            }
                        }
                        Err(err) => session.error = err.to_string(),
                    }
                }
                if !session.error.is_empty() {
                    ui_panel.colored_label(egui::Color32::LIGHT_RED, &session.error);
                }
            });
        });
        if session.needs_character {
            character_select(ctx, &mut session, &mut map, &mut ui, &net);
        }
        return;
    }

    egui::Panel::top("top").show(&mut viewport_ui, |ui_panel| {
        ui_panel.horizontal(|ui_panel| {
            ui_panel.label(format!("{} ({})", session.username, session.role.join(",")));
            if ui_panel.button("Refresh").clicked() {
                refresh_map(&net.0, &mut map);
                refresh_chrome(&net.0, &mut ui);
            }
            ui_panel.checkbox(&mut ui.show_log, "Combat log");
            ui_panel.checkbox(&mut ui.show_sheet, "Sheet");
            ui_panel.checkbox(&mut ui.show_chat, "Chat");
            ui_panel.checkbox(&mut ui.show_notebook, "Notebook");
            ui_panel.checkbox(&mut ui.show_builder, "Builder");
            ui_panel.checkbox(&mut ui.show_merchant, "Merchant");
            if session.is_dm() {
                ui_panel.checkbox(&mut ui.show_dm, "DM");
                ui_panel.checkbox(&mut ui.show_edit, "Edit");
            }
            if ui_panel.button("End turn").clicked() {
                let _ = net.0.post("/api/v1/end_turn", json!({}));
                refresh_map(&net.0, &mut map);
                refresh_chrome(&net.0, &mut ui);
            }
            if session.is_dm() && ui_panel.button("Start battle").clicked() {
                let _ = net.0.post("/api/v1/start", json!({}));
            }
        });
    });

    egui::Panel::bottom("actions").show(&mut viewport_ui, |ui_panel| {
        ui_panel.label("Action bar  —  click a token, then an action. Click a square to path; Enter/Space confirms move.");
        ui_panel.checkbox(&mut ui.knock_unconscious, "Knock unconscious");
        ui_panel.horizontal_wrapped(|ui_panel| {
            let mut buttons = Vec::new();
            for key in ["common_actions", "combat_actions", "interact_actions"] {
                if let Some(actions) = ui.actions.get(key).and_then(|v| v.as_array()) {
                    for action in actions {
                        let label = action
                            .get("button_label")
                            .or_else(|| action.get("label"))
                            .and_then(|v| v.as_str())
                            .unwrap_or("Action")
                            .to_string();
                        buttons.push((label, action.clone()));
                    }
                }
            }
            for (label, action) in buttons {
                if ui_panel.button(label).clicked() {
                    begin_action(&net.0, &map, &mut ui, &action);
                }
            }
            let mut spells = Vec::new();
            if let Some(levels) = ui.actions.get("castable_spells_by_level").and_then(|v| v.as_object()) {
                for (_level, rows) in levels {
                    if let Some(rows) = rows.as_array() {
                        for spell in rows {
                            let name = spell
                                .get("label")
                                .or_else(|| spell.get("name"))
                                .or_else(|| spell.get("id"))
                                .and_then(|v| v.as_str())
                                .unwrap_or("Spell")
                                .to_string();
                            let spell_id = spell
                                .get("id")
                                .or_else(|| spell.get("name"))
                                .and_then(|v| v.as_str())
                                .unwrap_or(&name)
                                .to_string();
                            spells.push((name, spell_id));
                        }
                    }
                }
            }
            for (name, spell_id) in spells {
                if ui_panel.button(format!("Cast {name}")).clicked() {
                    begin_action(
                        &net.0,
                        &map,
                        &mut ui,
                        &json!({"class": "SpellAction", "opts": {"spell": spell_id}}),
                    );
                }
            }
            let item_names: Vec<String> = ui
                .actions
                .get("usable_items")
                .and_then(|v| v.as_array())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.get("name").and_then(|v| v.as_str()).map(|s| s.to_string()))
                        .collect()
                })
                .unwrap_or_default();
            for name in item_names {
                if ui_panel.button(format!("Use {name}")).clicked() {
                    begin_action(
                        &net.0,
                        &map,
                        &mut ui,
                        &json!({"class": "UseItemAction", "opts": {"item": name}}),
                    );
                }
            }
        });
        let pending_kind = ui
            .pending_action
            .as_ref()
            .and_then(|v| v.get("type"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if pending_kind == "select_slider" {
            ui_panel.add(egui::Slider::new(&mut ui.slider_value, 5.0..=60.0).text("size"));
            if ui_panel.button("Confirm size").clicked() {
                if let Some(mut body) = ui.pending_action.clone() {
                    body["opts"]["size"] = json!(ui.slider_value as i32);
                    if let Ok(response) = net.0.post("/api/v1/action", body.clone()) {
                        ui.pending_action = if response.get("status").and_then(|v| v.as_str()) == Some("ok") {
                            None
                        } else {
                            Some(response)
                        };
                    }
                }
            }
        }
        if pending_kind == "text_input" {
            ui_panel.text_edit_singleline(&mut ui.text_input);
            if ui_panel.button("Send text").clicked() {
                if let Some(mut body) = ui.pending_action.clone() {
                    body["opts"]["message"] = json!(ui.text_input.clone());
                    let _ = net.0.post("/api/v1/action", body);
                    ui.pending_action = None;
                }
            }
        }
        if let Some(pending) = &ui.pending_action {
            ui_panel.label(format!("Targeting: {}", pending));
        }
        if let Some(err) = ui.actions.get("error").and_then(|v| v.as_str()) {
            ui_panel.colored_label(egui::Color32::LIGHT_RED, err);
        }
    });

    egui::Panel::right("turn").default_size(240.0).show(&mut viewport_ui, |ui_panel| {
        ui_panel.heading("Turn order");
        if let Some(order) = ui.turn_order.get("order").and_then(|v| v.as_array()) {
            for row in order {
                let name = row.get("label").or_else(|| row.get("name")).and_then(|v| v.as_str()).unwrap_or("?");
                let hp = row.get("hp").and_then(|v| v.as_i64()).unwrap_or(0);
                ui_panel.label(format!("{name}  {hp} hp"));
            }
        }
        ui_panel.separator();
        if ui.reaction.get("pending").and_then(|v| v.as_bool()).unwrap_or(false) {
            ui_panel.heading("Reaction");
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
            ui_panel.heading("Legendary action");
            ui_panel.label(format!(
                "{} remaining",
                ui.legendary.get("remaining").and_then(|v| v.as_i64()).unwrap_or(0)
            ));
            if ui_panel.button("End legendary phase").clicked() {
                let _ = net.0.post("/api/v1/end_turn", json!({}));
            }
        }
        if ui.bardic.get("pending").and_then(|v| v.as_bool()).unwrap_or(false) {
            ui_panel.heading("Bardic Inspiration");
            if ui_panel.button("Use die").clicked() {
                let _ = net.0.post("/api/v1/bardic_inspiration", json!({"use": true}));
            }
            if ui_panel.button("Skip").clicked() {
                let _ = net.0.post("/api/v1/bardic_inspiration", json!({"use": false}));
            }
        }
    });

    if ui.show_log {
        egui::Window::new("Combat log").show(ctx, |ui_panel| {
            egui::ScrollArea::vertical().max_height(240.0).show(ui_panel, |ui_panel| {
                for line in &ui.combat_log {
                    ui_panel.label(line);
                }
            });
        });
    }
    if ui.show_sheet {
        egui::Window::new("Sheet").show(ctx, |ui_panel| {
            ui_panel.monospace(serde_json::to_string_pretty(&ui.sheet).unwrap_or_default());
        });
    }
    if ui.show_chat {
        egui::Window::new("Chat").show(ctx, |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                ui_panel.label("Target uid");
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
                let _ = net.0.post(
                    "/api/v1/talk",
                    json!({"entity_id": target, "message": message}),
                );
                ui.chat_log.push(format!("You: {}", message));
                ui.chat_input.clear();
            }
        });
    }
    if ui.show_notebook {
        egui::Window::new("Notebook").show(ctx, |ui_panel| {
            if ui_panel.button("Reload").clicked() {
                if let Ok(value) = net.0.get("/api/v1/notebook") {
                    ui.notebook = value;
                }
            }
            ui_panel.monospace(serde_json::to_string_pretty(&ui.notebook).unwrap_or_default());
        });
    }
    if ui.show_builder {
        egui::Window::new("Character builder").show(ctx, |ui_panel| {
            if ui_panel.button("Load catalogs").clicked() {
                if let Ok(value) = net.0.get("/api/v1/character_builder") {
                    ui.builder = value;
                }
            }
            ui_panel.monospace(serde_json::to_string_pretty(&ui.builder).unwrap_or_default());
        });
    }
    if ui.show_merchant {
        egui::Window::new("Merchant").show(ctx, |ui_panel| {
            ui_panel.horizontal(|ui_panel| {
                ui_panel.label("Merchant uid");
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
            ui_panel.monospace(serde_json::to_string_pretty(&ui.merchant).unwrap_or_default());
        });
    }
    if ui.show_edit {
        egui::Window::new("Edit tools").show(ctx, |ui_panel| {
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
            ui_panel.label("Select a square, then paint elevation from the DM tools.");
            ui_panel.monospace(serde_json::to_string_pretty(&ui.edit_session).unwrap_or_default());
            if let Some((x, y)) = map.selected_square {
                if ui_panel.button("Raise selected tile +5 ft").clicked() {
                    let _ = net.0.post(
                        "/api/v1/edit/elevation/tiles",
                        json!({"op": "set", "tiles": [{"x": x, "y": y, "elevation": 5}]}),
                    );
                    refresh_map(&net.0, &mut map);
                }
            }
        });
    }
    if ui.show_dm {
        egui::Window::new("DM console").default_width(360.0).show(ctx, |ui_panel| {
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
            ui_panel.monospace(serde_json::to_string_pretty(&ui.dm_npcs).unwrap_or_default());
            ui_panel.separator();
            ui_panel.monospace(serde_json::to_string_pretty(&ui.maps).unwrap_or_default());
            if let Some((x, y)) = map.selected_square {
                ui_panel.label(format!("Selected square {x},{y}"));
                if ui_panel.button("Spawn first NPC here").clicked() {
                    if let Some(first) = first_npc_type(&ui.dm_npcs) {
                        let _ = net.0.post(
                            "/api/v1/spawn_npc",
                            json!({"npc_type": first, "x": x, "y": y}),
                        );
                        refresh_map(&net.0, &mut map);
                    }
                }
            }
        });
    }
}

fn character_select(
    ctx: &egui::Context,
    session: &mut SessionState,
    map: &mut MapState,
    ui: &mut UiState,
    net: &Net,
) {
    egui::Window::new("Choose a character").show(ctx, |ui_panel| {
        let players = ui
            .character_choices
            .get("player_characters")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for row in players {
            let name = row.get("name").and_then(|v| v.as_str()).unwrap_or("?").to_string();
            if ui_panel.button(&name).clicked() {
                match net.0.post("/api/v1/select_character", json!({"character": name})) {
                    Ok(_) => {
                        session.needs_character = false;
                        session.logged_in = true;
                        refresh_map(&net.0, map);
                        refresh_chrome(&net.0, ui);
                    }
                    Err(err) => session.error = err.to_string(),
                }
            }
        }
    });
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
