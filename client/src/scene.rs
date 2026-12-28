use bevy::asset::RenderAssetUsages;
use bevy::camera::primitives::Aabb;
use bevy::gltf::GltfAssetLabel;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;

use crate::state::{BoardRoot, MapState, TileMarker, TokenMarker};

const CELL: f32 = 1.0;
const WALL_HEIGHT: f32 = 1.6;

#[derive(Component)]
pub struct FigureFit {
    pub height: f32,
    pub ground_y: f32,
    pub done: bool,
}

pub fn rebuild_board(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    asset_server: Res<AssetServer>,
    mut map: ResMut<MapState>,
    net: Res<crate::state::Net>,
    existing: Query<Entity, With<BoardRoot>>,
    mut cameras: Query<&mut crate::state::OrbitCamera>,
) {
    if !map.dirty {
        return;
    }
    map.dirty = false;
    for entity in existing.iter() {
        commands.entity(entity).despawn();
    }
    if map.raw.is_null() {
        map.fitted_map.clear();
        return;
    }

    let root = commands
        .spawn((Transform::default(), Visibility::default(), BoardRoot))
        .id();

    let tiles = map.raw.get("tiles").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let geometry = map.raw.get("geometry").cloned().unwrap_or(Value::Null);
    let entities = map.raw.get("entities").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let objects = map.raw.get("objects").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let lights = map.raw.get("lights").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let darkness = map.raw.get("darkness").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let map_size = map
        .raw
        .get("map")
        .and_then(|m| m.get("size"))
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let map_width = map_size.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let water: HashSet<(i32, i32)> = geometry
        .get("water")
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().map(pair).collect())
        .unwrap_or_default();
    let ramps: HashSet<(i32, i32)> = geometry
        .get("ramp_cells")
        .and_then(|v| v.as_array())
        .map(|rows| rows.iter().map(pair).collect())
        .unwrap_or_default();
    let lava: HashSet<(i32, i32)> = objects
        .iter()
        .filter(|obj| obj.get("kind").and_then(|v| v.as_str()) == Some("lava"))
        .map(pair)
        .collect();
    let preview: HashSet<(i32, i32)> = map
        .target_squares
        .iter()
        .copied()
        .collect();

    let wall_mesh = meshes.add(Cuboid::new(CELL * 0.98, WALL_HEIGHT, CELL * 0.98));
    let thin_mesh = meshes.add(Cuboid::new(CELL * 0.98, WALL_HEIGHT, 0.12));
    let token_mesh = meshes.add(Cylinder::new(0.32, 0.18));
    let fixture_mesh = meshes.add(Cuboid::new(0.45, 0.45, 0.45));

    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.45, 0.42, 0.36),
        perceptual_roughness: 0.9,
        ..default()
    });
    let hidden_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.08, 0.08, 0.1),
        perceptual_roughness: 1.0,
        ..default()
    });
    let wall_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.38, 0.36, 0.34),
        perceptual_roughness: 0.85,
        ..default()
    });
    let token_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.75, 0.22, 0.18),
        ..default()
    });
    let selected_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.82, 0.25),
        ..default()
    });
    let water_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.15, 0.35, 0.7, 0.85),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.2,
        ..default()
    });
    let lava_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.85, 0.28, 0.08),
        emissive: LinearRgba::rgb(0.6, 0.12, 0.02),
        ..default()
    });
    let ramp_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.52, 0.46, 0.32),
        ..default()
    });
    let fixture_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.55, 0.4, 0.22),
        ..default()
    });
    let dark_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.02, 0.02, 0.05, 0.45),
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    let elevation = geometry.get("elevation").cloned().unwrap_or(Value::Null);
    let mut token_textures: HashMap<String, Handle<Image>> = HashMap::new();
    let map_height = map_size.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let map_name = map
        .raw
        .get("map")
        .and_then(|m| m.get("name"))
        .and_then(|v| v.as_str())
        .unwrap_or("map")
        .to_string();
    let fit_key = format!("{map_name}:{map_width}x{map_height}");
    if map_width > 0 && map_height > 0 && map.fitted_map != fit_key {
        map.fitted_map = fit_key;
        if let Ok(mut orbit) = cameras.single_mut() {
            orbit.focus = Vec3::new(map_width as f32 * 0.5, 0.0, map_height as f32 * 0.5);
            orbit.distance = (map_width.max(map_height) as f32) * 0.92 + 8.0;
            orbit.pitch = 1.08;
            orbit.yaw = 0.42;
        }
    }
    let background_url = map
        .raw
        .get("map")
        .and_then(|m| m.get("background"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let floor_texture = load_floor_texture(&net.0, &mut images, &mut map, &background_url);
    let overlay_mesh = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(CELL * 0.48)));
    let path_overlay = materials.add(StandardMaterial {
        base_color: Color::srgba(0.2, 0.7, 0.95, 0.45),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });
    let target_overlay = materials.add(StandardMaterial {
        base_color: Color::srgba(0.85, 0.25, 0.55, 0.42),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    for tile in tiles {
        let x = tile.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = tile.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let los = tile.get("line_of_sight").and_then(|v| v.as_bool()).unwrap_or(true);
        let elev = tile
            .get("elevation_ft")
            .and_then(|v| v.as_f64())
            .or_else(|| elevation_at(&elevation, x, y, map_width))
            .unwrap_or(0.0) as f32
            / 5.0;
        let on_path = map.path.iter().any(|p| p[0] == x && p[1] == y);
        let tile_mesh = meshes.add(floor_tile_mesh(x, y, map_width.max(1), map_height.max(1)));
        let mat = if let Some(texture) = floor_texture.clone() {
            materials.add(StandardMaterial {
                base_color: if !los {
                    Color::srgb(0.22, 0.22, 0.26)
                } else {
                    Color::WHITE
                },
                base_color_texture: Some(texture),
                perceptual_roughness: 0.92,
                unlit: !los,
                cull_mode: None,
                ..default()
            })
        } else if lava.contains(&(x, y)) {
            lava_mat.clone()
        } else if water.contains(&(x, y)) {
            water_mat.clone()
        } else if ramps.contains(&(x, y)) {
            ramp_mat.clone()
        } else if los {
            floor_mat.clone()
        } else {
            hidden_mat.clone()
        };
        let tile_entity = commands
            .spawn((
                Mesh3d(tile_mesh),
                MeshMaterial3d(mat),
                Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.01, (y as f32 + 0.5) * CELL),
                TileMarker { x, y },
            ))
            .id();
        commands.entity(root).add_child(tile_entity);

        if water.contains(&(x, y)) && floor_texture.is_none() {
            let water_entity = commands
                .spawn((
                    Mesh3d(overlay_mesh.clone()),
                    MeshMaterial3d(water_mat.clone()),
                    Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.03, (y as f32 + 0.5) * CELL),
                ))
                .id();
            commands.entity(root).add_child(water_entity);
        } else if water.contains(&(x, y)) {
            let water_entity = commands
                .spawn((
                    Mesh3d(overlay_mesh.clone()),
                    MeshMaterial3d(materials.add(StandardMaterial {
                        base_color: Color::srgba(0.15, 0.35, 0.7, 0.28),
                        alpha_mode: AlphaMode::Blend,
                        perceptual_roughness: 0.2,
                        cull_mode: None,
                        ..default()
                    })),
                    Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.03, (y as f32 + 0.5) * CELL),
                ))
                .id();
            commands.entity(root).add_child(water_entity);
        }
        if preview.contains(&(x, y)) || on_path {
            let overlay = commands
                .spawn((
                    Mesh3d(overlay_mesh.clone()),
                    MeshMaterial3d(if preview.contains(&(x, y)) {
                        target_overlay.clone()
                    } else {
                        path_overlay.clone()
                    }),
                    Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.04, (y as f32 + 0.5) * CELL),
                ))
                .id();
            commands.entity(root).add_child(overlay);
        }
    }

    if let Some(walls) = geometry.get("solid_walls").and_then(|v| v.as_array()) {
        for wall in walls {
            let (x, y) = pair(wall);
            let elev = elevation_at(&elevation, x, y, map_width).unwrap_or(0.0) as f32 / 5.0;
            let wall_entity = commands
                .spawn((
                    Mesh3d(wall_mesh.clone()),
                    MeshMaterial3d(wall_mat.clone()),
                    Transform::from_xyz((x as f32 + 0.5) * CELL, elev + WALL_HEIGHT / 2.0, (y as f32 + 0.5) * CELL),
                ))
                .id();
            commands.entity(root).add_child(wall_entity);
        }
    }

    if let Some(edges) = geometry.get("edge_walls").and_then(|v| v.as_array()) {
        for edge in edges {
            let x = edge.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = edge.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let elev = elevation_at(&elevation, x, y, map_width).unwrap_or(0.0) as f32 / 5.0;
            if let Some(names) = edge.get("edges").and_then(|v| v.as_array()) {
                for name in names {
                    let dir = name.as_str().unwrap_or("");
                    let (dx, dz, rot) = match dir {
                        "n" => (0.0, -0.49, 0.0),
                        "s" => (0.0, 0.49, 0.0),
                        "e" => (0.49, 0.0, std::f32::consts::FRAC_PI_2),
                        "w" => (-0.49, 0.0, std::f32::consts::FRAC_PI_2),
                        _ => continue,
                    };
                    let wall_entity = commands
                        .spawn((
                            Mesh3d(thin_mesh.clone()),
                            MeshMaterial3d(wall_mat.clone()),
                            Transform::from_xyz(
                                (x as f32 + 0.5) * CELL + dx,
                                elev + WALL_HEIGHT / 2.0,
                                (y as f32 + 0.5) * CELL + dz,
                            )
                            .with_rotation(Quat::from_rotation_y(rot)),
                        ))
                        .id();
                    commands.entity(root).add_child(wall_entity);
                }
            }
        }
    }

    if let Some(doors) = geometry.get("doors").and_then(|v| v.as_array()) {
        for door in doors {
            let x = door.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let y = door.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
            let open = door.get("open").and_then(|v| v.as_bool()).unwrap_or(false);
            let elev = elevation_at(&elevation, x, y, map_width).unwrap_or(0.0) as f32 / 5.0;
            let kind = door.get("kind").and_then(|v| v.as_str()).unwrap_or("door");
            let door_mat = materials.add(StandardMaterial {
                base_color: if kind == "window" {
                    Color::srgba(0.55, 0.75, 0.9, 0.55)
                } else if kind == "portcullis" {
                    Color::srgb(0.35, 0.35, 0.38)
                } else if kind == "secret_door" {
                    Color::srgb(0.38, 0.36, 0.34)
                } else if open {
                    Color::srgb(0.35, 0.55, 0.28)
                } else {
                    Color::srgb(0.45, 0.28, 0.12)
                },
                alpha_mode: if kind == "window" { AlphaMode::Blend } else { AlphaMode::Opaque },
                ..default()
            });
            let door_entity = commands
                .spawn((
                    Mesh3d(thin_mesh.clone()),
                    MeshMaterial3d(door_mat),
                    Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.7, (y as f32 + 0.5) * CELL),
                ))
                .id();
            commands.entity(root).add_child(door_entity);
        }
    }

    for object in objects {
        let kind = object.get("kind").and_then(|v| v.as_str()).unwrap_or("");
        if matches!(kind, "lava" | "water" | "") {
            continue;
        }
        let x = object.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = object.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let elev = elevation_at(&elevation, x, y, map_width).unwrap_or(0.0) as f32 / 5.0;
        let fixture = commands
            .spawn((
                Mesh3d(fixture_mesh.clone()),
                MeshMaterial3d(fixture_mat.clone()),
                Transform::from_xyz((x as f32 + 0.5) * CELL, elev + 0.28, (y as f32 + 0.5) * CELL),
            ))
            .id();
        commands.entity(root).add_child(fixture);
    }

    for entity in entities {
        let uid = entity.get("uid").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let x = entity.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = entity.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let flying = entity.get("flying").and_then(|v| v.as_bool()).unwrap_or(false);
        let prone = entity.get("prone").and_then(|v| v.as_bool()).unwrap_or(false);
        let altitude = entity.get("altitude_ft").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32 / 5.0;
        let elev = elevation_at(&elevation, x, y, map_width).unwrap_or(0.0) as f32 / 5.0;
        let selected = map.selected_uid.as_deref() == Some(uid.as_str());
        let mut transform = Transform::from_xyz(
            (x as f32 + 0.5) * CELL,
            elev + if flying { 0.4 + altitude } else if prone { 0.08 } else { 0.2 },
            (y as f32 + 0.5) * CELL,
        );
        if prone {
            transform.rotation = Quat::from_rotation_x(std::f32::consts::FRAC_PI_2);
        }
        let token_name = entity.get("token").and_then(|v| v.as_str()).unwrap_or("");
        let token_mat_handle = if selected {
            selected_mat.clone()
        } else if !token_name.is_empty() {
            let image = token_textures
                .entry(token_name.to_string())
                .or_insert_with(|| load_token_image(&net.0, &mut images, token_name))
                .clone();
            materials.add(StandardMaterial {
                base_color: Color::WHITE,
                base_color_texture: Some(image),
                alpha_mode: AlphaMode::Blend,
                unlit: true,
                ..default()
            })
        } else {
            token_mat.clone()
        };
        let model_src = entity
            .get("model")
            .and_then(|m| m.get("src"))
            .and_then(|v| v.as_str());
        let cached_model = model_src.and_then(|src| cache_model(&net.0, src));
        if cached_model.is_none() {
            let token = commands
                .spawn((
                    Mesh3d(token_mesh.clone()),
                    MeshMaterial3d(token_mat_handle),
                    transform,
                    TokenMarker { uid: uid.clone() },
                ))
                .id();
            commands.entity(root).add_child(token);
        }

        if let Some(local) = cached_model {
            let feet_per_grid = map
                .raw
                .get("map")
                .and_then(|m| m.get("feet_per_grid"))
                .and_then(|v| v.as_f64())
                .unwrap_or(5.0) as f32;
            let height_ft = entity
                .get("model")
                .and_then(|m| m.get("height"))
                .and_then(|v| v.as_f64())
                .unwrap_or(6.0) as f32;
            let figure = commands
                .spawn((
                    WorldAssetRoot(asset_server.load(
                        GltfAssetLabel::Scene(0).from_asset(local),
                    )),
                    Transform::from_xyz(
                        (x as f32 + 0.5) * CELL,
                        elev + if flying { altitude } else { 0.0 },
                        (y as f32 + 0.5) * CELL,
                    ),
                    TokenMarker { uid: uid.clone() },
                    FigureFit {
                        height: (height_ft / feet_per_grid.max(0.1)).max(0.4),
                        ground_y: elev + if flying { altitude } else { 0.0 },
                        done: false,
                    },
                ))
                .id();
            commands.entity(root).add_child(figure);
        }

        let name = entity.get("name").and_then(|v| v.as_str()).unwrap_or("");
        if !name.is_empty() {
            let label = commands
                .spawn((
                    Text2d::new(name.to_string()),
                    TextFont {
                        font_size: FontSize::Px(14.0),
                        ..default()
                    },
                    Transform::from_xyz(
                        (x as f32 + 0.5) * CELL,
                        elev + 0.7,
                        (y as f32 + 0.5) * CELL,
                    ),
                ))
                .id();
            commands.entity(root).add_child(label);
        }
    }

    for (index, light) in lights.iter().take(12).enumerate() {
        let x = light.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        let y = light.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0) as f32;
        let intensity = light.get("intensity").and_then(|v| v.as_f64()).unwrap_or(800.0) as f32;
        let lamp = commands
            .spawn((
                PointLight {
                    intensity: intensity.max(200.0) * 80.0,
                    range: 8.0,
                    shadow_maps_enabled: index < 2,
                    ..default()
                },
                Transform::from_xyz((x + 0.5) * CELL, 1.2, (y + 0.5) * CELL),
            ))
            .id();
        commands.entity(root).add_child(lamp);
    }

    for zone in darkness {
        let x = zone.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = zone.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let radius = zone.get("radius").and_then(|v| v.as_f64()).unwrap_or(3.0) as f32;
        let blob = commands
            .spawn((
                Mesh3d(meshes.add(Sphere::new(radius.max(0.8)))),
                MeshMaterial3d(dark_mat.clone()),
                Transform::from_xyz((x as f32 + 0.5) * CELL, 0.8, (y as f32 + 0.5) * CELL),
            ))
            .id();
        commands.entity(root).add_child(blob);
    }
}

