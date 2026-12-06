//! Diagnostic benchmark for the Sour-style dynamic-entity cell cache versus
//! the immutable contiguous spatial-index prototype.
//!
//! This deliberately measures the complete per-frame work: the source-style
//! cache's first lookup per cell and the new index build plus all lookups.

use bananabread_core::spatial::{Aabb2i32, EntityId, SpatialEntity, SpatialIndex2D};
use bananabread_core::spatial_dense::DenseSpatialIndex2D;
use bananabread_core::spatial_stamped::StampedSpatialIndex2D;
use bananabread_core::spatial_runtime::{AdaptiveDynEntCache, DynamicEntity};
use std::hint::black_box;
use std::time::{Duration, Instant};

const CELL_SIZE: i32 = 128;
const SOURCE_CACHE_SIZE: usize = 1024;
const FRAMES_PER_SAMPLE: usize = 5;
const SAMPLE_COUNT: usize = 7;

#[derive(Default)]
struct CacheSlot {
    key: u64,
    generation: u64,
    entity_ids: Vec<EntityId>,
}

/// Mirrors the source cache's lazy per-cell scan and 1024-slot direct mapping.
struct SourceStyleCache {
    slots: Vec<CacheSlot>,
    generation: u64,
}

impl SourceStyleCache {
    fn new() -> Self {
        let slots = (0..SOURCE_CACHE_SIZE)
            .map(|_| CacheSlot::default())
            .collect();
        Self {
            slots,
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

    fn query_cell(&mut self, entities: &[SpatialEntity], cell_x: i32, cell_y: i32) -> &[EntityId] {
        let key = cell_key(cell_x, cell_y);
        let slot_index = source_hash(cell_x, cell_y);
        let slot = &mut self.slots[slot_index];

        if slot.generation != self.generation || slot.key != key {
            slot.key = key;
            slot.generation = self.generation;
            slot.entity_ids.clear();

            for entity in entities {
                if entity.bounds.overlaps_cell(cell_x, cell_y, CELL_SIZE) {
                    slot.entity_ids.push(entity.id);
                }
            }
        }

        &slot.entity_ids
    }
}

fn source_hash(cell_x: i32, cell_y: i32) -> usize {
    let mixed = (cell_x as u32 ^ cell_y as u32)
        .wrapping_shl(5)
        .wrapping_add((cell_x as u32 ^ cell_y as u32) >> 5);
    mixed as usize & (SOURCE_CACHE_SIZE - 1)
}

fn cell_key(cell_x: i32, cell_y: i32) -> u64 {
    (u64::from(cell_x as u32) << 32) | u64::from(cell_y as u32)
}

fn next_random(seed: &mut u64) -> u32 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 32) as u32
}

fn make_entities(count: usize, world_size: i32) -> Vec<SpatialEntity> {
    let mut seed = 0xBADA_55E5_D15C_A11Eu64;
    (0..count)
        .map(|index| {
            let x = (next_random(&mut seed) % world_size as u32) as i32;
            let y = (next_random(&mut seed) % world_size as u32) as i32;
            let radius = 2 + (next_random(&mut seed) % 30) as i32;
            SpatialEntity {
                id: EntityId(u32::try_from(index).expect("benchmark entity ID fits u32")),
                bounds: Aabb2i32::new(x - radius, y - radius, x + radius, y + radius)
                    .expect("generated bounds must be non-empty"),
            }
        })
        .collect()
}

fn make_queries(count: usize, grid_dimension: i32) -> Vec<(i32, i32)> {
    let mut seed = 0x51A7_1A1D_F00D_1234u64;
    let unique_count = count.min(32);
    let mut unique = Vec::with_capacity(unique_count);

    while unique.len() < unique_count {
        let x = (next_random(&mut seed) % grid_dimension as u32) as i32;
        let y = (next_random(&mut seed) % grid_dimension as u32) as i32;
        let cell = (x, y);
        if !unique.contains(&cell) {
            unique.push(cell);
        }
    }

    (0..count)
        .map(|index| unique[index % unique_count])
        .collect()
}

fn source_frame(
    cache: &mut SourceStyleCache,
    entities: &[SpatialEntity],
    queries: &[(i32, i32)],
) -> usize {
    cache.begin_frame();
    queries
        .iter()
        .map(|&(x, y)| {
            cache
                .query_cell(entities, x, y)
                .iter()
                .fold(0_usize, |sum, id| sum.wrapping_add(id.0 as usize))
        })
        .sum()
}

