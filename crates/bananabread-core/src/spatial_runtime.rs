//! Source-compatible adaptive cache for dynamic-entity broad phase.
//!
//! The runtime deliberately preserves the original 1024-slot direct-mapped
//! cell cache semantics. On cache misses it starts with the source-style linear
//! scan, then lazily builds a spatial snapshot after enough misses. Once built,
//! moved entities are tracked in an ordered overlay:
//!
//! - Already-materialized cells keep their old candidates and append moved
//!   entities exactly as updatedynentcache() does.
//! - A not-yet-materialized cell is rebuilt from the current entity state by
//!   merging unchanged snapshot candidates with the current moved overlay in
//!   original entity iteration order.
//!
//! This allows the lookup implementation to change without changing the
//! source cache's conservative stale-candidate behavior or hash-slot eviction.

use crate::spatial::{Aabb2i32, EntityId, SpatialEntity, SpatialIndex2D, SpatialIndexError};
use crate::spatial_dense::DenseSpatialIndex2D;
use crate::spatial_stamped::StampedSpatialIndex2D;
use core::fmt;
use std::collections::{BTreeSet, HashMap};

/// Number of direct-mapped cache slots in the pinned Sour source.
pub const SOURCE_CACHE_SIZE: usize = 1024;

/// Default number of source-cache misses before building the spatial snapshot.
///
/// Synthetic tests show that rebuilding the index is wasteful for a handful of
/// cell misses, while 32 distinct cells already amortize the build in the
/// tested 8,192-entity workloads. Sixteen misses is a conservative crossover
/// trigger, not a universal optimum.
pub const DEFAULT_INDEX_BUILD_MISSES: usize = 16;

/// Dense CSR is selected up to this many map cells. Larger maps use generation
/// stamps so the per-frame build does not walk large empty areas.
pub const DEFAULT_DENSE_CELL_LIMIT: usize = 16_384;

/// Beyond this bound, the generation header table itself would become too large.
/// The sparse ordered index is used instead for unusual tiny-cell/huge-map setups.
pub const DEFAULT_STAMPED_CELL_LIMIT: usize = 1_048_576;

/// Current state of a dynamic entity in source iteration order.
///
/// The input slice order is authoritative. Do not reorder it by EntityId:
/// sequential collision resolution can depend on which entity is examined first.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DynamicEntity {
    /// Stable, unique entity ID.
    pub id: EntityId,
    /// Current conservative horizontal bounds.
    pub bounds: Aabb2i32,
    /// Whether the entity is currently eligible for a fresh source cache fill.
    pub alive: bool,
}

impl DynamicEntity {
    /// Creates an entity state.
    #[must_use]
    pub const fn new(id: EntityId, bounds: Aabb2i32, alive: bool) -> Self {
        Self { id, bounds, alive }
    }

    fn spatial(&self) -> SpatialEntity {
        SpatialEntity {
            id: self.id,
            bounds: self.bounds,
        }
    }
}

/// Index layout selected from the bounded map's cell count.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpatialLayout {
    /// Prefix-sum CSR grid for normal-sized maps.
    DenseCsr,
    /// O(1) direct addressing with generation stamps for large maps.
    GenerationStamped,
    /// Sorted sparse cells for unusually large grids where a dense header table
    /// would consume too much memory.
    SparseSorted,
}

/// Runtime policy. Defaults are conservative crossover values from the
/// synthetic benchmark matrix, not immutable engine constants.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BroadPhaseConfig {
    /// Build the spatial snapshot after this many direct-cache misses per frame.
    pub build_after_cache_misses: usize,
    /// Choose DenseCsr when the map has at most this many cells.
    pub dense_cell_limit: usize,
    /// Choose GenerationStamped when the map has at most this many cells.
    /// Larger maps use SparseSorted to cap the fixed header-table allocation.
    pub stamped_cell_limit: usize,
}

impl Default for BroadPhaseConfig {
    fn default() -> Self {
        Self {
            build_after_cache_misses: DEFAULT_INDEX_BUILD_MISSES,
            dense_cell_limit: DEFAULT_DENSE_CELL_LIMIT,
            stamped_cell_limit: DEFAULT_STAMPED_CELL_LIMIT,
        }
    }
}

