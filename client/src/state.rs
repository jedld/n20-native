use bevy::prelude::*;
use serde_json::Value;
use std::collections::HashMap;

use crate::net::ApiClient;

#[derive(Resource, Clone)]
pub struct ServerUrl(pub String);

#[derive(Resource, Clone)]
pub struct Net(pub ApiClient);

#[derive(Resource, Default)]
pub struct SessionState {
    pub logged_in: bool,
    pub username: String,
    pub password: String,
    pub role: Vec<String>,
    pub status: String,
    pub error: String,
    pub needs_character: bool,
}

impl SessionState {
    pub fn is_dm(&self) -> bool {
        self.role.iter().any(|r| r == "dm")
    }
}

#[derive(Resource, Default)]
pub struct MapState {
    pub raw: Value,
    pub dirty: bool,
    pub selected_uid: Option<String>,
    pub selected_square: Option<(i32, i32)>,
    pub path: Vec<[i32; 2]>,
    pub hover: Option<(i32, i32)>,
    pub target_squares: Vec<(i32, i32)>,
    pub floor_texture: Option<Handle<Image>>,
    pub floor_texture_key: String,
    pub fitted_map: String,
}

#[derive(Resource, Default)]
pub struct UiState {
    pub actions: Value,
    pub turn: Value,
    pub turn_order: Value,
    pub combat_log: Vec<String>,
    pub reaction: Value,
    pub sheet: Value,
    pub session: Value,
    pub chat_log: Vec<String>,
    pub chat_input: String,
    pub talk_target: String,
    pub notebook: Value,
    pub merchant: Value,
    pub builder: Value,
    pub dm_npcs: Value,
    pub maps: Value,
    pub portraits: Value,
    pub events_after: i64,
    pub show_sheet: bool,
    pub show_log: bool,
    pub show_dm: bool,
    pub show_chat: bool,
    pub show_notebook: bool,
    pub show_builder: bool,
    pub show_merchant: bool,
    pub pending_action: Option<Value>,
    pub knock_unconscious: bool,
    pub character_choices: Value,
    pub show_edit: bool,
    pub merchant_uid: String,
    pub target_preview: Value,
    pub legendary: Value,
    pub bardic: Value,
    pub slider_value: f32,
    pub text_input: String,
    pub last_poll: f32,
    pub edit_session: Value,
    pub theme_ready: bool,
    pub action_tab: String,
    pub spell_level: String,
    pub icons: HashMap<String, Handle<Image>>,
}

#[derive(Component)]
pub struct BoardRoot;

#[derive(Component)]
pub struct TokenMarker {
    pub uid: String,
}

#[derive(Component)]
pub struct TileMarker {
    pub x: i32,
    pub y: i32,
}

#[derive(Component)]
pub struct OrbitCamera {
    pub yaw: f32,
    pub pitch: f32,
    pub distance: f32,
    pub focus: Vec3,
}