fn indexed_frame(
    index: &mut SpatialIndex2D,
    entities: &[SpatialEntity],
    queries: &[(i32, i32)],
) -> usize {
    index
        .rebuild(entities)
        .expect("benchmark scene fits in memory");
    queries
        .iter()
        .map(|&(x, y)| {
            index
                .query_cell(x, y)
                .iter()
                .fold(0_usize, |sum, id| sum.wrapping_add(id.0 as usize))
        })
        .sum()
}

fn dense_indexed_frame(
    index: &mut DenseSpatialIndex2D,
    entities: &[SpatialEntity],
    queries: &[(i32, i32)],
) -> usize {
    index
        .rebuild(entities)
        .expect("benchmark scene fits in memory");
    queries
        .iter()
        .map(|&(x, y)| {
            index
                .query_cell(x, y)
                .iter()
                .fold(0_usize, |sum, id| sum.wrapping_add(id.0 as usize))
        })
        .sum()
}

fn source_cache_stats(queries: &[(i32, i32)]) -> (usize, usize, usize) {
    // Reproduce direct-map slot replacement for this exact access sequence.
    let mut slots = vec![None; SOURCE_CACHE_SIZE];
    let mut touched = vec![false; SOURCE_CACHE_SIZE];
    let mut hits = 0;
    let mut misses = 0;

    for &(cell_x, cell_y) in queries {
        let slot = source_hash(cell_x, cell_y);
        touched[slot] = true;

        if slots[slot] == Some((cell_x, cell_y)) {
            hits += 1;
        } else {
            misses += 1;
            slots[slot] = Some((cell_x, cell_y));
        }
    }

    (
        hits,
        misses,
        touched.into_iter().filter(|used| *used).count(),
    )
}

fn stamped_indexed_frame(
    index: &mut StampedSpatialIndex2D,
    entities: &[SpatialEntity],
    queries: &[(i32, i32)],
) -> usize {
    index
        .rebuild(entities)
        .expect("benchmark scene fits in memory");
    queries
        .iter()
        .map(|&(x, y)| {
            index
                .query_cell(x, y)
                .iter()
                .fold(0_usize, |sum, id| sum.wrapping_add(id.0 as usize))
        })
        .sum()
}

/// Runs the actual adaptive runtime cache, including its lazy-to-indexed transition.
fn adaptive_frame(
    cache: &mut AdaptiveDynEntCache,
    queries: &[(i32, i32)],
) -> usize {
    cache.begin_frame();
    queries
        .iter()
        .map(|&(x, y)| {
            cache
                .query_cell(x, y)
                .expect("benchmark query must be valid")
                .iter()
                .fold(0_usize, |sum, id| sum.wrapping_add(id.0 as usize))
        })
        .sum()
}

