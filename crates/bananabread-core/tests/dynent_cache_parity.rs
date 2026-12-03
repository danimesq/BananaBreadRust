//! Differential tests for the adaptive cache against a source-style reference.

mod support;

use bananabread_core::spatial::EntityId;
use bananabread_core::spatial_runtime::{
    AdaptiveDynEntCache, BroadPhaseConfig, DynamicEntity, SpatialLayout,
};
use std::collections::HashMap;
use support::{bounds, SourceDynEntCache};

fn fixture_entities() -> Vec<DynamicEntity> {
    // Deliberately reverse IDs relative to entity order. Candidate ordering must
    // follow iter-dynent order, not numeric ID order.
    (0..64)
        .map(|order| {
            let x = (order % 8) as i32 * 128 + 8;
            let y = (order / 8) as i32 * 128 + 8;
            DynamicEntity::new(
                EntityId(100 - order as u32),
                bounds(x, y, x + 20, y + 20),
                true,
            )
        })
        .collect()
}

fn pair(
    source: &mut SourceDynEntCache,
    optimized: &mut AdaptiveDynEntCache,
    cell_x: i32,
    cell_y: i32,
) {
    let expected = source.query_cell(cell_x, cell_y);
    let actual = optimized
        .query_cell(cell_x, cell_y)
        .expect("adaptive query must succeed")
        .to_vec();
    assert_eq!(
        actual, expected,
        "candidate IDs at cell ({cell_x}, {cell_y})"
    );
}

#[test]
fn incremental_moves_deaths_and_lazy_index_build_match_source_order_exactly() {
    let entities = fixture_entities();
    let config = BroadPhaseConfig {
        build_after_cache_misses: 3,
        ..BroadPhaseConfig::default()
    };
    let mut source = SourceDynEntCache::new(128, 16, 16, &entities);
    let mut optimized =
        AdaptiveDynEntCache::with_config(128, 16, 16, &entities, config).expect("valid cache");

    pair(&mut source, &mut optimized, 0, 0);
    pair(&mut source, &mut optimized, 1, 0);
    assert!(!optimized.index_ready());
    pair(&mut source, &mut optimized, 2, 0);
    assert!(optimized.index_ready());
    assert_eq!(optimized.stats().index_builds, 1);

    // Materialize old and destination cells before moving an entity. The
    // source keeps the old candidate and appends to the cached destination.
    pair(&mut source, &mut optimized, 0, 1);
    pair(&mut source, &mut optimized, 4, 4);
    let id = EntityId(100);
    let moved_bounds = bounds(520, 130, 540, 150);
    source.update_entity(id, moved_bounds, true);
    optimized
        .update_entity(id, moved_bounds, true)
        .expect("known entity update");
    pair(&mut source, &mut optimized, 0, 0);
    pair(&mut source, &mut optimized, 4, 4);

    // The moved overlay supplies a current entity to a cell that had not been
    // materialized before the movement, while preserving source entity order.
    pair(&mut source, &mut optimized, 4, 1);

    // A later death removes the entity from a fresh cache fill, but not from
    // cells whose candidate vectors were already frozen earlier in this frame.
    let dead_bounds = bounds(780, 130, 800, 150);
    source.update_entity(id, dead_bounds, false);
    optimized
        .update_entity(id, dead_bounds, false)
        .expect("known entity update");
    pair(&mut source, &mut optimized, 6, 1);
    pair(&mut source, &mut optimized, 0, 0);

    // Another entity becomes alive after the snapshot was built. The moved
    // overlay must add it to fresh cache fills in its original source order.
    let revived_id = EntityId(99);
    let revived_bounds = bounds(900, 260, 920, 280);
    source.update_entity(revived_id, revived_bounds, true);
    optimized
        .update_entity(revived_id, revived_bounds, true)
        .expect("known entity update");
    pair(&mut source, &mut optimized, 7, 2);
}

#[test]
fn exact_maximum_boundary_update_is_conservatively_appended() {
    let entity = DynamicEntity::new(EntityId(7), bounds(10, 10, 20, 20), true);
    let mut source = SourceDynEntCache::new(128, 8, 8, &[entity]);
    let config = BroadPhaseConfig {
        build_after_cache_misses: 1,
        ..BroadPhaseConfig::default()
    };
    let mut optimized =
        AdaptiveDynEntCache::with_config(128, 8, 8, &[entity], config).expect("valid cache");

    // Initial strict overlap excludes cell 1. updatedynentcache's inclusive
    // maximum cell calculation later appends this entity into that cached cell.
    pair(&mut source, &mut optimized, 1, 0);
    let edge_bounds = bounds(100, 10, 128, 20);
    source.update_entity(EntityId(7), edge_bounds, true);
    optimized
        .update_entity(EntityId(7), edge_bounds, true)
        .expect("known entity update");
    pair(&mut source, &mut optimized, 1, 0);
    assert_eq!(
        optimized.query_cell(1, 0).expect("cached cell"),
        &[EntityId(7)]
    );
}

