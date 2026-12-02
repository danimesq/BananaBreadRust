//! Flat, deterministic broad-phase index for dynamic 2D entity bounds.
//!
//! This is an experimental building block. The current BananaBread/Sour cache
//! also receives incremental entity updates during a physics frame, so this
//! immutable frame index is not wired into gameplay until that update contract
//! is reproduced and benchmarked separately.

use core::fmt;

/// Stable, dense identifier supplied by the owning entity store.
///
/// IDs must be unique within one call to SpatialIndex2D::rebuild. When
/// preserving an existing collision loop, assign IDs in that loop's entity
/// iteration order because the first reported contact may be order-sensitive.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct EntityId(pub u32);

/// Axis-aligned 2D bounds using integer world coordinates and half-open maxima.
///
/// The represented region is [min_x, max_x_exclusive) x
/// [min_y, max_y_exclusive). Half-open bounds make cell-edge membership
/// unambiguous and avoid inserting an entity into the next cell when its
/// maximum edge lies exactly on that cell boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Aabb2i32 {
    min_x: i32,
    min_y: i32,
    max_x_exclusive: i32,
    max_y_exclusive: i32,
}

impl Aabb2i32 {
    /// Creates a non-empty half-open rectangle.
    pub fn new(
        min_x: i32,
        min_y: i32,
        max_x_exclusive: i32,
        max_y_exclusive: i32,
    ) -> Result<Self, SpatialIndexError> {
        if min_x >= max_x_exclusive || min_y >= max_y_exclusive {
            return Err(SpatialIndexError::InvalidBounds);
        }

        Ok(Self {
            min_x,
            min_y,
            max_x_exclusive,
            max_y_exclusive,
        })
    }

    /// Returns whether this rectangle overlaps a grid cell.
    ///
    /// This is useful for validating a broad-phase query against a linear scan.
    /// It is not a narrow-phase collision test.
    #[must_use]
    pub fn overlaps_cell(&self, cell_x: i32, cell_y: i32, cell_size: i32) -> bool {
        if cell_size <= 0 {
            return false;
        }

        let cell_min_x = i64::from(cell_x) * i64::from(cell_size);
        let cell_min_y = i64::from(cell_y) * i64::from(cell_size);
        let cell_max_x = cell_min_x + i64::from(cell_size);
        let cell_max_y = cell_min_y + i64::from(cell_size);

        i64::from(self.max_x_exclusive) > cell_min_x
            && i64::from(self.min_x) < cell_max_x
            && i64::from(self.max_y_exclusive) > cell_min_y
            && i64::from(self.min_y) < cell_max_y
    }

    pub(crate) fn cell_range(&self, cell_size: i32) -> (i32, i32, i32, i32) {
        (
            self.min_x.div_euclid(cell_size),
            self.min_y.div_euclid(cell_size),
            (self.max_x_exclusive - 1).div_euclid(cell_size),
            (self.max_y_exclusive - 1).div_euclid(cell_size),
        )
    }

    /// Mirrors the source engine's update loop, whose maximum cell is inclusive.
    ///
    /// The initial cache fill uses strict half-open AABB overlap. The source's
    /// update hook instead computes int(position + radius) and shifts that
    /// coordinate, so an exact maximum cell edge may conservatively append the
    /// entity to the adjacent cached cell.
    pub(crate) fn source_update_cell_range(
        &self,
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
    ) -> Option<(i32, i32, i32, i32)> {
        if cell_size <= 0 || grid_width <= 0 || grid_height <= 0 {
            return None;
        }

        let world_max_x = i64::from(grid_width) * i64::from(cell_size) - 1;
        let world_max_y = i64::from(grid_height) * i64::from(cell_size) - 1;
        let min_x = i64::from(self.min_x).max(0);
        let min_y = i64::from(self.min_y).max(0);
        let max_x = i64::from(self.max_x_exclusive).min(world_max_x);
        let max_y = i64::from(self.max_y_exclusive).min(world_max_y);

        if min_x > max_x || min_y > max_y {
            return None;
        }

        Some((
            (min_x / i64::from(cell_size)) as i32,
            (min_y / i64::from(cell_size)) as i32,
            (max_x / i64::from(cell_size)) as i32,
            (max_y / i64::from(cell_size)) as i32,
        ))
    }
}

/// One eligible dynamic entity's conservative broad-phase bounds.
///
/// Callers must pass only entities that the source collision path considers
/// alive (CS_ALIVE), and IDs must be unique within the indexed frame.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SpatialEntity {
    /// Unique entity identifier within the indexed frame.
    pub id: EntityId,
    /// Conservative horizontal bounds. The narrow phase remains authoritative.
    pub bounds: Aabb2i32,
}

#[derive(Clone, Copy, Debug)]
struct CellEntry {
    key: u64,
    source_order: usize,
    entity_id: EntityId,
}