/// Validation or runtime errors for the adaptive broad phase.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BroadPhaseError {
    /// The configured cell size or grid dimensions are invalid.
    InvalidGrid,
    /// The entity input contains a duplicate stable ID.
    DuplicateEntityId,
    /// An update referred to an ID outside the current frame's entity set.
    UnknownEntityId,
    /// Underlying index allocation or bounds validation failed.
    Spatial(SpatialIndexError),
}

impl fmt::Display for BroadPhaseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGrid => f.write_str("broad-phase grid dimensions must be positive"),
            Self::DuplicateEntityId => f.write_str("dynamic entity IDs must be unique"),
            Self::UnknownEntityId => f.write_str("dynamic entity ID is not in this frame"),
            Self::Spatial(error) => write!(f, "spatial index error: {error}"),
        }
    }
}

impl std::error::Error for BroadPhaseError {}

impl From<SpatialIndexError> for BroadPhaseError {
    fn from(error: SpatialIndexError) -> Self {
        Self::Spatial(error)
    }
}

/// Observable counters useful for profiling and deterministic tests.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct BroadPhaseStats {
    /// Query operations served by an already materialized cache slot.
    pub cache_hits: u64,
    /// Query operations that filled or replaced a direct-mapped cache slot.
    pub cache_misses: u64,
    /// Number of snapshot builds performed during the current frame.
    pub index_builds: u32,
}

/// One lazily materialized source cache slot. Its candidate vector retains
/// capacity across frames just like the original engine's static cache.
#[derive(Debug, Default)]
struct CacheSlot {
    cell_x: i32,
    cell_y: i32,
    generation: u32,
    entity_ids: Vec<EntityId>,
}

#[derive(Debug)]
enum SnapshotIndex {
    Dense(DenseSpatialIndex2D),
    Stamped(StampedSpatialIndex2D),
    Sparse(SpatialIndex2D),
}

impl SnapshotIndex {
    fn new(
        layout: SpatialLayout,
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
    ) -> Result<Self, BroadPhaseError> {
        match layout {
            SpatialLayout::DenseCsr => Ok(Self::Dense(DenseSpatialIndex2D::new(
                cell_size,
                grid_width,
                grid_height,
            )?)),
            SpatialLayout::GenerationStamped => Ok(Self::Stamped(StampedSpatialIndex2D::new(
                cell_size,
                grid_width,
                grid_height,
            )?)),
            SpatialLayout::SparseSorted => Ok(Self::Sparse(SpatialIndex2D::new(cell_size)?)),
        }
    }

    fn rebuild(&mut self, entities: &[SpatialEntity]) -> Result<(), BroadPhaseError> {
        match self {
            Self::Dense(index) => index.rebuild(entities)?,
            Self::Stamped(index) => index.rebuild(entities)?,
            Self::Sparse(index) => index.rebuild(entities)?,
        }
        Ok(())
    }

    fn query_cell(&self, cell_x: i32, cell_y: i32) -> &[EntityId] {
        match self {
            Self::Dense(index) => index.query_cell(cell_x, cell_y),
            Self::Stamped(index) => index.query_cell(cell_x, cell_y),
            Self::Sparse(index) => index.query_cell(cell_x, cell_y),
        }
    }
}

/// Adaptive dynamic-entity cache with source-compatible same-frame updates.
#[derive(Debug)]
pub struct AdaptiveDynEntCache {
    cell_size: i32,
    grid_width: i32,
    grid_height: i32,
    config: BroadPhaseConfig,
    layout: SpatialLayout,
    generation: u32,
    slots: Vec<CacheSlot>,
    entities: Vec<DynamicEntity>,
    id_to_order: HashMap<EntityId, usize>,
    moved_order: BTreeSet<usize>,
    index: Option<SnapshotIndex>,
    index_ready: bool,
    stats: BroadPhaseStats,
}

impl AdaptiveDynEntCache {
    /// Creates a frame cache for a bounded world grid.
    ///
    /// Entities are supplied in the same order as the source engine's
    /// iterdynents() enumeration. IDs must be unique, but need not be
    /// numerically increasing.
    pub fn new(
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
        entities: &[DynamicEntity],
    ) -> Result<Self, BroadPhaseError> {
        Self::with_config(
            cell_size,
            grid_width,
            grid_height,
            entities,
            BroadPhaseConfig::default(),
        )
    }