fn median_frame_time(mut run_frame: impl FnMut() -> usize) -> Duration {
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
    println!("world_size,entities,queries,unique_cells,source_hits,source_misses,hash_slots,source_ns_per_frame,sparse_ns_per_frame,dense_ns_per_frame,stamped_ns_per_frame,adaptive_ns_per_frame,sparse_speedup,dense_speedup,stamped_speedup,adaptive_speedup,adaptive_hits,adaptive_misses,adaptive_index_builds");

    for world_size in [1_024, 4_096, 16_384, 65_536] {
        let grid_dimension = world_size / CELL_SIZE;

        for entity_count in [128, 512, 2_048, 8_192] {
            let entities = make_entities(entity_count, world_size);
            let dynamic_entities: Vec<_> = entities
                .iter()
                .map(|entity| DynamicEntity::new(entity.id, entity.bounds, true))
                .collect();

            for query_count in [1, 8, 32, 128, 512] {
                let queries = make_queries(query_count, grid_dimension);
                let unique_cells = query_count.min(32);
                let (source_hits, source_misses, hash_slots) = source_cache_stats(&queries);
                let mut source_cache = SourceStyleCache::new();
                let mut index =
                    SpatialIndex2D::new(CELL_SIZE).expect("positive benchmark cell size");
                let mut dense_index =
                    DenseSpatialIndex2D::new(CELL_SIZE, grid_dimension, grid_dimension)
                        .expect("valid bounded benchmark grid");
                let mut stamped_index =
                    StampedSpatialIndex2D::new(CELL_SIZE, grid_dimension, grid_dimension)
                        .expect("valid bounded benchmark grid");
                let mut adaptive_cache = AdaptiveDynEntCache::new(
                    CELL_SIZE,
                    grid_dimension,
                    grid_dimension,
                    &dynamic_entities,
                )
                .expect("valid adaptive runtime cache");

                // Compare exact candidate IDs before timing either index.
                source_cache.begin_frame();
                adaptive_cache.begin_frame();
                index
                    .rebuild(&entities)
                    .expect("benchmark scene fits in memory");
                dense_index
                    .rebuild(&entities)
                    .expect("benchmark scene fits in memory");
                stamped_index
                    .rebuild(&entities)
                    .expect("benchmark scene fits in memory");
                for &(cell_x, cell_y) in &queries {
                    let source_candidates = source_cache.query_cell(&entities, cell_x, cell_y);
                    assert_eq!(
                        source_candidates,
                        index.query_cell(cell_x, cell_y),
                        "sparse candidates differ for {entity_count} entities at ({cell_x}, {cell_y})"
                    );
                    assert_eq!(
                        source_candidates,
                        dense_index.query_cell(cell_x, cell_y),
                        "dense candidates differ for {entity_count} entities at ({cell_x}, {cell_y})"
                    );
                    assert_eq!(
                        source_candidates,
                        stamped_index.query_cell(cell_x, cell_y),
                        "stamped candidates differ for {entity_count} entities at ({cell_x}, {cell_y})"
                    );
                    assert_eq!(
                        source_candidates,
                        adaptive_cache
                            .query_cell(cell_x, cell_y)
                            .expect("adaptive runtime query must succeed"),
                        "adaptive runtime candidates differ for {entity_count} entities at ({cell_x}, {cell_y})"
                    );
                }

                // The timed paths consume candidate IDs, not just bucket lengths.
                let source_checksum = source_frame(&mut source_cache, &entities, &queries);
                let sparse_checksum = indexed_frame(&mut index, &entities, &queries);
                let dense_checksum = dense_indexed_frame(&mut dense_index, &entities, &queries);
                let stamped_checksum =
                    stamped_indexed_frame(&mut stamped_index, &entities, &queries);
                let adaptive_checksum = adaptive_frame(&mut adaptive_cache, &queries);
                assert_eq!(source_checksum, sparse_checksum);
                assert_eq!(source_checksum, dense_checksum);
                assert_eq!(source_checksum, stamped_checksum);
                assert_eq!(source_checksum, adaptive_checksum);

                let source_time =
                    median_frame_time(|| source_frame(&mut source_cache, &entities, &queries));
                let sparse_time =
                    median_frame_time(|| indexed_frame(&mut index, &entities, &queries));
                let dense_time = median_frame_time(|| {
                    dense_indexed_frame(&mut dense_index, &entities, &queries)
                });
                let stamped_time = median_frame_time(|| {
                    stamped_indexed_frame(&mut stamped_index, &entities, &queries)
                });
                let adaptive_time =
                    median_frame_time(|| adaptive_frame(&mut adaptive_cache, &queries));
                let adaptive_stats = adaptive_cache.stats();
                let sparse_speedup = source_time.as_secs_f64() / sparse_time.as_secs_f64();
                let dense_speedup = source_time.as_secs_f64() / dense_time.as_secs_f64();
                let stamped_speedup = source_time.as_secs_f64() / stamped_time.as_secs_f64();
                let adaptive_speedup = source_time.as_secs_f64() / adaptive_time.as_secs_f64();

                println!(
                    "{world_size},{entity_count},{query_count},{unique_cells},{source_hits},{source_misses},{hash_slots},{},{},{},{},{},{sparse_speedup:.3},{dense_speedup:.3},{stamped_speedup:.3},{adaptive_speedup:.3},{},{},{}",
                    source_time.as_nanos(),
                    sparse_time.as_nanos(),
                    dense_time.as_nanos(),
                    stamped_time.as_nanos(),
                    adaptive_time.as_nanos(),
                    adaptive_stats.cache_hits,
                    adaptive_stats.cache_misses,
                    adaptive_stats.index_builds
                );
            }
        }
    }
}
