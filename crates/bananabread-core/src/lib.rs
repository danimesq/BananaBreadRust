//! Headless, deterministic gameplay primitives for BananaBreadRust.
//!
//! This crate intentionally contains no windowing, rendering, audio, networking,
//! wall-clock access, or platform APIs. The original P1/P2 `World` remains an
//! integer-only test contract; the source-shaped P5 physics module uses floating
//! point to transcribe the pinned C++ movement formulas.

#![forbid(unsafe_code)]

pub mod physics;
pub mod spatial;
pub mod spatial_dense;
pub mod spatial_runtime;
pub mod spatial_stamped;

use core::fmt;

/// The simulation advances at this fixed rate.
pub const TICKS_PER_SECOND: u64 = 60;

/// Horizontal distance covered per tick while moving along one axis (100 mm).
pub const CARDINAL_STEP_UM: i64 = 100_000;

/// Per-axis distance for diagonal movement, approximating 1/sqrt(2) in integer micrometres.
pub const DIAGONAL_STEP_UM: i64 = 70_710;

/// Logical player controls sampled once per simulation tick.
///
/// Opposing keys cancel. The input is world-relative for this first test slice:
/// forward is +Y, backward is -Y, right is +X, and left is -X.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlayerInput {
    /// Move along the positive Y axis.
    pub forward: bool,
    /// Move along the negative Y axis.
    pub backward: bool,
    /// Move along the negative X axis.
    pub left: bool,
    /// Move along the positive X axis.
    pub right: bool,
}

/// Horizontal player position, measured in integer micrometres.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct PlayerPosition {
    /// World-space X coordinate in micrometres.
    pub x_um: i64,
    /// World-space Y coordinate in micrometres.
    pub y_um: i64,
}

/// Immutable state returned after a simulation tick.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Snapshot {
    /// Number of completed simulation ticks.
    pub tick: u64,
    /// Player position after the tick.
    pub player_position: PlayerPosition,
}

/// Errors raised when the simulation counters or coordinates exceed their integer range.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StepError {
    /// The simulation tick counter cannot be incremented further.
    TickOverflow,
    /// A player coordinate cannot represent the next position.
    CoordinateOverflow,
}

impl fmt::Display for StepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TickOverflow => f.write_str("simulation tick counter overflow"),
            Self::CoordinateOverflow => f.write_str("player coordinate overflow"),
        }
    }
}

impl std::error::Error for StepError {}

/// Minimal world state for deterministic, headless simulation.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct World {
    tick: u64,
    player_position: PlayerPosition,
}

impl World {
    /// Creates an empty world with the player at the origin and tick zero.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            tick: 0,
            player_position: PlayerPosition { x_um: 0, y_um: 0 },
        }
    }

    /// Returns the number of completed simulation ticks.
    #[must_use]
    pub const fn tick(&self) -> u64 {
        self.tick
    }

    /// Returns the current player position.
    #[must_use]
    pub const fn player_position(&self) -> PlayerPosition {
        self.player_position
    }

    /// Returns a copy of the current externally observable simulation state.
    #[must_use]
    pub const fn snapshot(&self) -> Snapshot {
        Snapshot {
            tick: self.tick,
            player_position: self.player_position,
        }
    }

    /// Advances exactly one fixed simulation tick using the supplied logical input.
    ///
    /// All calculations use integers. The method computes the complete next state
    /// before mutating the world, so an overflow leaves the previous state untouched.
    pub fn step(&mut self, input: PlayerInput) -> Result<Snapshot, StepError> {
        let forward = resolve_axis(input.forward, input.backward);
        let strafe = resolve_axis(input.right, input.left);
        let diagonal = forward != 0 && strafe != 0;
        let step_um = if diagonal {
            DIAGONAL_STEP_UM
        } else {
            CARDINAL_STEP_UM
        };

        let delta_x = strafe * step_um;
        let delta_y = forward * step_um;

        let next_tick = self.tick.checked_add(1).ok_or(StepError::TickOverflow)?;
        let next_x = self
            .player_position
            .x_um
            .checked_add(delta_x)
            .ok_or(StepError::CoordinateOverflow)?;
        let next_y = self
            .player_position
            .y_um
            .checked_add(delta_y)
            .ok_or(StepError::CoordinateOverflow)?;

        self.tick = next_tick;
        self.player_position = PlayerPosition {
            x_um: next_x,
            y_um: next_y,
        };

        Ok(self.snapshot())
    }
}

/// Converts opposing positive/negative controls into a signed axis direction.
const fn resolve_axis(positive: bool, negative: bool) -> i64 {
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
    fn sixty_forward_ticks_move_exactly_six_metres() {
        let mut world = World::new();
        let input = PlayerInput {
            forward: true,
            ..PlayerInput::default()
        };

        for _ in 0..TICKS_PER_SECOND {
            world.step(input).expect("one tick should be representable");
        }

        assert_eq!(
            world.snapshot(),
            Snapshot {
                tick: 60,
                player_position: PlayerPosition {
                    x_um: 0,
                    y_um: 6_000_000,
                },
            }
        );
    }

    #[test]
    fn diagonal_movement_uses_normalized_integer_speed() {
        let mut world = World::new();
        let input = PlayerInput {
            forward: true,
            right: true,
            ..PlayerInput::default()
        };

        for _ in 0..TICKS_PER_SECOND {
            world.step(input).expect("one tick should be representable");
        }

        assert_eq!(
            world.player_position(),
            PlayerPosition {
                x_um: 4_242_600,
                y_um: 4_242_600,
            }
        );

        let x = i128::from(DIAGONAL_STEP_UM);
        let y = i128::from(DIAGONAL_STEP_UM);
        let diagonal_distance_squared = x * x + y * y;
        let cardinal_distance_squared = i128::from(CARDINAL_STEP_UM).pow(2);
        assert!(diagonal_distance_squared <= cardinal_distance_squared);
        assert!(cardinal_distance_squared - diagonal_distance_squared < 250_000);
    }

    #[test]
    fn opposing_controls_cancel_and_idle_ticks_still_advance_time() {
        let mut world = World::new();
        let input = PlayerInput {
            forward: true,
            backward: true,
            left: true,
            right: true,
        };

        for _ in 0..TICKS_PER_SECOND {
            world.step(input).expect("one tick should be representable");
        }

        assert_eq!(world.tick(), TICKS_PER_SECOND);
        assert_eq!(world.player_position(), PlayerPosition::default());
    }

    #[test]
    fn identical_input_traces_produce_identical_snapshots() {
        fn run_trace() -> Snapshot {
            let mut world = World::new();
            for tick in 0..180 {
                let input = match tick / 60 {
                    0 => PlayerInput {
                        forward: true,
                        ..PlayerInput::default()
                    },
                    1 => PlayerInput {
                        forward: true,
                        right: true,
                        ..PlayerInput::default()
                    },
                    _ => PlayerInput {
                        backward: true,
                        left: true,
                        ..PlayerInput::default()
                    },
                };
                world.step(input).expect("test trace should fit in i64");
            }
            world.snapshot()
        }

        assert_eq!(run_trace(), run_trace());
    }
}
