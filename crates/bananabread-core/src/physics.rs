//! First source-shaped player physics vertical slice.
//!
//! This module intentionally models one live player on an infinite, flat floor.
//! It ports the pinned source's 5 ms nominal step, velocity interpolation,
//! gravity, jump impulse and ten collision subdivisions, but does not yet port
//! octree geometry, walls, slopes, water, dynamic-entity collision or callbacks.
//! The old P1/P2 integer World remains unchanged as an independent contract.

use core::fmt;

/// Pinned Sour's nominal physics step, in microseconds (5 ms / 200 Hz).
pub const PHYSICS_STEP_US: u64 = 5_000;
/// Number of spatial collision subdivisions used by the local player in Sour.
pub const PLAYER_COLLISION_SUBDIVISIONS: u32 = 10;

/// Pinned Sour physics constants for the first flat-floor player slice.
pub const PLAYER_MAX_SPEED: f64 = 100.0;
pub const PLAYER_EYE_HEIGHT: f64 = 14.0;
pub const PLAYER_ABOVE_EYE: f64 = 1.0;
pub const PLAYER_RADIUS: f64 = 4.1;
pub const JUMP_VELOCITY: f64 = 125.0;
pub const GRAVITY: f64 = 200.0;
const LONGITUDINAL_SPEED_MULTIPLIER: f64 = 1.3;
const FALLING_LONGITUDINAL_SPEED_MULTIPLIER: f64 = 1.3;

/// A small engine-independent 3D vector using the source engine's world units.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    /// Horizontal world X.
    pub x: f64,
    /// Horizontal world Y.
    pub y: f64,
    /// Vertical world Z.
    pub z: f64,
}

impl Vec3 {
    const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    fn add_scaled(&mut self, other: Self, scale: f64) {
        self.x += other.x * scale;
        self.y += other.y * scale;
        self.z += other.z * scale;
    }

    fn scaled(self, scale: f64) -> Self {
        Self::new(self.x * scale, self.y * scale, self.z * scale)
    }

    /// Returns the vector's horizontal speed.
    #[must_use]
    pub fn horizontal_length(self) -> f64 {
        self.x.hypot(self.y)
    }
}

/// Logical movement sampled by the host for one or more physics ticks.
///
/// The host may be native or WebAssembly. No Bevy or platform input types cross
/// this boundary. Yaw is updated by the fixed physics step, not by render FPS.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PhysicsInput {
    /// Move in the facing direction.
    pub forward: bool,
    /// Move opposite the facing direction.
    pub backward: bool,
    /// Strafe left relative to the facing direction.
    pub left: bool,
    /// Strafe right relative to the facing direction.
    pub right: bool,
    /// Request a jump while grounded.
    pub jump: bool,
    /// Rotate left at the fixed turn rate.
    pub turn_left: bool,
    /// Rotate right at the fixed turn rate.
    pub turn_right: bool,
}

/// Minimal physical state represented by this first gameplay slice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PlayerGroundState {
    /// The player is in the air and affected by gravity.
    Falling,
    /// The player's feet rest on the flat test floor.
    Grounded,
}

/// A render-friendly immutable view of the player-owned physical state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerSnapshot {
    /// Player origin, matching the source physent eye-origin convention.
    pub position: Vec3,
    /// Velocity controlled by movement input.
    pub velocity: Vec3,
    /// Separate falling/gravity velocity from the source physent.
    pub falling: Vec3,
    /// Rotation around world Z, in degrees.
    pub yaw_degrees: f64,
    /// Ground/air state.
    pub ground_state: PlayerGroundState,
    /// Time spent in the falling state, capped at 1000 ms like Sour.
    pub time_in_air_ms: u32,
    /// Body radius used by the source physent defaults.
    pub radius: f64,
    /// Vertical distance below the origin to the feet.
    pub eye_height: f64,
    /// Vertical distance above the origin to the top of the body.
    pub above_eye: f64,
}

/// Complete immutable state after a physics operation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicsSnapshot {
    /// Number of completed 5 ms physics steps.
    pub tick: u64,
    /// Player state owned by the headless core.
    pub player: PlayerSnapshot,
}

/// Result of advancing the core from one presentation frame's elapsed time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FrameAdvance {
    /// Number of complete physics steps executed for this elapsed interval.
    pub steps: u64,
    /// Remainder below one physics step is retained by the world.
    pub snapshot: PhysicsSnapshot,
}

/// Errors returned by the fixed-step physics world.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PhysicsError {
    /// Adding the elapsed presentation time would overflow the accumulator.
    ElapsedTimeOverflow,
    /// The physics tick counter cannot represent all requested steps.
    TickOverflow,
}

impl fmt::Display for PhysicsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ElapsedTimeOverflow => f.write_str("physics elapsed-time accumulator overflow"),
            Self::TickOverflow => f.write_str("physics tick counter overflow"),
        }
    }
}

