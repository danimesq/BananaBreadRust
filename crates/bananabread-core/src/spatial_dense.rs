//! Dense-grid CSR index for bounded world maps.
//!
//! Unlike the sparse sorted prototype in spatial.rs, this representation uses
//! one flat offset table for the finite map grid. It avoids comparison sorting
//! and performs O(1) cell lookup while keeping every bucket contiguous.

use crate::spatial::{Aabb2i32, EntityId, SpatialEntity, SpatialIndexError};

/// Contiguous candidate buckets for a finite 2D world grid.
///
/// Entities are inserted in input-slice order. The caller should therefore
/// provide entities in the source engine's authoritative iteration order if
/// collision resolution depends on which candidate is examined first.
///
/// AABB coverage is clipped to the map's cell rectangle. Negative and
/// out-of-map cells are not queryable, matching a bounded world grid.
#[derive(Debug)]
pub struct DenseSpatialIndex2D {
    cell_size: i32,
    grid_width: i32,
    grid_height: i32,
    cell_count: usize,
    offsets: Vec<usize>,
    cursors: Vec<usize>,
    entity_ids: Vec<EntityId>,
    occupied_cells: usize,
}

impl DenseSpatialIndex2D {
    /// Creates an empty dense grid with the given cell size and grid dimensions.
    pub fn new(
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
    ) -> Result<Self, SpatialIndexError> {
        if cell_size <= 0 {
            return Err(SpatialIndexError::InvalidCellSize);
        }
        if grid_width <= 0 || grid_height <= 0 {
            return Err(SpatialIndexError::InvalidGridDimensions);
        }

        let width = usize::try_from(grid_width)
            .map_err(|_| SpatialIndexError::InvalidGridDimensions)?;
        let height = usize::try_from(grid_height)
            .map_err(|_| SpatialIndexError::InvalidGridDimensions)?;
        let cell_count = width
            .checked_mul(height)
            .ok_or(SpatialIndexError::MembershipCountOverflow)?;
        cell_count
            .checked_add(1)
            .ok_or(SpatialIndexError::MembershipCountOverflow)?;

        Ok(Self {
            cell_size,
            grid_width,
            grid_height,
            cell_count,
            offsets: Vec::new(),
            cursors: Vec::new(),
            entity_ids: Vec::new(),
            occupied_cells: 0,
        })
    }