fn pair(value: &Value) -> (i32, i32) {
    if let Some(arr) = value.as_array() {
        let x = arr.first().and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        let y = arr.get(1).and_then(|v| v.as_i64()).unwrap_or(0) as i32;
        (x, y)
    } else {
        (
            value.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
            value.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
        )
    }
}

fn elevation_at(elevation: &Value, x: i32, y: i32, width: i32) -> Option<f64> {
    let rows = elevation.as_array()?;
    if rows.first().map(|v| v.is_number()).unwrap_or(false) && width > 0 {
        let index = (y * width + x) as usize;
        return rows.get(index)?.as_f64();
    }
    let row = rows.get(y as usize)?;
    if let Some(cols) = row.as_array() {
        cols.get(x as usize)?.as_f64()
    } else {
        None
    }
}

fn cache_dir() -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(".n20-cache");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn load_token_image(client: &crate::net::ApiClient, images: &mut Assets<Image>, token: &str) -> Handle<Image> {
    let path = format!("/assets/{token}");
    load_remote_image(client, images, &path).unwrap_or_else(|| images.add(Image::default()))
}

fn load_floor_texture(
    client: &crate::net::ApiClient,
    images: &mut Assets<Image>,
    map: &mut MapState,
    url: &str,
) -> Option<Handle<Image>> {
    if url.is_empty() {
        map.floor_texture = None;
        map.floor_texture_key.clear();
        return None;
    }
    if map.floor_texture_key == url {
        if let Some(handle) = map.floor_texture.clone() {
            return Some(handle);
        }
    }
    let handle = load_remote_image(client, images, url);
    if handle.is_none() {
        bevy::log::warn!("failed to load map background {url}");
    }
    let handle = handle?;
    map.floor_texture_key = url.to_string();
    map.floor_texture = Some(handle.clone());
    Some(handle)
}

