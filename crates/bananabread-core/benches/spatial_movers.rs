//! Same-frame mover benchmark for Sour-compatible dynamic-entity caches.
//!
//! Every timed frame moves eight entities around closed cell paths. The trace
//! materializes destination and origin cells before movement, changes live
//! bounds, calls the source-style append hook, and queries the frozen old cells
//! again. Candidate slices are compared exactly before timing.

use bananabread_core::spatial::{Aabb2i32, EntityId};
use bananabread_core::spatial_runtime::{AdaptiveDynEntCache, BroadPhaseConfig, DynamicEntity};
use std::hint::black_box;
use std::time::{Duration, Instant};

const CELL_SIZE: i32 = 128;
const GRID_WIDTH: i32 = 128;
const GRID_HEIGHT: i32 = 128;
const WORLD_SIZE: i32 = CELL_SIZE * GRID_WIDTH;
const MOVER_COUNT: usize = 8;
const FRAMES_PER_SAMPLE: usize = 5;
const SAMPLE_COUNT: usize = 7;

#[derive(Default)]
struct CacheSlot {
    cell_x: i32,
    cell_y: i32,
    generation: u32,
    entity_ids: Vec<EntityId>,
}

/// Independent, benchmark-only model of the source 1024-slot cache.
struct SourceMovingCache {
    entities: Vec<DynamicEntity>,
    slots: Vec<CacheSlot>,
    generation: u32,
}

impl SourceMovingCache {
    fn new(entities: &[DynamicEntity]) -> Self {
        Self {
            entities: entities.to_vec(),
            slots: (0..1024).map(|_| CacheSlot::default()).collect(),
            generation: 0,
        }
    }