    /// Rebuilds all buckets from the current entity snapshot.
    ///
    /// The implementation is a two-pass counting/prefix-sum fill:
    /// 1. Count memberships into offsets[cell + 1].
    /// 2. Prefix-sum counts into CSR bucket offsets.
    /// 3. Fill one flat ID array in source entity iteration order.
    ///
    /// All vectors retain capacity across rebuilds. No per-cell heap allocation
    /// and no comparison sort are needed.
    pub fn rebuild(&mut self, entities: &[SpatialEntity]) -> Result<(), SpatialIndexError> {
        self.offsets.clear();
        let offset_count = self.cell_count + 1;
        self.offsets
            .try_reserve(offset_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        self.offsets.resize(offset_count, 0);

        self.cursors.clear();
        self.cursors
            .try_reserve(self.cell_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;

        self.entity_ids.clear();
        self.occupied_cells = 0;

        // Pass one: count how many entities overlap each bounded map cell.
        for entity in entities {
            if let Some((min_x, min_y, max_x, max_y)) = self.clipped_cell_range(entity.bounds) {
                for cell_y in min_y..=max_y {
                    for cell_x in min_x..=max_x {
                        let cell = self.cell_index(cell_x, cell_y);
                        self.offsets[cell + 1] = self.offsets[cell + 1]
                            .checked_add(1)
                            .ok_or(SpatialIndexError::MembershipCountOverflow)?;
                    }
                }
            }
        }

        // Prefix sum converts counts into [start, end) ranges per cell.
        for cell in 0..self.cell_count {
            let count = self.offsets[cell + 1];
            if count > 0 {
                self.occupied_cells += 1;
            }
            self.offsets[cell + 1] = self.offsets[cell]
                .checked_add(count)
                .ok_or(SpatialIndexError::MembershipCountOverflow)?;
        }

        let total_memberships = self.offsets[self.cell_count];
        self.entity_ids
            .try_reserve(total_memberships)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        self.entity_ids
            .resize(total_memberships, EntityId(0));

        self.cursors.extend_from_slice(&self.offsets[..self.cell_count]);

        // Pass two: fill each bucket in the same order as the source entity list.
        for entity in entities {
            if let Some((min_x, min_y, max_x, max_y)) = self.clipped_cell_range(entity.bounds) {
                for cell_y in min_y..=max_y {
                    for cell_x in min_x..=max_x {
                        let cell = self.cell_index(cell_x, cell_y);
                        let destination = self.cursors[cell];
                        self.entity_ids[destination] = entity.id;
                        self.cursors[cell] += 1;
                    }
                }
            }
        }

        Ok(())
    }

    /// Returns the IDs in one cell's contiguous bucket, preserving input order.
    #[must_use]
    pub fn query_cell(&self, cell_x: i32, cell_y: i32) -> &[EntityId] {
        if cell_x < 0
            || cell_y < 0
            || cell_x >= self.grid_width
            || cell_y >= self.grid_height
        {
            return &[];
        }

        let cell = self.cell_index(cell_x, cell_y);
        &self.entity_ids[self.offsets[cell]..self.offsets[cell + 1]]
    }

    /// Returns the number of occupied map cells.
    #[must_use]
    pub const fn occupied_cell_count(&self) -> usize {
        self.occupied_cells
    }

    /// Returns the total number of entity-to-cell memberships.
    #[must_use]
    pub fn membership_count(&self) -> usize {
        self.entity_ids.len()
    }

    /// Returns the configured world cell dimensions.
    #[must_use]
    pub const fn grid_dimensions(&self) -> (i32, i32) {
        (self.grid_width, self.grid_height)
    }

    fn clipped_cell_range(&self, bounds: Aabb2i32) -> Option<(i32, i32, i32, i32)> {
        let (min_x, min_y, max_x, max_y) = bounds.cell_range(self.cell_size);
        let clipped_min_x = min_x.max(0);
        let clipped_min_y = min_y.max(0);
        let clipped_max_x = max_x.min(self.grid_width - 1);
        let clipped_max_y = max_y.min(self.grid_height - 1);

        (clipped_min_x <= clipped_max_x && clipped_min_y <= clipped_max_y).then_some((
            clipped_min_x,
            clipped_min_y,
            clipped_max_x,
            clipped_max_y,
        ))
    }

    #[inline]
    fn cell_index(&self, cell_x: i32, cell_y: i32) -> usize {
        cell_y as usize * self.grid_width as usize + cell_x as usize
    }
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
        let mut index = DenseSpatialIndex2D::new(128, 4, 4).expect("valid grid");
        index
            .rebuild(&[entity(7, (0, 0, 128, 128))])
            .expect("small bounds fit");

        assert_eq!(index.query_cell(0, 0), &[EntityId(7)]);
        assert!(index.query_cell(1, 0).is_empty());
        assert!(index.query_cell(0, 1).is_empty());
        assert_eq!(index.membership_count(), 1);
    }

    #[test]
    fn negative_bounds_are_clipped_to_the_world_grid() {
        let mut index = DenseSpatialIndex2D::new(128, 2, 2).expect("valid grid");
        index
            .rebuild(&[entity(3, (-1, -1, 1, 1))])
            .expect("bounds fit");

        assert_eq!(index.query_cell(0, 0), &[EntityId(3)]);
        assert!(index.query_cell(-1, 0).is_empty());
        assert!(index.query_cell(0, -1).is_empty());
    }

    #[test]
    fn buckets_preserve_source_entity_iteration_order() {
        let entities = [
            entity(9, (1, 1, 2, 2)),
            entity(2, (3, 3, 4, 4)),
            entity(5, (5, 5, 6, 6)),
        ];
        let mut index = DenseSpatialIndex2D::new(64, 2, 2).expect("valid grid");
        index.rebuild(&entities).expect("bounds fit");

        assert_eq!(
            index.query_cell(0, 0),
            &[EntityId(9), EntityId(2), EntityId(5)]
        );
    }

    #[test]
    fn every_bucket_matches_the_linear_scan_in_source_order() {
        let entities = [
            entity(9, (-130, -40, 2, 8)),
            entity(2, (0, 0, 128, 128)),
            entity(5, (127, 127, 260, 260)),
            entity(1, (200, 10, 320, 100)),
            entity(7, (-256, -256, 256, 256)),
        ];
        let mut index = DenseSpatialIndex2D::new(128, 4, 4).expect("valid grid");
        index.rebuild(&entities).expect("test scene fits");

        for cell_y in 0..4 {
            for cell_x in 0..4 {
                let expected: Vec<_> = entities
                    .iter()
                    .filter(|entity| {
                        entity
                            .bounds
                            .overlaps_cell(cell_x, cell_y, index.cell_size)
                    })
                    .map(|entity| entity.id)
                    .collect();

                assert_eq!(index.query_cell(cell_x, cell_y), expected);
            }
        }
    }

    #[test]
    fn rebuild_replaces_old_buckets_and_empty_frames() {
        let mut index = DenseSpatialIndex2D::new(128, 2, 2).expect("valid grid");
        index
            .rebuild(&[entity(1, (0, 0, 8, 8))])
            .expect("first frame fits");
        index.rebuild(&[]).expect("empty frame is valid");

        assert_eq!(index.occupied_cell_count(), 0);
        assert_eq!(index.membership_count(), 0);
        assert!(index.query_cell(0, 0).is_empty());
    }

    #[test]
    fn invalid_cell_sizes_and_grid_dimensions_are_rejected() {
        assert_eq!(
            DenseSpatialIndex2D::new(0, 1, 1).err(),
            Some(SpatialIndexError::InvalidCellSize)
        );
        assert_eq!(
            DenseSpatialIndex2D::new(128, 0, 1).err(),
            Some(SpatialIndexError::InvalidGridDimensions)
        );
        assert_eq!(
            DenseSpatialIndex2D::new(128, 1, -1).err(),
            Some(SpatialIndexError::InvalidGridDimensions)
        );
    }
}