#[test]
fn direct_map_hash_eviction_and_update_skip_match_the_source() {
    let mut by_hash = HashMap::new();
    let mut collision = None;
    'outer: for y in 0..16 {
        for x in 0..16 {
            let hash = bananabread_core::spatial_runtime::source_dynent_hash(x, y);
            if let Some(&(prior_x, prior_y)) = by_hash.get(&hash) {
                if (prior_x, prior_y) != (x, y) {
                    collision = Some(((prior_x, prior_y), (x, y)));
                    break 'outer;
                }
            } else {
                by_hash.insert(hash, (x, y));
            }
        }
    }
    let ((ax, ay), (bx, by)) = collision.expect("fixture grid contains a hash collision");
    let entity = DynamicEntity::new(EntityId(44), bounds(10, 10, 20, 20), true);
    let mut source = SourceDynEntCache::new(128, 16, 16, &[entity]);
    let mut optimized = AdaptiveDynEntCache::new(128, 16, 16, &[entity]).expect("valid cache");

    pair(&mut source, &mut optimized, ax, ay);
    pair(&mut source, &mut optimized, bx, by); // evicts the first cell's slot

    let target = bounds(ax * 128 + 4, ay * 128 + 4, ax * 128 + 24, ay * 128 + 24);
    source.update_entity(EntityId(44), target, true);
    optimized
        .update_entity(EntityId(44), target, true)
        .expect("known entity update");

    // Because the colliding B cell owns the slot, the update hook skips A.
    // A subsequent A miss must reconstruct the current candidate list.
    pair(&mut source, &mut optimized, ax, ay);
}

#[test]
fn frame_generation_discards_stale_candidates_but_keeps_cache_allocations() {
    let entity = DynamicEntity::new(EntityId(5), bounds(10, 10, 20, 20), true);
    let mut source = SourceDynEntCache::new(128, 8, 8, &[entity]);
    let mut optimized = AdaptiveDynEntCache::new(128, 8, 8, &[entity]).expect("valid cache");

    pair(&mut source, &mut optimized, 0, 0);
    source.update_entity(EntityId(5), bounds(300, 300, 320, 320), true);
    optimized
        .update_entity(EntityId(5), bounds(300, 300, 320, 320), true)
        .expect("known entity update");
    pair(&mut source, &mut optimized, 0, 0); // frozen candidate remains

    source.begin_frame();
    optimized.begin_frame();
    pair(&mut source, &mut optimized, 0, 0); // fresh fill no longer includes ID 5
    pair(&mut source, &mut optimized, 2, 2);
}

/// Deterministic LCG so this stress trace is reproducible and dependency-free.
fn next_random(state: &mut u32) -> u32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    *state
}

fn random_bounds(state: &mut u32) -> bananabread_core::spatial::Aabb2i32 {
    let min_x = (next_random(state) % 4_400) as i32 - 160;
    let min_y = (next_random(state) % 4_400) as i32 - 160;
    let width = (next_random(state) % 320 + 1) as i32;
    let height = (next_random(state) % 320 + 1) as i32;
    bounds(min_x, min_y, min_x + width, min_y + height)
}

fn random_cell(state: &mut u32, grid_width: i32, grid_height: i32) -> (i32, i32) {
    let x = (next_random(state) % (grid_width as u32 + 4)) as i32 - 2;
    let y = (next_random(state) % (grid_height as u32 + 4)) as i32 - 2;
    (x, y)
}

