mod camera;
mod net;
mod scene;
mod state;
mod theme;
mod ui;

use bevy::asset::{AssetPlugin, UnapprovedPathMode};
use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::window::WindowResolution;
use bevy_egui::{EguiPlugin, EguiPrimaryContextPass};

use crate::camera::orbit_camera;
use crate::net::ApiClient;
use crate::scene::{confirm_move, fit_figures, pick_tile, rebuild_board};
use crate::state::{MapState, Net, OrbitCamera, ServerUrl, SessionState, UiState};
use crate::ui::{autologin_from_env, draw_ui, poll_events};

fn main() {
    let server = parse_server();
    let client = ApiClient::new(server.clone());
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Natural20 Native".into(),
                        resolution: WindowResolution::new(1440, 900),
                        ..default()
                    }),
                    ..default()
                })
                .set(AssetPlugin {
                    unapproved_path_mode: UnapprovedPathMode::Allow,
                    ..default()
                }),
        )
        .add_plugins(EguiPlugin::default())
        .insert_resource(ServerUrl(server))
        .insert_resource(Net(client))
        .insert_resource(SessionState::default())
        .insert_resource(MapState::default())
        .insert_resource(UiState {
            show_log: true,
            ..default()
        })
        .insert_resource(CaptureState::default())
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                orbit_camera,
                pick_tile,
                confirm_move,
                rebuild_board,
                fit_figures,
                poll_events,
                autologin_from_env,
                capture_frames,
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

#[derive(Resource, Default)]
struct CaptureState {
    frames: u32,
    login_saved: bool,
    play_saved: bool,
}

fn capture_frames(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    session: Res<SessionState>,
    map: Res<MapState>,
    ui: Res<UiState>,
    mut capture: ResMut<CaptureState>,
) {
    capture.frames = capture.frames.saturating_add(1);
    if keys.just_pressed(KeyCode::F12) {
        let path = std::env::var("N20_NATIVE_SCREENSHOT_DIR")
            .unwrap_or_else(|_| ".".into());
        let _ = std::fs::create_dir_all(&path);
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{path}/n20-native.png")));
    }
    let Ok(dir) = std::env::var("N20_NATIVE_SCREENSHOT_DIR") else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    if !capture.login_saved && ui.theme_ready && !session.logged_in && capture.frames > 20 {
        capture.login_saved = true;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{dir}/login.png")));
    }
    if !capture.play_saved && session.logged_in && !map.raw.is_null() && capture.frames > 90 {
        capture.play_saved = true;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(format!("{dir}/play.png")));
    }
}

fn setup(mut commands: Commands) {
    commands.insert_resource(ClearColor(Color::srgb(0.05, 0.04, 0.07)));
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