    fn begin_frame(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            for slot in &mut self.slots {
                slot.generation = 0;
            }
            self.generation = 1;
        }
    }

    fn query_cell(&mut self, cell_x: i32, cell_y: i32) -> &[EntityId] {
        if cell_x < 0 || cell_y < 0 || cell_x >= GRID_WIDTH || cell_y >= GRID_HEIGHT {
            return &[];
        }

        let slot_index = source_hash(cell_x, cell_y);
        let slot = &mut self.slots[slot_index];
        if slot.generation != self.generation || slot.cell_x != cell_x || slot.cell_y != cell_y {
            slot.cell_x = cell_x;
            slot.cell_y = cell_y;
            slot.generation = self.generation;
            slot.entity_ids.clear();

            for entity in &self.entities {
                if entity.alive && entity.bounds.overlaps_cell(cell_x, cell_y, CELL_SIZE) {
                    slot.entity_ids.push(entity.id);
                }
            }
        }

        &self.slots[slot_index].entity_ids
    }

    fn set_entity_state(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool) {
        let entity = self
            .entities
            .get_mut(id.0 as usize)
            .expect("benchmark entity ID is an input-slice index");
        entity.bounds = bounds;
        entity.alive = alive;
    }

    fn finish_entity_move(&mut self, id: EntityId) {
        let entity = self.entities[id.0 as usize];
        if !entity.alive {
            return;
        }

        if let Some((min_x, min_y, max_x, max_y)) =
            entity
                .bounds
                .source_update_cell_range(CELL_SIZE, GRID_WIDTH, GRID_HEIGHT)
        {
            // The pinned source iterates X outside Y and appends without sorting.
            for cell_x in min_x..=max_x {
                for cell_y in min_y..=max_y {
                    let slot = &mut self.slots[source_hash(cell_x, cell_y)];
                    if slot.generation != self.generation
                        || slot.cell_x != cell_x
                        || slot.cell_y != cell_y
                        || slot.entity_ids.contains(&id)
                    {
                        continue;
                    }
                    slot.entity_ids.push(id);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
struct MoveStep {
    id: EntityId,
    from: (i32, i32),
    to: (i32, i32),
    to_bounds: Aabb2i32,
}

fn source_hash(cell_x: i32, cell_y: i32) -> usize {
    let mixed = (cell_x as u32 ^ cell_y as u32)
        .wrapping_shl(5)
        .wrapping_add((cell_x as u32 ^ cell_y as u32) >> 5);
    mixed as usize & 1023
}

fn next_random(seed: &mut u64) -> u32 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 32) as u32
}

fn bounds_at_cell(cell_x: i32, cell_y: i32) -> Aabb2i32 {
    let center_x = cell_x * CELL_SIZE + CELL_SIZE / 2;
    let center_y = cell_y * CELL_SIZE + CELL_SIZE / 2;
    Aabb2i32::new(center_x - 48, center_y - 48, center_x + 48, center_y + 48)
        .expect("mover bounds must be non-empty")
}

fn make_entities(count: usize) -> Vec<DynamicEntity> {
    let mut seed = 0x51A7_1A1D_F00D_1234_u64;
    let mut entities = Vec::with_capacity(count);

    for index in 0..count {
        let (cell_x, cell_y) = if index < MOVER_COUNT {
            let lane = index as i32;
            (10 + (lane % 4) * 24, 10 + (lane / 4) * 24)
        } else {
            (
                2 + (next_random(&mut seed) % (GRID_WIDTH as u32 - 4)) as i32,
                2 + (next_random(&mut seed) % (GRID_HEIGHT as u32 - 4)) as i32,
            )
        };

        entities.push(DynamicEntity::new(
            EntityId(index as u32),
            bounds_at_cell(cell_x, cell_y),
            true,
        ));
    }

    entities
}

fn make_move_trace() -> Vec<MoveStep> {
    let offsets = [
        (0, 0),
        (1, 0),
        (2, 0),
        (2, 1),
        (2, 2),
        (1, 2),
        (0, 2),
        (0, 1),
        (0, 0),
    ];
    let mut moves = Vec::with_capacity(MOVER_COUNT * (offsets.len() - 1));

    // Interleave movers by step, as separate actors advance through a frame.
    for step in 0..offsets.len() - 1 {
        for mover in 0..MOVER_COUNT {
            let lane = mover as i32;
            let base_x = 10 + (lane % 4) * 24;
            let base_y = 10 + (lane / 4) * 24;
            let from = (base_x + offsets[step].0, base_y + offsets[step].1);
            let to = (base_x + offsets[step + 1].0, base_y + offsets[step + 1].1);

            moves.push(MoveStep {
                id: EntityId(mover as u32),
                from,
                to,
                to_bounds: bounds_at_cell(to.0, to.1),
            });
        }
    }

    moves
}

fn candidate_checksum(candidates: &[EntityId]) -> u64 {
    candidates
        .iter()
        .fold(0_u64, |sum, id| sum.wrapping_add(u64::from(id.0) + 1))
}

fn run_source_frame(cache: &mut SourceMovingCache, moves: &[MoveStep]) -> u64 {
    cache.begin_frame();
    let mut checksum = 0_u64;

    for step in moves {
        // Materialize the destination before the mover arrives, then the old
        // cell. Both should retain conservative candidates after the update.
        checksum =
            checksum.wrapping_add(candidate_checksum(cache.query_cell(step.to.0, step.to.1)));
        checksum = checksum.wrapping_add(candidate_checksum(
            cache.query_cell(step.from.0, step.from.1),
        ));

        cache.set_entity_state(step.id, step.to_bounds, true);

        // A cache hit is intentionally stale until updatedynentcache() appends.
        checksum =
            checksum.wrapping_add(candidate_checksum(cache.query_cell(step.to.0, step.to.1)));
        cache.finish_entity_move(step.id);

        checksum =
            checksum.wrapping_add(candidate_checksum(cache.query_cell(step.to.0, step.to.1)));
        checksum = checksum.wrapping_add(candidate_checksum(
            cache.query_cell(step.from.0, step.from.1),
        ));
    }

    checksum
}

fn run_adaptive_frame(cache: &mut AdaptiveDynEntCache, moves: &[MoveStep]) -> u64 {
    cache.begin_frame();
    let mut checksum = 0_u64;

    for step in moves {
        checksum = checksum.wrapping_add(candidate_checksum(
            cache
                .query_cell(step.to.0, step.to.1)
                .expect("destination cell is in range"),
        ));
        checksum = checksum.wrapping_add(candidate_checksum(
            cache
                .query_cell(step.from.0, step.from.1)
                .expect("origin cell is in range"),
        ));

        cache
            .set_entity_state(step.id, step.to_bounds, true)
            .expect("mover ID exists");
        checksum = checksum.wrapping_add(candidate_checksum(
            cache
                .query_cell(step.to.0, step.to.1)
                .expect("destination cell is in range"),
        ));
        cache.finish_entity_move(step.id).expect("mover ID exists");

        checksum = checksum.wrapping_add(candidate_checksum(
            cache
                .query_cell(step.to.0, step.to.1)
                .expect("destination cell is in range"),
        ));
        checksum = checksum.wrapping_add(candidate_checksum(
            cache
                .query_cell(step.from.0, step.from.1)
                .expect("origin cell is in range"),
        ));
    }

    checksum
}

fn compare_candidate_trace(
    source: &mut SourceMovingCache,
    adaptive: &mut AdaptiveDynEntCache,
    moves: &[MoveStep],
) {
    source.begin_frame();
    adaptive.begin_frame();

    for step in moves {
        let expected = source.query_cell(step.to.0, step.to.1).to_vec();
        let actual = adaptive
            .query_cell(step.to.0, step.to.1)
            .expect("destination cell is in range");
        assert_eq!(
            expected, actual,
            "prefill destination candidates for {:?}",
            step.id
        );

        let expected = source.query_cell(step.from.0, step.from.1).to_vec();
        let actual = adaptive
            .query_cell(step.from.0, step.from.1)
            .expect("origin cell is in range");
        assert_eq!(
            expected, actual,
            "prefill origin candidates for {:?}",
            step.id
        );

        source.set_entity_state(step.id, step.to_bounds, true);
        adaptive
            .set_entity_state(step.id, step.to_bounds, true)
            .expect("mover ID exists");

        let expected = source.query_cell(step.to.0, step.to.1).to_vec();
        let actual = adaptive
            .query_cell(step.to.0, step.to.1)
            .expect("stale destination cache hit is valid");
        assert_eq!(
            expected, actual,
            "stale destination cache hit for {:?}",
            step.id
        );

        source.finish_entity_move(step.id);
        adaptive
            .finish_entity_move(step.id)
            .expect("mover ID exists");

        let expected = source.query_cell(step.to.0, step.to.1).to_vec();
        let actual = adaptive
            .query_cell(step.to.0, step.to.1)
            .expect("updated destination cache hit is valid");
        assert_eq!(
            expected, actual,
            "post-move destination append for {:?}",
            step.id
        );

        let expected = source.query_cell(step.from.0, step.from.1).to_vec();
        let actual = adaptive
            .query_cell(step.from.0, step.from.1)
            .expect("old cell cache hit is valid");
        assert_eq!(
            expected, actual,
            "stale old-cell retention for {:?}",
            step.id
        );
    }
}

fn median_frame_time(mut run_frame: impl FnMut() -> u64) -> Duration {
    for _ in 0..2 {
        black_box(run_frame());
    }

    let mut samples = Vec::with_capacity(SAMPLE_COUNT);
    for _ in 0..SAMPLE_COUNT {
        let start = Instant::now();
        for _ in 0..FRAMES_PER_SAMPLE {
            black_box(run_frame());
        }
        samples.push(start.elapsed() / FRAMES_PER_SAMPLE as u32);
    }

    samples.sort_unstable();
    samples[SAMPLE_COUNT / 2]
}

fn main() {
    println!(
        "entities,movers,movement_operations,queries,source_ns_per_frame,adaptive_ns_per_frame,adaptive_speedup,adaptive_hits,adaptive_misses,adaptive_index_builds"
    );

    let moves = make_move_trace();
    for entity_count in [512, 2_048, 8_192] {
        let entities = make_entities(entity_count);
        let mut source = SourceMovingCache::new(&entities);
        let mut adaptive = AdaptiveDynEntCache::with_config(
            CELL_SIZE,
            GRID_WIDTH,
            GRID_HEIGHT,
            &entities,
            BroadPhaseConfig {
                build_after_cache_misses: 16,
                ..BroadPhaseConfig::default()
            },
        )
        .expect("adaptive cache must accept the deterministic mover workload");

        // Exact candidate lists are compared at each query boundary before
        // the timings are accepted.
        compare_candidate_trace(&mut source, &mut adaptive, &moves);

        let source_time = median_frame_time(|| run_source_frame(&mut source, &moves));
        let adaptive_time = median_frame_time(|| run_adaptive_frame(&mut adaptive, &moves));
        let stats = adaptive.stats();
        let speedup = source_time.as_secs_f64() / adaptive_time.as_secs_f64();
        let query_count = moves.len() * 6;

        println!(
            "{entity_count},{MOVER_COUNT},{},{},{},{},{speedup:.3},{},{},{}",
            moves.len(),
            query_count,
            source_time.as_nanos(),
            adaptive_time.as_nanos(),
            stats.cache_hits,
            stats.cache_misses,
            stats.index_builds,
        );
    }
}