impl std::error::Error for PhysicsError {}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Player {
    position: Vec3,
    velocity: Vec3,
    falling: Vec3,
    yaw_degrees: f64,
    ground_state: PlayerGroundState,
    time_in_air_ms: u32,
    jumping: bool,
}

impl Player {
    fn new() -> Self {
        Self {
            // The source physent origin is at eye height, not at the feet.
            position: Vec3::new(0.0, 0.0, PLAYER_EYE_HEIGHT),
            velocity: Vec3::ZERO,
            falling: Vec3::ZERO,
            yaw_degrees: 0.0,
            ground_state: PlayerGroundState::Grounded,
            time_in_air_ms: 0,
            jumping: false,
        }
    }

    fn snapshot(self) -> PlayerSnapshot {
        PlayerSnapshot {
            position: self.position,
            velocity: self.velocity,
            falling: self.falling,
            yaw_degrees: self.yaw_degrees,
            ground_state: self.ground_state,
            time_in_air_ms: self.time_in_air_ms,
            radius: PLAYER_RADIUS,
            eye_height: PLAYER_EYE_HEIGHT,
            above_eye: PLAYER_ABOVE_EYE,
        }
    }

    /// Advances one 5 ms step using the order of Sour's moveplayer routine.
    fn step(&mut self, input: PhysicsInput) {
        const STEP_MS: f64 = PHYSICS_STEP_US as f64 / 1_000.0;
        const STEP_SECONDS: f64 = PHYSICS_STEP_US as f64 / 1_000_000.0;
        const TURN_RATE_DEGREES_PER_SECOND: f64 = 90.0;

        // Input rotation is part of the logical physics step, not render time.
        let turn = axis(input.turn_right, input.turn_left);
        self.yaw_degrees = (self.yaw_degrees
            + f64::from(turn) * TURN_RATE_DEGREES_PER_SECOND * STEP_SECONDS)
            .rem_euclid(360.0);

        let grounded_at_step_start = self.ground_state == PlayerGroundState::Grounded;
        self.jumping = input.jump;

        // Source order: gravity first, then player-generated velocity changes.
        if !grounded_at_step_start {
            self.falling.z -= GRAVITY * STEP_SECONDS;
            self.time_in_air_ms = (self.time_in_air_ms + PHYSICS_STEP_US as u32 / 1_000).min(1_000);
        }

        if self.jumping && grounded_at_step_start {
            self.jumping = false;
            self.velocity.z = self.velocity.z.max(JUMP_VELOCITY);
            self.ground_state = PlayerGroundState::Falling;
        }

        let forward = axis(input.forward, input.backward);
        let strafe = axis(input.right, input.left);
        let yaw = self.yaw_degrees.to_radians();
        let (sin_yaw, cos_yaw) = yaw.sin_cos();

        // At yaw=0, forward is +Y and right is +X. Positive yaw turns right,
        // matching the Bevy adapter's positive rotation around its up axis.
        let mut desired = Vec3::new(
            f64::from(strafe) * cos_yaw + f64::from(forward) * sin_yaw,
            -f64::from(strafe) * sin_yaw + f64::from(forward) * cos_yaw,
            0.0,
        );
        let magnitude = desired.horizontal_length();
        if magnitude > 0.0 {
            desired = desired.scaled(1.0 / magnitude);
        }

        desired = desired.scaled(PLAYER_MAX_SPEED);
        if grounded_at_step_start && forward != 0 && strafe == 0 {
            desired = desired.scaled(LONGITUDINAL_SPEED_MULTIPLIER);
        } else if !grounded_at_step_start && forward != 0 && strafe == 0 {
            desired = desired
                .scaled(LONGITUDINAL_SPEED_MULTIPLIER * FALLING_LONGITUDINAL_SPEED_MULTIPLIER);
        }

        // Sour's exponential velocity interpolation. The current slice has no
        // water or slope surfaces, so only the floor (6) and fall (30) cases apply.
        let friction: f64 = if grounded_at_step_start { 6.0 } else { 30.0 };
        let retained_fraction = (1.0 - 1.0 / friction).powf(STEP_MS / 20.0);
        self.velocity = Vec3::new(
            desired.x + (self.velocity.x - desired.x) * retained_fraction,
            desired.y + (self.velocity.y - desired.y) * retained_fraction,
            desired.z + (self.velocity.z - desired.z) * retained_fraction,
        );

        // Source moveplayer() combines controlled velocity with falling, then
        // divides the displacement into moveres collision subdivisions.
        let displacement = Vec3::new(
            self.velocity.x * STEP_SECONDS,
            self.velocity.y * STEP_SECONDS,
            (self.velocity.z + self.falling.z) * STEP_SECONDS,
        );
        let substep = displacement.scaled(1.0 / f64::from(PLAYER_COLLISION_SUBDIVISIONS));

        for _ in 0..PLAYER_COLLISION_SUBDIVISIONS {
            self.position.add_scaled(substep, 1.0);

            // The only collision primitive in this vertical slice is an
            // infinite, horizontal floor at world Z=0.
            if self.position.z <= PLAYER_EYE_HEIGHT && displacement.z < 0.0 {
                self.position.z = PLAYER_EYE_HEIGHT;
                self.velocity.z = 0.0;
                self.falling.z = 0.0;
                self.time_in_air_ms = 0;
                self.ground_state = PlayerGroundState::Grounded;
            }
        }
    }
}