fn load_remote_image(
    client: &crate::net::ApiClient,
    images: &mut Assets<Image>,
    url: &str,
) -> Option<Handle<Image>> {
    let bytes = client.download(url).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    Some(images.add(Image::from_dynamic(dyn_img, true, RenderAssetUsages::default())))
}

fn floor_tile_mesh(x: i32, y: i32, width: i32, height: i32) -> Mesh {
    let u0 = x as f32 / width as f32;
    let u1 = (x + 1) as f32 / width as f32;
    let v0 = y as f32 / height as f32;
    let v1 = (y + 1) as f32 / height as f32;
    let h = CELL * 0.5;
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_POSITION,
            vec![[-h, 0.0, -h], [h, 0.0, -h], [h, 0.0, h], [-h, 0.0, h]],
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_NORMAL,
            vec![[0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_UV_0,
            vec![[u0, v0], [u1, v0], [u1, v1], [u0, v1]],
        )
        .with_inserted_indices(Indices::U32(vec![0, 3, 2, 0, 2, 1]))
}

fn cache_model(client: &crate::net::ApiClient, src: &str) -> Option<String> {
    let name = src.rsplit('/').next().unwrap_or(src);
    if !(name.ends_with(".glb") || name.ends_with(".gltf")) {
        return None;
    }
    let dest = cache_dir().join(name);
    if !dest.exists() {
        let url = if src.starts_with("http") {
            src.to_string()
        } else if src.starts_with('/') {
            src.to_string()
        } else {
            format!("/assets/{src}")
        };
        let bytes = client.download(&url).ok()?;
        fs::write(&dest, bytes).ok()?;
    }
    Some(dest.to_string_lossy().to_string())
}

pub fn pick_tile(
    buttons: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window>,
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    tiles: Query<(&GlobalTransform, &TileMarker)>,
    tokens: Query<(&GlobalTransform, &TokenMarker)>,
    mut map: ResMut<MapState>,
    mut ui: ResMut<crate::state::UiState>,
    net: Res<crate::state::Net>,
    session: Res<crate::state::SessionState>,
) {
    if !session.logged_in || !buttons.just_pressed(MouseButton::Left) {
        return;
    }
    let Ok(window) = windows.single() else { return };
    let Some(cursor) = window.cursor_position() else { return };
    let Ok((camera, cam_transform)) = cameras.single() else { return };
    let Ok(ray) = camera.viewport_to_world(cam_transform, cursor) else { return };

    let mut best: Option<(f32, i32, i32, Option<String>)> = None;
    for (transform, token) in tokens.iter() {
        if let Some(dist) = ray_hit_y(ray, transform.translation(), 0.45) {
            if best.as_ref().map(|b| dist < b.0).unwrap_or(true) {
                let x = (transform.translation().x - 0.5).round() as i32;
                let y = (transform.translation().z - 0.5).round() as i32;
                best = Some((dist, x, y, Some(token.uid.clone())));
            }
        }
    }
    for (transform, tile) in tiles.iter() {
        if let Some(dist) = ray_hit_y(ray, transform.translation(), 0.55) {
            if best.as_ref().map(|b| dist < b.0).unwrap_or(true) {
                best = Some((dist, tile.x, tile.y, None));
            }
        }
    }
    let Some((_, x, y, uid)) = best else { return };
    map.selected_square = Some((x, y));
    if let Some(uid) = uid {
        map.selected_uid = Some(uid.clone());
        if let Ok(actions) = net.0.get(&format!("/api/v1/actions?id={uid}")) {
            ui.actions = actions;
        }
        if let Ok(sheet) = net.0.get(&format!("/api/v1/sheet?id={uid}")) {
            ui.sheet = sheet;
        }
        map.dirty = true;
        return;
    }

    if let Some(pending) = ui.pending_action.clone() {
        let mut body = pending;
        if let Ok(preview) = net.0.get_query(
            "/api/v1/target",
            &[(
                "payload",
                serde_json::json!({
                    "id": body.get("id").cloned().unwrap_or(Value::Null),
                    "x": x,
                    "y": y,
                    "action_info": body.get("action").cloned().unwrap_or(Value::Null),
                    "opts": body.get("opts").cloned().unwrap_or(serde_json::json!({})),
                })
                .to_string(),
            )],
        ) {
            ui.target_preview = preview.clone();
            map.target_squares = preview
                .get("target_squares")
                .and_then(|v| v.as_array())
                .map(|rows| {
                    rows.iter()
                        .filter_map(|row| {
                            let arr = row.as_array()?;
                            Some((arr.first()?.as_i64()? as i32, arr.get(1)?.as_i64()? as i32))
                        })
                        .collect()
                })
                .unwrap_or_default();
            map.dirty = true;
        }
        body["target"] = serde_json::json!([x, y]);
        if let Some(actor) = map.selected_uid.clone() {
            body["id"] = serde_json::json!(actor);
        }
        if ui.knock_unconscious {
            if let Some(opts) = body.get_mut("opts") {
                opts["knock_unconscious"] = serde_json::json!(true);
            } else {
                body["opts"] = serde_json::json!({"knock_unconscious": true});
            }
        }
        match net.0.post("/api/v1/action", body) {
            Ok(_) => {
                ui.pending_action = None;
                map.dirty = true;
                refresh_map(&net.0, &mut map);
            }
            Err(err) => ui.actions = serde_json::json!({"error": err.to_string()}),
        }
        return;
    }

    if let Some(actor) = map.selected_uid.clone() {
        if let Ok(path) = net.0.get_query(
            "/api/v1/path",
            &[
                ("from[x]", actor_x(&map, &actor).to_string()),
                ("from[y]", actor_y(&map, &actor).to_string()),
                ("to[x]", x.to_string()),
                ("to[y]", y.to_string()),
            ],
        ) {
            if let Some(steps) = path.get("path").and_then(|v| v.as_array()) {
                map.path = steps
                    .iter()
                    .filter_map(|step| {
                        let arr = step.as_array()?;
                        Some([
                            arr.first()?.as_i64()? as i32,
                            arr.get(1)?.as_i64()? as i32,
                        ])
                    })
                    .collect();
                map.dirty = true;
            }
        }
    }
}

fn actor_x(map: &MapState, uid: &str) -> i32 {
    entity_pos(map, uid).0
}
fn actor_y(map: &MapState, uid: &str) -> i32 {
    entity_pos(map, uid).1
}

fn entity_pos(map: &MapState, uid: &str) -> (i32, i32) {
    if let Some(entities) = map.raw.get("entities").and_then(|v| v.as_array()) {
        for entity in entities {
            if entity.get("uid").and_then(|v| v.as_str()) == Some(uid) {
                return (
                    entity.get("x").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                    entity.get("y").and_then(|v| v.as_i64()).unwrap_or(0) as i32,
                );
            }
        }
    }
    (0, 0)
}

pub fn confirm_move(
    keys: Res<ButtonInput<KeyCode>>,
    mut map: ResMut<MapState>,
    net: Res<crate::state::Net>,
    session: Res<crate::state::SessionState>,
) {
    if !session.logged_in || map.path.len() < 2 {
        return;
    }
    if !(keys.just_pressed(KeyCode::Enter) || keys.just_pressed(KeyCode::Space)) {
        return;
    }
    let Some(uid) = map.selected_uid.clone() else { return };
    let path: Vec<Vec<i32>> = map.path.iter().map(|p| vec![p[0], p[1]]).collect();
    let _ = net.0.post(
        "/api/v1/action",
        serde_json::json!({
            "id": uid,
            "action": "MoveAction",
            "path": path,
        }),
    );
    map.path.clear();
    refresh_map(&net.0, &mut map);
}

pub fn refresh_map(client: &crate::net::ApiClient, map: &mut MapState) {
    if let Ok(state) = client.get("/api/v1/map_state") {
        let next_bg = state
            .get("map")
            .and_then(|m| m.get("background"))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if next_bg != map.floor_texture_key {
            map.floor_texture = None;
            map.floor_texture_key.clear();
        }
        map.raw = state;
        map.dirty = true;
    }
}

pub fn fit_figures(
    mut figures: Query<(Entity, &mut Transform, &mut FigureFit)>,
    children: Query<&Children>,
    aabbs: Query<(&Aabb, &GlobalTransform)>,
) {
    for (entity, mut transform, mut fit) in figures.iter_mut() {
        if fit.done {
            continue;
        }
        let Some((min, max)) = world_aabb(entity, &children, &aabbs) else {
            continue;
        };
        let height = (max.y - min.y).max(0.001);
        let scale = (fit.height / height).clamp(0.001, 10.0);
        let origin_y = transform.translation.y;
        transform.scale = Vec3::splat(scale);
        transform.translation.y = fit.ground_y - (min.y - origin_y) * scale;
        fit.done = true;
    }
}

fn world_aabb(
    root: Entity,
    children: &Query<&Children>,
    aabbs: &Query<(&Aabb, &GlobalTransform)>,
) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    let mut found = false;
    let mut stack = vec![root];
    while let Some(entity) = stack.pop() {
        if let Ok(kids) = children.get(entity) {
            stack.extend(kids.iter());
        }
        let Ok((aabb, global)) = aabbs.get(entity) else {
            continue;
        };
        found = true;
        let center = Vec3::from(aabb.center);
        let half = Vec3::from(aabb.half_extents);
        for sx in [-1.0, 1.0] {
            for sy in [-1.0, 1.0] {
                for sz in [-1.0, 1.0] {
                    let corner = global.transform_point(center + half * Vec3::new(sx, sy, sz));
                    min = min.min(corner);
                    max = max.max(corner);
                }
            }
        }
    }
    found.then_some((min, max))
}

fn ray_hit_y(ray: Ray3d, center: Vec3, radius: f32) -> Option<f32> {
    let dir = ray.direction.as_vec3();
    if dir.y.abs() < 1e-5 {
        return None;
    }
    let t = (center.y - ray.origin.y) / dir.y;
    if t < 0.0 {
        return None;
    }
    let hit = ray.origin + dir * t;
    let dx = hit.x - center.x;
    let dz = hit.z - center.z;
    if dx * dx + dz * dz <= radius * radius {
        Some(t)
    } else {
        None
    }
}