#[test]
fn long_deterministic_query_move_death_and_frame_traces_match_all_layouts() {
    const ENTITY_COUNT: usize = 96;
    const GRID_WIDTH: i32 = 32;
    const GRID_HEIGHT: i32 = 32;
    const CELL_SIZE: i32 = 128;
    const OPERATIONS: usize = 4_096;

    let entities: Vec<_> = (0..ENTITY_COUNT)
        .map(|order| {
            let x = (order % 12) as i32 * 300 + 16;
            let y = (order / 12) as i32 * 300 + 16;
            DynamicEntity::new(
                EntityId(10_000 + (ENTITY_COUNT - order) as u32),
                bounds(x, y, x + 48, y + 48),
                true,
            )
        })
        .collect();

    let layout_configs = [
        (
            SpatialLayout::DenseCsr,
            BroadPhaseConfig {
                build_after_cache_misses: 4,
                ..BroadPhaseConfig::default()
            },
        ),
        (
            SpatialLayout::GenerationStamped,
            BroadPhaseConfig {
                build_after_cache_misses: 4,
                dense_cell_limit: 64,
                stamped_cell_limit: 2_048,
            },
        ),
        (
            SpatialLayout::SparseSorted,
            BroadPhaseConfig {
                build_after_cache_misses: 4,
                dense_cell_limit: 64,
                stamped_cell_limit: 512,
            },
        ),
    ];

    for (layout_index, (expected_layout, config)) in layout_configs.into_iter().enumerate() {
        let mut source =
            SourceDynEntCache::new(CELL_SIZE, GRID_WIDTH, GRID_HEIGHT, &entities);
        let mut optimized = AdaptiveDynEntCache::with_config(
            CELL_SIZE,
            GRID_WIDTH,
            GRID_HEIGHT,
            &entities,
            config,
        )
        .expect("valid randomized cache");
        assert_eq!(optimized.layout(), expected_layout);

        let mut random = 0xBADC_0FFE_u32 ^ layout_index as u32;
        for operation in 0..OPERATIONS {
            let roll = next_random(&mut random);
            if roll % 211 == 0 {
                source.begin_frame();
                optimized.begin_frame();
                continue;
            }

            if roll % 4 == 0 {
                let order = (next_random(&mut random) as usize) % ENTITY_COUNT;
                let id = entities[order].id;
                let next_bounds = random_bounds(&mut random);
                let alive = next_random(&mut random) % 5 != 0;

                source.update_entity(id, next_bounds, alive);
                optimized
                    .update_entity(id, next_bounds, alive)
                    .expect("random update refers to a known entity");

                // Query immediately after the update so both already-materialized
                // cells and fresh fills are compared at every transition.
                for _ in 0..3 {
                    let (x, y) = random_cell(&mut random, GRID_WIDTH, GRID_HEIGHT);
                    pair(&mut source, &mut optimized, x, y);
                }
            } else {
                let (x, y) = random_cell(&mut random, GRID_WIDTH, GRID_HEIGHT);
                pair(&mut source, &mut optimized, x, y);
            }

            // Include repeat queries to exercise frozen cache hits and direct-map
            // slot replacement separately from unique-cell misses.
            if operation % 7 == 0 {
                let (x, y) = random_cell(&mut random, GRID_WIDTH, GRID_HEIGHT);
                pair(&mut source, &mut optimized, x, y);
                pair(&mut source, &mut optimized, x, y);
            }
        }
    }
}

#[test]
fn in_flight_state_updates_affect_misses_but_not_frozen_hits_until_finish() {
    let entity = DynamicEntity::new(EntityId(7), bounds(10, 10, 20, 20), true);
    let config = BroadPhaseConfig {
        build_after_cache_misses: 1,
        ..BroadPhaseConfig::default()
    };
    let mut source = SourceDynEntCache::new(128, 8, 8, &[entity]);
    let mut optimized =
        AdaptiveDynEntCache::with_config(128, 8, 8, &[entity], config).expect("valid cache");

    // Build the snapshot, then freeze the destination's first cell while it
    // is still empty. The neighboring cell remains unmaterialized.
    pair(&mut source, &mut optimized, 0, 0);
    pair(&mut source, &mut optimized, 4, 0);
    assert!(optimized.index_ready());
    assert!(source.query_cell(4, 0).is_empty());

    let moved_bounds = bounds(520, 10, 650, 20); // overlaps cells 4 and 5
    source.set_entity_state(EntityId(7), moved_bounds, true);
    optimized
        .set_entity_state(EntityId(7), moved_bounds, true)
        .expect("known live entity");

    // Before updatedynentcache(), a fresh miss sees the pointer's current
    // position, but the already-materialized cell remains frozen and empty.
    pair(&mut source, &mut optimized, 5, 0);
    pair(&mut source, &mut optimized, 4, 0);
    assert_eq!(
        optimized.query_cell(4, 0).expect("frozen destination"),
        &[]
    );

    // The end-of-move hook appends to cell 4, while cell 5 avoids duplication.
    source.finish_entity_move(EntityId(7));
    optimized
        .finish_entity_move(EntityId(7))
        .expect("finish known entity movement");
    pair(&mut source, &mut optimized, 4, 0);
    pair(&mut source, &mut optimized, 5, 0);

    // Old materialized cells retain conservative stale candidates.
    pair(&mut source, &mut optimized, 0, 0);
}