/// Platform-independent, fixed-step physics world with one core-owned player.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsWorld {
    tick: u64,
    elapsed_accumulator_us: u64,
    player: Player,
}

impl Default for PhysicsWorld {
    fn default() -> Self {
        Self::new()
    }
}

impl PhysicsWorld {
    /// Creates a player standing on the flat test floor at the world origin.
    #[must_use]
    pub fn new() -> Self {
        Self {
            tick: 0,
            elapsed_accumulator_us: 0,
            player: Player::new(),
        }
    }

    /// Returns the immutable state currently owned by the simulation core.
    #[must_use]
    pub fn snapshot(&self) -> PhysicsSnapshot {
        PhysicsSnapshot {
            tick: self.tick,
            player: self.player.snapshot(),
        }
    }

    /// Advances exactly one source-nominal 5 ms physics step.
    pub fn step_fixed(&mut self, input: PhysicsInput) -> Result<PhysicsSnapshot, PhysicsError> {
        let next_tick = self.tick.checked_add(1).ok_or(PhysicsError::TickOverflow)?;
        self.player.step(input);
        self.tick = next_tick;
        Ok(self.snapshot())
    }

    /// Adds elapsed presentation time and runs every complete 5 ms physics step.
    ///
    /// The same logical input is sampled for all steps produced by this one
    /// presentation update. Fractional time remains in the accumulator, so
    /// simulation speed does not depend on whether the host renders at 30, 60,
    /// 144, or another frame rate. No wall clock or platform API is accessed.
    pub fn advance_elapsed_us(
        &mut self,
        elapsed_us: u64,
        input: PhysicsInput,
    ) -> Result<FrameAdvance, PhysicsError> {
        let accumulated = self
            .elapsed_accumulator_us
            .checked_add(elapsed_us)
            .ok_or(PhysicsError::ElapsedTimeOverflow)?;
        let steps = accumulated / PHYSICS_STEP_US;
        self.tick
            .checked_add(steps)
            .ok_or(PhysicsError::TickOverflow)?;

        self.elapsed_accumulator_us = accumulated % PHYSICS_STEP_US;
        for _ in 0..steps {
            self.step_fixed(input)?;
        }

        Ok(FrameAdvance {
            steps,
            snapshot: self.snapshot(),
        })
    }
}

