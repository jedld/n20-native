mod camera;
mod net;
mod scene;
mod state;
mod ui;

use bevy::prelude::*;
use bevy::window::WindowResolution;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};

use crate::camera::orbit_camera;
use crate::net::ApiClient;
use crate::scene::{confirm_move, pick_tile, rebuild_board};
use crate::state::{MapState, Net, OrbitCamera, ServerUrl, SessionState, UiState};
use crate::ui::{draw_ui, poll_events};

fn main() {
    let server = parse_server();
    let client = ApiClient::new(server.clone());
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "Natural20 Native".into(),
                resolution: WindowResolution::new(1440, 900),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(EguiPlugin::default())
        .insert_resource(ServerUrl(server))
        .insert_resource(Net(client))
        .insert_resource(SessionState {
            username: "dm".into(),
            password: "admin".into(),
            ..default()
        })
        .insert_resource(MapState::default())
        .insert_resource(UiState {
            show_log: true,
            ..default()
        })
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                orbit_camera,
                pick_tile,
                confirm_move,
                rebuild_board,
                poll_events,
            ),
        )
        .add_systems(EguiPrimaryContextPass, draw_ui)
        .run();
}

fn parse_server() -> String {
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--server" {
            if let Some(value) = args.next() {
                return value;
            }
        }
    }
    std::env::var("N20_NATIVE_SERVER").unwrap_or_else(|_| "http://127.0.0.1:5002".into())
}

fn setup(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(8.0, 12.0, 18.0).looking_at(Vec3::new(8.0, 0.0, 8.0), Vec3::Y),
        OrbitCamera {
            yaw: 0.6,
            pitch: 0.9,
            distance: 22.0,
            focus: Vec3::new(8.0, 0.0, 8.0),
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 12_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(12.0, 18.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.insert_resource(GlobalAmbientLight {
        color: Color::WHITE,
        brightness: 200.0,
        affects_lightmapped_meshes: true,
    });
}