#[derive(Clone, Copy, Debug)]
struct CellRange {
    key: u64,
    start: usize,
    end: usize,
}

/// Errors returned while constructing a spatial index.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SpatialIndexError {
    /// A grid cell must have a positive width and height.
    InvalidCellSize,
    /// AABB bounds must have positive width and height.
    InvalidBounds,
    /// A bounded spatial grid must have positive dimensions.
    InvalidGridDimensions,
    /// The number of cell/entity memberships exceeded the platform's range.
    MembershipCountOverflow,
    /// A vector could not reserve the requested amount of memory.
    AllocationFailed,
}

impl fmt::Display for SpatialIndexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidCellSize => "spatial cell size must be positive",
            Self::InvalidBounds => "spatial bounds must have positive width and height",
            Self::InvalidGridDimensions => "spatial grid dimensions must be positive",
            Self::MembershipCountOverflow => "spatial membership count overflow",
            Self::AllocationFailed => "could not reserve spatial index storage",
        };
        f.write_str(message)
    }
}

impl std::error::Error for SpatialIndexError {}

/// Contiguous per-cell candidate lists for one immutable entity snapshot.
///
/// Rebuilding sorts (cell, entity) memberships once. Queries then use a binary
/// search over occupied cells and return a borrowed, contiguous slice.
/// The index is deliberately a broad phase: callers must still perform the
/// original exact distance/shape test on the returned candidates.
///
/// This immutable snapshot does not implement mid-frame updates by itself.
/// The adaptive runtime adds the source-compatible incremental cache and overlay.
/// Base IDs must preserve the source entity iteration order; a moved-entity
/// overlay must preserve the source's append order within each frame.
#[derive(Debug)]
pub struct SpatialIndex2D {
    cell_size: i32,
    scratch: Vec<CellEntry>,
    entity_ids: Vec<EntityId>,
    cells: Vec<CellRange>,
}

impl SpatialIndex2D {
    /// Creates an empty index for square cells of the given positive size.
    pub fn new(cell_size: i32) -> Result<Self, SpatialIndexError> {
        if cell_size <= 0 {
            return Err(SpatialIndexError::InvalidCellSize);
        }

        Ok(Self {
            cell_size,
            scratch: Vec::new(),
            entity_ids: Vec::new(),
            cells: Vec::new(),
        })
    }