const fn axis(positive: bool, negative: bool) -> i8 {
    match (positive, negative) {
        (true, false) => 1,
        (false, true) => -1,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nominal_physics_step_is_five_milliseconds() {
        assert_eq!(PHYSICS_STEP_US, 5_000);
        assert_eq!(1_000_000 / PHYSICS_STEP_US, 200);
        assert_eq!(PLAYER_COLLISION_SUBDIVISIONS, 10);
    }

    #[test]
    fn player_is_a_physical_entity_with_source_dimensions_and_flat_floor_origin() {
        let player = PhysicsWorld::new().snapshot().player;

        assert_eq!(player.position, Vec3::new(0.0, 0.0, PLAYER_EYE_HEIGHT));
        assert_eq!(player.radius, 4.1);
        assert_eq!(player.eye_height, 14.0);
        assert_eq!(player.above_eye, 1.0);
        assert_eq!(player.ground_state, PlayerGroundState::Grounded);
    }

    #[test]
    fn horizontal_speed_approaches_the_source_forward_target_on_flat_floor() {
        let mut world = PhysicsWorld::new();
        let input = PhysicsInput {
            forward: true,
            ..PhysicsInput::default()
        };

        for _ in 0..200 {
            world.step_fixed(input).expect("tick counter fits");
        }

        let player = world.snapshot().player;
        let retained_fraction = (1.0_f64 - 1.0 / 6.0).powf(5.0 / 20.0);
        let expected_speed = 130.0 * (1.0 - retained_fraction.powi(200));
        assert!((player.velocity.y - expected_speed).abs() < 1e-9);
        assert!(player.velocity.x.abs() < 1e-9);
        assert_eq!(player.position.z, PLAYER_EYE_HEIGHT);
        assert_eq!(player.ground_state, PlayerGroundState::Grounded);
    }

    #[test]
    fn backward_only_movement_uses_the_source_longitudinal_speed_bonus() {
        let mut world = PhysicsWorld::new();
        let input = PhysicsInput {
            backward: true,
            ..PhysicsInput::default()
        };

        for _ in 0..200 {
            world.step_fixed(input).expect("tick counter fits");
        }

        let player = world.snapshot().player;
        let retained_fraction = (1.0_f64 - 1.0 / 6.0).powf(5.0 / 20.0);
        let expected_speed = 130.0 * (1.0 - retained_fraction.powi(200));
        assert!((player.velocity.y + expected_speed).abs() < 1e-9);
    }

    #[test]
    fn diagonal_movement_is_normalized_before_source_speed_interpolation() {
        let mut world = PhysicsWorld::new();
        let input = PhysicsInput {
            forward: true,
            right: true,
            ..PhysicsInput::default()
        };

        for _ in 0..200 {
            world.step_fixed(input).expect("tick counter fits");
        }

        let speed = world.snapshot().player.velocity.horizontal_length();
        let retained_fraction = (1.0_f64 - 1.0 / 6.0).powf(5.0 / 20.0);
        let expected_speed = PLAYER_MAX_SPEED * (1.0 - retained_fraction.powi(200));
        assert!((speed - expected_speed).abs() < 1e-9);
        assert!(speed < PLAYER_MAX_SPEED);
    }

    #[test]
    fn jump_uses_the_source_impulse_and_returns_to_the_flat_floor() {
        let mut world = PhysicsWorld::new();
        let first = world
            .step_fixed(PhysicsInput {
                jump: true,
                ..PhysicsInput::default()
            })
            .expect("first jump tick fits");

        assert_eq!(first.player.ground_state, PlayerGroundState::Falling);
        assert!(first.player.position.z > PLAYER_EYE_HEIGHT);
        assert!(first.player.velocity.z > 0.0);

        for _ in 0..400 {
            world
                .step_fixed(PhysicsInput::default())
                .expect("falling tick fits");
        }

        let landed = world.snapshot().player;
        assert_eq!(landed.ground_state, PlayerGroundState::Grounded);
        assert_eq!(landed.position.z, PLAYER_EYE_HEIGHT);
        assert_eq!(landed.velocity.z, 0.0);
        assert_eq!(landed.falling.z, 0.0);
        assert_eq!(landed.time_in_air_ms, 0);
    }

    #[test]
    fn yaw_and_turn_rate_are_integrated_on_the_physics_clock() {
        let mut world = PhysicsWorld::new();
        for _ in 0..200 {
            world
                .step_fixed(PhysicsInput {
                    turn_right: true,
                    ..PhysicsInput::default()
                })
                .expect("turn tick fits");
        }

        assert!((world.snapshot().player.yaw_degrees - 90.0).abs() < 1e-9);

        for _ in 0..200 {
            world
                .step_fixed(PhysicsInput {
                    forward: true,
                    ..PhysicsInput::default()
                })
                .expect("forward tick fits");
        }

        let turned_player = world.snapshot().player;
        assert!(turned_player.position.x > 0.0);
        assert!(turned_player.position.y.abs() < 1e-8);
    }

    #[test]
    fn elapsed_time_accumulates_without_dropping_partial_steps() {
        let mut world = PhysicsWorld::new();
        let first = world
            .advance_elapsed_us(12_000, PhysicsInput::default())
            .expect("first elapsed interval fits");
        assert_eq!(first.steps, 2);
        assert_eq!(first.snapshot.tick, 2);

        let second = world
            .advance_elapsed_us(3_000, PhysicsInput::default())
            .expect("second elapsed interval fits");
        assert_eq!(second.steps, 1);
        assert_eq!(second.snapshot.tick, 3);
    }

    #[test]
    fn equivalent_one_second_input_traces_match_at_30_60_and_144_fps() {
        fn run_at_render_rate(fps: u64) -> PhysicsSnapshot {
            let mut world = PhysicsWorld::new();
            let input = PhysicsInput {
                forward: true,
                right: true,
                ..PhysicsInput::default()
            };
            let mut previous_time = 0;

            for frame in 0..fps {
                let next_time = (frame + 1) * 1_000_000 / fps;
                world
                    .advance_elapsed_us(next_time - previous_time, input)
                    .expect("one-second input trace fits");
                previous_time = next_time;
            }

            world.snapshot()
        }

        let at_30 = run_at_render_rate(30);
        let at_60 = run_at_render_rate(60);
        let at_144 = run_at_render_rate(144);

        assert_eq!(at_30.tick, 200);
        assert_eq!(at_30, at_60);
        assert_eq!(at_60, at_144);
    }
}
