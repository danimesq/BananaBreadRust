//! Bevy 0.20 presentation adapter for the headless BananaBreadRust core.
//!
//! The core owns the player, movement, physics clock and immutable snapshots.
//! Bevy samples logical input from each presentation frame and renders the last
//! completed core snapshot. Native and WebAssembly use the same path.

use bananabread_core::physics::{
    PLAYER_ABOVE_EYE, PLAYER_EYE_HEIGHT, PhysicsInput, PhysicsSnapshot, PhysicsWorld,
};
use bevy::asset::AssetPlugin;
use bevy::gltf::GltfAssetLabel;
use bevy::prelude::*;
use bevy::world_serialization::WorldAsset;

const CUBE_UNITS_TO_METRES: f64 = 0.1;

#[cfg(target_arch = "wasm32")]
const ASSET_ROOT: &str = "assets";
#[cfg(not(target_arch = "wasm32"))]
const ASSET_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");
const TURN_RATE_DESCRIPTION: &str = "Q/E turn the core-owned player; Space jumps.";

#[derive(Resource, Default)]
struct GameplayState {
    world: PhysicsWorld,
}

#[derive(Component)]
struct GameplayPlayerVisual;

#[derive(Component)]
struct GameplayCamera;

#[derive(Resource)]
struct ImportedGroundScene {
    asset: Handle<WorldAsset>,
    root_entity: Entity,
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: ASSET_ROOT.to_owned(),
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "BananaBreadRust | Bevy P5 vertical slice".to_owned(),
                        canvas: Some("#bevy-canvas".to_owned()),
                        fit_canvas_to_parent: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .insert_resource(ClearColor(Color::srgb(0.025, 0.035, 0.055)))
        .init_resource::<GameplayState>()
        .add_systems(Startup, setup_scene)
        .add_systems(
            Update,
            (
                advance_gameplay,
                sync_player_visual,
                check_imported_ground_scene,
            )
                .chain(),
        )
        .run();
}

/// Creates a generated flat-floor scene without borrowed game assets.
fn setup_scene(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Self-authored glTF test scene: a real imported asset, not a BananaBread map.
    let ground_scene: Handle<WorldAsset> =
        asset_server.load(GltfAssetLabel::Scene(0).from_asset("models/p5_ground.gltf"));
    let ground_root = commands
        .spawn((
            WorldAssetRoot(ground_scene.clone()),
            Transform::from_scale(Vec3::splat(CUBE_UNITS_TO_METRES as f32)),
        ))
        .id();
    commands.insert_resource(ImportedGroundScene {
        asset: ground_scene,
        root_entity: ground_root,
    });

    // The player is rendered from the source physent dimensions. The visual is
    // deliberately only a presentation of the core's eye-origin state.
    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(
            (2.0 * 4.1 * CUBE_UNITS_TO_METRES) as f32,
            ((PLAYER_EYE_HEIGHT + PLAYER_ABOVE_EYE) * CUBE_UNITS_TO_METRES) as f32,
            (2.0 * 4.1 * CUBE_UNITS_TO_METRES) as f32,
        ))),
        MeshMaterial3d(materials.add(Color::srgb(0.25, 0.62, 0.92))),
        Transform::from_xyz(0.0, 0.75, 0.0),
        GameplayPlayerVisual,
    ));

    commands.spawn((
        PointLight {
            intensity: 1_500_000.0,
            range: 10.0,
            ..default()
        },
        Transform::from_xyz(0.4, 0.8, 0.4),
    ));

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-0.8, 1.45, 1.2).looking_at(Vec3::new(0.0, 0.75, 0.0), Vec3::Y),
        GameplayCamera,
    ));

    info!(
        "P5 player physics ready. WASD/arrows move; {TURN_RATE_DESCRIPTION} Core tick: 5 ms; renderer cadence is independent."
    );
}