    /// Creates a cache with explicit thresholds, primarily for engine tuning
    /// and deterministic differential tests.
    pub fn with_config(
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
        entities: &[DynamicEntity],
        config: BroadPhaseConfig,
    ) -> Result<Self, BroadPhaseError> {
        if cell_size <= 0 || grid_width <= 0 || grid_height <= 0 {
            return Err(BroadPhaseError::InvalidGrid);
        }
        let cell_count = usize::try_from(grid_width)
            .ok()
            .and_then(|width| {
                usize::try_from(grid_height)
                    .ok()
                    .and_then(|height| width.checked_mul(height))
            })
            .ok_or(BroadPhaseError::InvalidGrid)?;

        let layout = if cell_count <= config.dense_cell_limit {
            SpatialLayout::DenseCsr
        } else if cell_count <= config.stamped_cell_limit {
            SpatialLayout::GenerationStamped
        } else {
            SpatialLayout::SparseSorted
        };

        let mut id_to_order = HashMap::with_capacity(entities.len());
        for (order, entity) in entities.iter().enumerate() {
            if id_to_order.insert(entity.id, order).is_some() {
                return Err(BroadPhaseError::DuplicateEntityId);
            }
        }

        Ok(Self {
            cell_size,
            grid_width,
            grid_height,
            config,
            layout,
            generation: 1,
            slots: (0..SOURCE_CACHE_SIZE)
                .map(|_| CacheSlot::default())
                .collect(),
            entities: entities.to_vec(),
            id_to_order,
            moved_order: BTreeSet::new(),
            index: None,
            index_ready: false,
            stats: BroadPhaseStats::default(),
        })
    }

    /// Invalidates logical cell entries at the start of a physics frame while
    /// retaining their allocations and any allocated index's storage.
    pub fn begin_frame(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            for slot in &mut self.slots {
                slot.generation = 0;
            }
            self.generation = 1;
        }

