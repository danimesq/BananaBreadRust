use bananabread_core::{PlayerInput, World, TICKS_PER_SECOND};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut world = World::new();
    let input = PlayerInput {
        forward: true,
        ..PlayerInput::default()
    };

    for _ in 0..TICKS_PER_SECOND {
        world.step(input)?;
    }

    let snapshot = world.snapshot();
    println!(
        "tick={} player=({}, {}) um",
        snapshot.tick,
        snapshot.player_position.x_um,
        snapshot.player_position.y_um
    );

    Ok(())
}
