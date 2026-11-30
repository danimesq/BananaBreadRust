//! Regression oracle for constants and small formulas transcribed from the
//! pinned BananaBread and Sour C++ sources.
//!
//! This is deliberately a test-only fixture. It does not execute the original
//! C++ code, model octree geometry, or claim movement/physics parity.

const PHYS_FRAME_TIME_MS: f64 = 5.0;
const JUMP_VELOCITY: f64 = 125.0;
const GRAVITY: f64 = 200.0;
const FLOOR_Z: f64 = 0.867;
const SLOPE_Z: f64 = 0.5;
const WALL_Z: f64 = 0.2;
const STAIR_HEIGHT: f64 = 4.1;
const BASE_MAX_SPEED: f64 = 100.0;

const PHYS_FALL: u8 = 1;
const PHYS_SLOPE: u8 = 3;
const PHYS_FLOOR: u8 = 4;

/// Transcribes the velocity lerp and exponential retention formula from the source.
fn velocity_after_lerp(current: f64, target: f64, friction: f64, curtime_ms: f64) -> f64 {
    let retained_fraction = (1.0 - 1.0 / friction).powf(curtime_ms / 20.0);
    target + (current - target) * retained_fraction
}

/// Transcribes the player-only speed multipliers in modifyvelocity.
fn player_target_speed(
    max_speed: f64,
    moving_forward: bool,
    strafing: bool,
    physstate: u8,
    in_water: bool,
) -> f64 {
    if in_water {
        return max_speed;
    }

    let forward_only_multiplier = if moving_forward && !strafing {
        1.3
    } else {
        1.0
    };
    let low_physstate_multiplier = if physstate < PHYS_SLOPE { 1.3 } else { 1.0 };

    max_speed * forward_only_multiplier * low_physstate_multiplier
}

/// Transcribes the minimum upward-velocity assignment used by the jump path.
fn jump_velocity(current_vertical_velocity: f64) -> f64 {
    current_vertical_velocity.max(JUMP_VELOCITY)
}

#[test]
fn pinned_source_constants_and_nominal_step_are_consistent() {
    assert_eq!(PHYS_FRAME_TIME_MS, 5.0);
    assert_eq!(JUMP_VELOCITY, 125.0);
    assert_eq!(GRAVITY, 200.0);
    assert_eq!(FLOOR_Z, 0.867);
    assert_eq!(SLOPE_Z, 0.5);
    assert_eq!(WALL_Z, 0.2);
    assert_eq!(STAIR_HEIGHT, 4.1);
    assert_eq!(BASE_MAX_SPEED, 100.0);

    // The normal-scale nominal step is 5 ms, or 200 steps per second.
    assert!((1_000.0 / PHYS_FRAME_TIME_MS - 200.0).abs() < f64::EPSILON);
    assert!(WALL_Z < SLOPE_Z);
    assert!(SLOPE_Z < FLOOR_Z);
}

#[test]
fn velocity_lerp_matches_the_transcribed_friction_formula() {
    // Expected values use the pinned source expression at curtime = 5 ms.
    let normal = velocity_after_lerp(0.0, 130.0, 30.0, PHYS_FRAME_TIME_MS);
    let water = velocity_after_lerp(0.0, 100.0, 20.0, PHYS_FRAME_TIME_MS);
    let slope = velocity_after_lerp(0.0, 100.0, 6.0, PHYS_FRAME_TIME_MS);

    assert!((normal - 1.097_144_499_324_775_9).abs() < 1e-12);
    assert!((water - 1.274_145_509_856_616_8).abs() < 1e-12);
    assert!((slope - 4.455_720_779_563_322).abs() < 1e-12);
    assert!(normal > 0.0 && normal < 130.0);
    assert!(water > 0.0 && water < 100.0);
    assert!(slope > water);
}

#[test]
fn player_target_speed_respects_forward_and_physics_state_multipliers() {
    // PHYS_FALL is below PHYS_SLOPE, so the source applies the 1.3 state bonus.
    assert_eq!(
        player_target_speed(BASE_MAX_SPEED, true, false, PHYS_FALL, false),
        169.0
    );

    // On PHYS_FLOOR, only the forward-only bonus remains.
    assert_eq!(
        player_target_speed(BASE_MAX_SPEED, true, false, PHYS_FLOOR, false),
        130.0
    );

    // Strafing suppresses the forward-only bonus.
    assert_eq!(
        player_target_speed(BASE_MAX_SPEED, true, true, PHYS_FALL, false),
        130.0
    );
    assert_eq!(
        player_target_speed(BASE_MAX_SPEED, true, true, PHYS_FLOOR, false),
        100.0
    );

    // The source does not apply these player speed multipliers in water.
    assert_eq!(
        player_target_speed(BASE_MAX_SPEED, true, false, PHYS_FALL, true),
        100.0
    );
}

#[test]
fn jump_and_free_fall_transcriptions_match_the_source_values() {
    assert_eq!(jump_velocity(0.0), 125.0);
    assert_eq!(jump_velocity(90.0), 125.0);
    assert_eq!(jump_velocity(160.0), 160.0);

    let gravity_velocity_delta = -GRAVITY * (PHYS_FRAME_TIME_MS / 1_000.0);
    assert_eq!(gravity_velocity_delta, -1.0);
}

#[test]
fn water_entry_and_water_motion_apply_distinct_damping_steps() {
    let velocity_on_entry = 80.0;
    let damped_on_entry = velocity_on_entry / 8.0;
    let velocity_after_water_lerp =
        velocity_after_lerp(damped_on_entry, 100.0, 20.0, PHYS_FRAME_TIME_MS);
    let water_velocity_contribution =
        velocity_after_water_lerp * 0.5 * (PHYS_FRAME_TIME_MS / 1_000.0);

    assert_eq!(damped_on_entry, 10.0);
    assert!((velocity_after_water_lerp - 11.146_730_958_870_961).abs() < 1e-12);
    assert!((water_velocity_contribution - 0.027_866_827_397_177_402).abs() < 1e-12);

    let water_falling_retention = (1.0_f64 - 1.0 / 2.0).powf(PHYS_FRAME_TIME_MS / 20.0);
    assert!((water_falling_retention - 0.840_896_415_253_714_5).abs() < 1e-12);
}

#[test]
fn movement_precision_substeps_are_not_physics_ticks() {
    const LOCAL_PLAYER_MOVERES: u32 = 10;
    let steady_speed_displacement = BASE_MAX_SPEED * (PHYS_FRAME_TIME_MS / 1_000.0);
    let collision_substep_displacement =
        steady_speed_displacement / f64::from(LOCAL_PLAYER_MOVERES);

    assert_eq!(steady_speed_displacement, 0.5);
    assert_eq!(collision_substep_displacement, 0.05);
    assert_eq!(LOCAL_PLAYER_MOVERES, 10);
}