    /// Rebuilds the index from the current entity snapshot.
    ///
    /// Each entity is inserted into every cell touched by its half-open AABB.
    /// IDs must be unique in entities. Storage capacity is retained between
    /// rebuilds to avoid repeated allocations during steady-state simulation.
    pub fn rebuild(&mut self, entities: &[SpatialEntity]) -> Result<(), SpatialIndexError> {
        self.scratch.clear();
        self.entity_ids.clear();
        self.cells.clear();

        let mut membership_count = 0_usize;

        for entity in entities {
            let (min_x, min_y, max_x, max_y) = entity.bounds.cell_range(self.cell_size);
            let width = usize::try_from(i64::from(max_x) - i64::from(min_x) + 1)
                .map_err(|_| SpatialIndexError::MembershipCountOverflow)?;
            let height = usize::try_from(i64::from(max_y) - i64::from(min_y) + 1)
                .map_err(|_| SpatialIndexError::MembershipCountOverflow)?;
            let count = width
                .checked_mul(height)
                .ok_or(SpatialIndexError::MembershipCountOverflow)?;
            membership_count = membership_count
                .checked_add(count)
                .ok_or(SpatialIndexError::MembershipCountOverflow)?;
        }

        self.scratch
            .try_reserve(membership_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        self.entity_ids
            .try_reserve(membership_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        self.cells
            .try_reserve(membership_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;

        for (source_order, entity) in entities.iter().enumerate() {
            let (min_x, min_y, max_x, max_y) = entity.bounds.cell_range(self.cell_size);
            for cell_y in min_y..=max_y {
                for cell_x in min_x..=max_x {
                    self.scratch.push(CellEntry {
                        key: cell_key(cell_x, cell_y),
                        source_order,
                        entity_id: entity.id,
                    });
                }
            }
        }

        // Collision outcomes can depend on the first candidate examined, so
        // preserve the source engine's entity iteration order within each cell.
        self.scratch
            .sort_unstable_by_key(|entry| (entry.key, entry.source_order));

        let mut cursor = 0;
        while cursor < self.scratch.len() {
            let key = self.scratch[cursor].key;
            let start = self.entity_ids.len();

            while cursor < self.scratch.len() && self.scratch[cursor].key == key {
                self.entity_ids.push(self.scratch[cursor].entity_id);
                cursor += 1;
            }

            self.cells.push(CellRange {
                key,
                start,
                end: self.entity_ids.len(),
            });
        }

        Ok(())
    }

    /// Returns the entity IDs whose bounds overlap the requested cell.
    ///
    /// The returned slice preserves input order and remains valid until the
    /// next mutable operation on this index.
    #[must_use]
    pub fn query_cell(&self, cell_x: i32, cell_y: i32) -> &[EntityId] {
        let key = cell_key(cell_x, cell_y);
        match self.cells.binary_search_by_key(&key, |range| range.key) {
            Ok(index) => {
                let range = self.cells[index];
                &self.entity_ids[range.start..range.end]
            }
            Err(_) => &[],
        }
    }

    /// Returns the number of occupied cells in the current snapshot.
    #[must_use]
    pub fn occupied_cell_count(&self) -> usize {
        self.cells.len()
    }

    /// Returns the total number of entity-to-cell memberships in the snapshot.
    #[must_use]
    pub fn membership_count(&self) -> usize {
        self.entity_ids.len()
    }

    /// Returns the configured edge length of a square grid cell.
    #[must_use]
    pub const fn cell_size(&self) -> i32 {
        self.cell_size
    }
}

/// Packs signed cell coordinates into one collision-free 64-bit key.
///
/// The bit representation is used only for identity and deterministic sorting;
/// no arithmetic is performed on the packed value.
fn cell_key(cell_x: i32, cell_y: i32) -> u64 {
    (u64::from(cell_x as u32) << 32) | u64::from(cell_y as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entity(id: u32, bounds: (i32, i32, i32, i32)) -> SpatialEntity {
        SpatialEntity {
            id: EntityId(id),
            bounds: Aabb2i32::new(bounds.0, bounds.1, bounds.2, bounds.3)
                .expect("test bounds must be non-empty"),
        }
    }

    #[test]
    fn half_open_bounds_do_not_spill_across_exact_cell_edges() {
        let mut index = SpatialIndex2D::new(128).expect("positive cell size");
        index
            .rebuild(&[entity(7, (0, 0, 128, 128))])
            .expect("small bounds fit");

        assert_eq!(index.query_cell(0, 0), &[EntityId(7)]);
        assert!(index.query_cell(1, 0).is_empty());
        assert!(index.query_cell(0, 1).is_empty());
        assert_eq!(index.membership_count(), 1);
    }

    #[test]
    fn negative_coordinates_use_euclidean_cell_division() {
        let mut index = SpatialIndex2D::new(128).expect("positive cell size");
        index
            .rebuild(&[entity(3, (-1, -1, 1, 1))])
            .expect("bounds fit");

        for cell_y in -1..=0 {
            for cell_x in -1..=0 {
                assert_eq!(index.query_cell(cell_x, cell_y), &[EntityId(3)]);
            }
        }
        assert_eq!(index.membership_count(), 4);
    }

    #[test]
    fn query_matches_a_linear_scan_for_every_test_cell() {
        let entities = [
            entity(9, (-130, -40, -2, 8)),
            entity(2, (0, 0, 128, 128)),
            entity(5, (127, 127, 260, 260)),
            entity(1, (400, -100, 520, 20)),
            entity(7, (-256, -256, 256, 256)),
        ];
        let mut index = SpatialIndex2D::new(128).expect("positive cell size");
        index.rebuild(&entities).expect("test scene fits");

        for cell_y in -3..=4 {
            for cell_x in -3..=4 {
                let expected: Vec<_> = entities
                    .iter()
                    .filter(|entity| {
                        entity
                            .bounds
                            .overlaps_cell(cell_x, cell_y, index.cell_size())
                    })
                    .map(|entity| entity.id)
                    .collect();

                assert_eq!(index.query_cell(cell_x, cell_y), expected);
            }
        }
    }

    #[test]
    fn buckets_preserve_source_entity_iteration_order() {
        let mut index = SpatialIndex2D::new(64).expect("positive cell size");
        index
            .rebuild(&[entity(8, (1, 1, 2, 2)), entity(2, (3, 3, 4, 4))])
            .expect("bounds fit");

        assert_eq!(index.query_cell(0, 0), &[EntityId(8), EntityId(2)]);
    }

    #[test]
    fn rebuilding_replaces_the_previous_frame() {
        let mut index = SpatialIndex2D::new(128).expect("positive cell size");
        index
            .rebuild(&[entity(1, (0, 0, 8, 8))])
            .expect("first frame fits");
        index.rebuild(&[]).expect("empty frame is valid");

        assert_eq!(index.occupied_cell_count(), 0);
        assert_eq!(index.membership_count(), 0);
        assert!(index.query_cell(0, 0).is_empty());
    }

    #[test]
    fn invalid_sizes_and_empty_bounds_are_rejected() {
        assert_eq!(
            SpatialIndex2D::new(0).err(),
            Some(SpatialIndexError::InvalidCellSize)
        );
        assert_eq!(
            Aabb2i32::new(5, 0, 5, 1).err(),
            Some(SpatialIndexError::InvalidBounds)
        );
        assert_eq!(
            Aabb2i32::new(0, 4, 1, 4).err(),
            Some(SpatialIndexError::InvalidBounds)
        );
    }
}
