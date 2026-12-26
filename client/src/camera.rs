use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;

use crate::state::OrbitCamera;

pub fn orbit_camera(
    mut motion: MessageReader<MouseMotion>,
    mut wheel: MessageReader<MouseWheel>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut query: Query<(&mut Transform, &mut OrbitCamera)>,
) {
    let mut delta = Vec2::ZERO;
    for event in motion.read() {
        delta += event.delta;
    }
    let mut zoom = 0.0;
    for event in wheel.read() {
        zoom += event.y;
    }
    for (mut transform, mut orbit) in query.iter_mut() {
        if buttons.pressed(MouseButton::Right) {
            orbit.yaw -= delta.x * 0.005;
            orbit.pitch = (orbit.pitch - delta.y * 0.005).clamp(0.15, 1.45);
        }
        if buttons.pressed(MouseButton::Middle) || buttons.pressed(MouseButton::Left) && buttons.pressed(MouseButton::Right) {
            let right = transform.right();
            let forward = Vec3::new(transform.forward().x, 0.0, transform.forward().z).normalize_or_zero();
            orbit.focus -= right * delta.x * 0.02;
            orbit.focus += forward * delta.y * 0.02;
        }
        if zoom.abs() > 0.0_f32 {
            orbit.distance = (orbit.distance - zoom * 0.8).clamp(4.0, 60.0);
        }
        let rot = Quat::from_euler(EulerRot::YXZ, orbit.yaw, -orbit.pitch, 0.0);
        transform.translation = orbit.focus + rot * Vec3::new(0.0, 0.0, orbit.distance);
        transform.look_at(orbit.focus, Vec3::Y);
    }
}
