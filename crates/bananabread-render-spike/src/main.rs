//! Minimal Bevy 0.20 presentation adapter for the deterministic gameplay core.
//!
//! Gameplay state remains owned by bananabread-core. Bevy only collects input,
//! schedules the existing fixed tick, and presents a snapshot as a 3D transform.

use bananabread_core::{PlayerInput, TICKS_PER_SECOND, World as CoreWorld};
use bevy::prelude::*;

const MICROMETERS_PER_WORLD_UNIT: f64 = 1_000_000.0;

#[derive(Resource, Default)]
struct GameplayState {
    world: CoreWorld,
}

#[derive(Component)]
struct GameplayPlayerVisual;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "BananaBreadRust | Bevy renderer spike".to_owned(),
                canvas: Some("#bevy-canvas".to_owned()),
                fit_canvas_to_parent: true,
                ..default()
            }),
            ..default()
        }))
        .insert_resource(ClearColor(Color::srgb(0.025, 0.035, 0.055)))
        .insert_resource(Time::<Fixed>::from_hz(TICKS_PER_SECOND as f64))
        .init_resource::<GameplayState>()
        .add_systems(Startup, setup_scene)
        .add_systems(FixedUpdate, advance_gameplay)
        .add_systems(Update, sync_player_visual)
        .run();
}

/// Creates a generated test scene with no borrowed game assets.
fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(40.0, 40.0))),
        MeshMaterial3d(materials.add(Color::srgb(0.12, 0.16, 0.20))),
    ));

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(0.7, 1.8, 0.7))),
        MeshMaterial3d(materials.add(Color::srgb(0.25, 0.62, 0.92))),
        Transform::from_xyz(0.0, 0.9, 0.0),
        GameplayPlayerVisual,
    ));

    commands.spawn((
        PointLight {
            intensity: 1_500_000.0,
            range: 100.0,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-8.0, 7.0, 12.0).looking_at(Vec3::new(0.0, 1.0, 0.0), Vec3::Y),
    ));

    info!(
        "Renderer spike ready. Use WASD or arrow keys to move the core-owned player."
    );
}

/// Samples keyboard state once per core tick and advances the headless world.
fn advance_gameplay(
    mut state: ResMut<GameplayState>,
    keyboard: Res<ButtonInput<KeyCode>>,
) {
    let input = PlayerInput {
        forward: keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp),
        backward: keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown),
        left: keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft),
        right: keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight),
    };

    if let Err(error) = state.world.step(input) {
        error!("The gameplay core rejected a fixed tick: {error}");
    }
}

/// Copies the core snapshot into the visual transform; the renderer is not authoritative.
fn sync_player_visual(
    state: Res<GameplayState>,
    mut player_visuals: Query<&mut Transform, With<GameplayPlayerVisual>>,
) {
    let position = state.world.snapshot().player_position;
    let x = position.x_um as f64 / MICROMETERS_PER_WORLD_UNIT;
    let z = position.y_um as f64 / MICROMETERS_PER_WORLD_UNIT;

    for mut transform in &mut player_visuals {
        transform.translation.x = x as f32;
        // The core's horizontal Y axis maps to Bevy's ground-plane Z axis.
        transform.translation.z = z as f32;
    }
}