        self.moved_order.clear();
        self.index_ready = false;
        self.stats = BroadPhaseStats::default();
    }

    /// Gets the candidate list for one source grid cell.
    ///
    /// A returned list is intentionally conservative for the rest of the
    /// frame: once a cell has been materialized, candidates are not removed
    /// when they later move away or die. Newly moved entities are appended to
    /// already-materialized destination cells, matching updatedynentcache().
    pub fn query_cell(&mut self, cell_x: i32, cell_y: i32) -> Result<&[EntityId], BroadPhaseError> {
        if cell_x < 0 || cell_y < 0 || cell_x >= self.grid_width || cell_y >= self.grid_height {
            return Ok(&[]);
        }

        let slot_index = source_hash(cell_x, cell_y);
        let hit = {
            let slot = &self.slots[slot_index];
            slot.generation == self.generation && slot.cell_x == cell_x && slot.cell_y == cell_y
        };

        if hit {
            self.stats.cache_hits = self.stats.cache_hits.saturating_add(1);
        } else {
            self.stats.cache_misses = self.stats.cache_misses.saturating_add(1);

            // Keep the cheap source scan for low-query frames. Build exactly
            // once the miss count suggests that repeated full scans may cost
            // more than one spatial snapshot.
            if !self.index_ready
                && self.stats.cache_misses as usize >= self.config.build_after_cache_misses.max(1)
            {
                self.build_snapshot()?;
            }

            let candidates = if self.index_ready {
                self.indexed_candidates(cell_x, cell_y)
            } else {
                self.linear_candidates(cell_x, cell_y)
            };

            let slot = &mut self.slots[slot_index];
            slot.cell_x = cell_x;
            slot.cell_y = cell_y;
            slot.generation = self.generation;
            slot.entity_ids.clear();
            slot.entity_ids.extend(candidates);
        }

        Ok(&self.slots[slot_index].entity_ids)
    }

    /// Updates the live entity state without changing already-materialized
    /// cache slots.
    ///
    /// Call this whenever a mover's position/state changes during a movement
    /// subdivision, before subsequent collision queries. A cache miss sees the
    /// new state immediately; a cache hit still returns its frozen candidate
    /// vector, exactly like pointers observed by checkdynentcache().
    pub fn set_entity_state(
        &mut self,
        id: EntityId,
        bounds: Aabb2i32,
        alive: bool,
    ) -> Result<(), BroadPhaseError> {
        let order = *self
            .id_to_order
            .get(&id)
            .ok_or(BroadPhaseError::UnknownEntityId)?;

        self.entities[order].bounds = bounds;
        self.entities[order].alive = alive;

        if self.index_ready {
            self.moved_order.insert(order);
        }

        Ok(())
    }

    /// Completes one entity movement and applies Sour's updatedynentcache()
    /// append hook to already-materialized destination cells.
    ///
    /// This is intentionally separate from set_entity_state(): the source
    /// changes the live physent position throughout moveplayer(), but only
    /// appends it to cached cells after the full movement step has completed.
    pub fn finish_entity_move(&mut self, id: EntityId) -> Result<(), BroadPhaseError> {
        let order = *self
            .id_to_order
            .get(&id)
            .ok_or(BroadPhaseError::UnknownEntityId)?;
        let entity = self.entities[order];

        // Sour calls updatedynentcache() only for entities that remain alive.
        if entity.alive {
            if let Some((min_x, min_y, max_x, max_y)) = entity.bounds.source_update_cell_range(
                self.cell_size,
                self.grid_width,
                self.grid_height,
            ) {
                // Keep the source loopdynentcache() nesting exactly:
                // X is the outer loop and Y is the inner loop.
                for cell_x in min_x..=max_x {
                    for cell_y in min_y..=max_y {
                        let slot_index = source_hash(cell_x, cell_y);
                        let slot = &mut self.slots[slot_index];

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

        Ok(())
    }

    /// Applies an entity state change and completes its movement atomically.
    ///
    /// This convenience method is equivalent to set_entity_state() followed
    /// by finish_entity_move(). Integrations that perform collision queries
    /// during substeps should use the two phases separately.
    pub fn update_entity(
        &mut self,
        id: EntityId,
        bounds: Aabb2i32,
        alive: bool,
    ) -> Result<(), BroadPhaseError> {
        self.set_entity_state(id, bounds, alive)?;
        self.finish_entity_move(id)
    }

    /// Returns the configured strategy for this map's cell count.
    #[must_use]
    pub const fn layout(&self) -> SpatialLayout {
        self.layout
    }

    /// Returns whether the current frame has crossed the lazy-build threshold.
    #[must_use]
    pub const fn index_ready(&self) -> bool {
        self.index_ready
    }

    /// Returns current-frame counters.
    #[must_use]
    pub const fn stats(&self) -> BroadPhaseStats {
        self.stats
    }

    /// Returns the authoritative current entity states in source iteration order.
    #[must_use]
    pub fn entities(&self) -> &[DynamicEntity] {
        &self.entities
    }

    fn build_snapshot(&mut self) -> Result<(), BroadPhaseError> {
        let snapshot: Vec<_> = self
            .entities
            .iter()
            .filter(|entity| entity.alive)
            .map(DynamicEntity::spatial)
            .collect();

        if self.index.is_none() {
            self.index = Some(SnapshotIndex::new(
                self.layout,
                self.cell_size,
                self.grid_width,
                self.grid_height,
            )?);
        }

        self.index
            .as_mut()
            .expect("index was created above")
            .rebuild(&snapshot)?;

        // The snapshot now includes every movement that happened before the
        // build. Only later updates belong in the moved overlay.
        self.moved_order.clear();
        self.index_ready = true;
        self.stats.index_builds = self.stats.index_builds.saturating_add(1);
        Ok(())
    }

    fn linear_candidates(&self, cell_x: i32, cell_y: i32) -> Vec<EntityId> {
        self.entities
            .iter()
            .filter(|entity| {
                entity.alive && entity.bounds.overlaps_cell(cell_x, cell_y, self.cell_size)
            })
            .map(|entity| entity.id)
            .collect()
    }

    fn indexed_candidates(&self, cell_x: i32, cell_y: i32) -> Vec<EntityId> {
        let base = self
            .index
            .as_ref()
            .expect("a ready snapshot index must exist")
            .query_cell(cell_x, cell_y);

        let mut unchanged = base
            .iter()
            .filter_map(|id| {
                let order = *self.id_to_order.get(id)?;
                (!self.moved_order.contains(&order)).then_some((order, *id))
            })
            .peekable();

        let mut moved = self
            .moved_order
            .iter()
            .filter_map(|&order| {
                let entity = self.entities[order];
                (entity.alive && entity.bounds.overlaps_cell(cell_x, cell_y, self.cell_size))
                    .then_some((order, entity.id))
            })
            .peekable();

        let mut candidates = Vec::new();
        loop {
            match (unchanged.peek().copied(), moved.peek().copied()) {
                (Some(base_item), Some(moved_item)) => {
                    if base_item.0 <= moved_item.0 {
                        candidates.push(unchanged.next().expect("peeked base item").1);
                    } else {
                        candidates.push(moved.next().expect("peeked moved item").1);
                    }
                }
                (Some(_), None) => {
                    candidates.push(unchanged.next().expect("peeked base item").1);
                }
                (None, Some(_)) => {
                    candidates.push(moved.next().expect("peeked moved item").1);
                }
                (None, None) => break,
            }
        }

        candidates
    }
}

/// Exact 1024-slot hash from the pinned Sour source, using wrapping u32
/// arithmetic to avoid signed-overflow undefined behavior.
#[must_use]
pub fn source_dynent_hash(cell_x: i32, cell_y: i32) -> usize {
    source_hash(cell_x, cell_y)
}

fn source_hash(cell_x: i32, cell_y: i32) -> usize {
    let mixed = (cell_x as u32) ^ (cell_y as u32);
    mixed.wrapping_shl(5).wrapping_add(mixed >> 5) as usize & (SOURCE_CACHE_SIZE - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bounds(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Aabb2i32 {
        Aabb2i32::new(min_x, min_y, max_x, max_y).expect("valid test bounds")
    }

    #[test]
    fn default_layout_uses_dense_for_normal_maps_and_stamped_for_large_maps() {
        let entity = DynamicEntity::new(EntityId(1), bounds(1, 1, 2, 2), true);

        let normal = AdaptiveDynEntCache::new(128, 128, 128, &[entity]).expect("normal map");
        let large = AdaptiveDynEntCache::new(128, 512, 512, &[entity]).expect("large map");

        assert_eq!(normal.layout(), SpatialLayout::DenseCsr);
        assert_eq!(large.layout(), SpatialLayout::GenerationStamped);
    }

    #[test]
    fn few_misses_keep_the_linear_path_and_threshold_builds_once() {
        let entities = (0..32)
            .map(|id| {
                DynamicEntity::new(
                    EntityId(id),
                    bounds(
                        (id as i32 % 8) * 128,
                        (id as i32 / 8) * 128,
                        (id as i32 % 8) * 128 + 8,
                        (id as i32 / 8) * 128 + 8,
                    ),
                    true,
                )
            })
            .collect::<Vec<_>>();
        let config = BroadPhaseConfig {
            build_after_cache_misses: 3,
            ..BroadPhaseConfig::default()
        };
        let mut cache =
            AdaptiveDynEntCache::with_config(128, 8, 8, &entities, config).expect("test cache");

        cache.query_cell(0, 0).expect("first query");
        cache.query_cell(1, 0).expect("second query");
        assert!(!cache.index_ready());
        cache.query_cell(2, 0).expect("third query triggers index");
        assert!(cache.index_ready());
        assert_eq!(cache.stats().index_builds, 1);
        cache.query_cell(3, 0).expect("fourth query");
        assert_eq!(cache.stats().index_builds, 1);
    }

    #[test]
    fn sparse_fallback_caps_generation_header_memory_for_unusual_grids() {
        let entity = DynamicEntity::new(EntityId(1), bounds(1, 1, 2, 2), true);
        let config = BroadPhaseConfig {
            dense_cell_limit: 16,
            stamped_cell_limit: 32,
            ..BroadPhaseConfig::default()
        };

        let cache =
            AdaptiveDynEntCache::with_config(128, 8, 8, &[entity], config).expect("sparse grid");
        assert_eq!(cache.layout(), SpatialLayout::SparseSorted);
    }

    #[test]
    fn duplicate_and_unknown_ids_are_rejected() {
        let one = DynamicEntity::new(EntityId(1), bounds(0, 0, 10, 10), true);
        assert_eq!(
            AdaptiveDynEntCache::new(128, 8, 8, &[one, one]).err(),
            Some(BroadPhaseError::DuplicateEntityId)
        );

        let mut cache = AdaptiveDynEntCache::new(128, 8, 8, &[one]).expect("valid cache");
        assert_eq!(
            cache.update_entity(EntityId(99), bounds(0, 0, 10, 10), true),
            Err(BroadPhaseError::UnknownEntityId)
        );
    }
}