/// Samples logical controls and lets the core's elapsed-time accumulator run
/// zero or more complete 5 ms physics steps for this presentation frame.
fn advance_gameplay(
    mut state: ResMut<GameplayState>,
    keyboard: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
) {
    let input = PhysicsInput {
        forward: keyboard.pressed(KeyCode::KeyW) || keyboard.pressed(KeyCode::ArrowUp),
        backward: keyboard.pressed(KeyCode::KeyS) || keyboard.pressed(KeyCode::ArrowDown),
        left: keyboard.pressed(KeyCode::KeyA) || keyboard.pressed(KeyCode::ArrowLeft),
        right: keyboard.pressed(KeyCode::KeyD) || keyboard.pressed(KeyCode::ArrowRight),
        jump: keyboard.just_pressed(KeyCode::Space),
        turn_left: keyboard.pressed(KeyCode::KeyQ),
        turn_right: keyboard.pressed(KeyCode::KeyE),
    };

    let elapsed_us = (time.delta_secs_f64().max(0.0) * 1_000_000.0).round() as u64;
    if let Err(error) = state.world.advance_elapsed_us(elapsed_us, input) {
        error!("The gameplay core rejected a frame advance: {error}");
    }
}

/// Applies the latest immutable core snapshot to the visual transform.
fn sync_player_visual(
    state: Res<GameplayState>,
    mut player_visuals: Query<
        &mut Transform,
        (With<GameplayPlayerVisual>, Without<GameplayCamera>),
    >,
    mut cameras: Query<&mut Transform, (With<GameplayCamera>, Without<GameplayPlayerVisual>)>,
) {
    let snapshot = state.world.snapshot();
    publish_browser_snapshot(snapshot);
    let player = snapshot.player;
    let x = player.position.x * CUBE_UNITS_TO_METRES;
    let z = player.position.y * CUBE_UNITS_TO_METRES;
    let body_center_z = player.position.z + (player.above_eye - player.eye_height) * 0.5;
    let visual_y = body_center_z * CUBE_UNITS_TO_METRES;

    let player_position = Vec3::new(x as f32, visual_y as f32, z as f32);
    for mut transform in &mut player_visuals {
        transform.translation = player_position;
        transform.rotation = Quat::from_rotation_y(player.yaw_degrees.to_radians() as f32);
    }

    // Follow the core-owned entity so the moving player stays visible in the slice.
    for mut transform in &mut cameras {
        transform.translation =
            player_position + Vec3::new(-8.0, 7.0, 12.0) * CUBE_UNITS_TO_METRES as f32;
        transform.look_at(player_position, Vec3::Y);
    }
}

/// Waits until the imported scene and all of its dependencies are ready.
fn check_imported_ground_scene(
    asset_server: Res<AssetServer>,
    imported_scene: Res<ImportedGroundScene>,
    children: Query<&Children>,
    mut reported_ready: Local<bool>,
) {
    let asset_loaded = asset_server.is_loaded_with_dependencies(imported_scene.asset.id());
    let world_instantiated = children
        .get(imported_scene.root_entity)
        .is_ok_and(|world_children| !world_children.is_empty());

    if !*reported_ready && asset_loaded && world_instantiated {
        *reported_ready = true;
        info!("Imported P5 glTF ground scene is loaded and instantiated.");
        publish_browser_ground_ready();
    }
}

#[cfg(all(target_arch = "wasm32", feature = "browser-smoke"))]
fn publish_browser_ground_ready() {
    if let Some(root) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|doc| doc.document_element())
    {
        let _ = root.set_attribute("data-p5-ground-loaded", "true");
    }
}

#[cfg(not(all(target_arch = "wasm32", feature = "browser-smoke")))]
fn publish_browser_ground_ready() {}

/// Publishes core-owned state for the opt-in browser smoke test.
/// The gameplay core never accesses the DOM.
#[cfg(all(target_arch = "wasm32", feature = "browser-smoke"))]
fn publish_browser_snapshot(snapshot: PhysicsSnapshot) {
    let Some(document) = web_sys::window().and_then(|window| window.document()) else {
        return;
    };
    let Some(root) = document.document_element() else {
        return;
    };

    let _ = root.set_attribute("data-p5-tick", &snapshot.tick.to_string());
    let _ = root.set_attribute(
        "data-p5-player-x",
        &format!("{:.6}", snapshot.player.position.x),
    );
    let _ = root.set_attribute(
        "data-p5-player-y",
        &format!("{:.6}", snapshot.player.position.y),
    );
}

#[cfg(not(all(target_arch = "wasm32", feature = "browser-smoke")))]
fn publish_browser_snapshot(_snapshot: PhysicsSnapshot) {}
