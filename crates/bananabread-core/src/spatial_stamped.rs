//! Generation-stamped direct-address spatial buckets.
//!
//! This keeps O(1) lookup from a bounded dense grid, but only visits cells
//! touched by entities during rebuild. It avoids both per-cell allocations
//! and a full-map clear/prefix-sum pass on every frame.

use crate::spatial::{Aabb2i32, EntityId, SpatialEntity, SpatialIndexError};

#[derive(Clone, Copy, Debug, Default)]
struct CellHeader {
    generation: u32,
    count: u32,
    start: u32,
    cursor: u32,
}

/// Contiguous per-cell buckets with O(1) direct addressing and lazy generations.
///
/// The cells table is allocated once for the bounded world. A generation
/// stamp makes untouched cells logically empty without clearing the whole table.
/// active_cells tracks only cells touched by the current entity snapshot, so
/// rebuild work is proportional to actual entity/cell memberships rather than
/// the total map area.
///
/// Entities are filled in input-slice order. Pass entities in the source engine's
/// authoritative iterdynents order to preserve sequential collision behavior.
#[derive(Debug)]
pub struct StampedSpatialIndex2D {
    cell_size: i32,
    grid_width: i32,
    grid_height: i32,
    cells: Vec<CellHeader>,
    active_cells: Vec<usize>,
    entity_ids: Vec<EntityId>,
    generation: u32,
}

impl StampedSpatialIndex2D {
    /// Creates a generation-stamped table for a finite 2D world grid.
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

        let width =
            usize::try_from(grid_width).map_err(|_| SpatialIndexError::InvalidGridDimensions)?;
        let height =
            usize::try_from(grid_height).map_err(|_| SpatialIndexError::InvalidGridDimensions)?;
        let cell_count = width
            .checked_mul(height)
            .ok_or(SpatialIndexError::MembershipCountOverflow)?;

        let mut cells = Vec::new();
        cells
            .try_reserve(cell_count)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        cells.resize(cell_count, CellHeader::default());

        Ok(Self {
            cell_size,
            grid_width,
            grid_height,
            cells,
            active_cells: Vec::new(),
            entity_ids: Vec::new(),
            generation: 0,
        })
    }

    /// Rebuilds the current snapshot without scanning untouched map cells.
    ///
    /// Each rebuild counts memberships only in active cells, assigns contiguous
    /// ranges to those cells, then fills the flat ID array in input order.
    /// Storage capacity is reused between frames.
    pub fn rebuild(&mut self, entities: &[SpatialEntity]) -> Result<(), SpatialIndexError> {
        self.next_generation();
        self.active_cells.clear();
        self.entity_ids.clear();

        // Pass one: count memberships and record each touched cell only once.
        for entity in entities {
            if let Some((min_x, min_y, max_x, max_y)) = self.clipped_cell_range(entity.bounds) {
                for cell_y in min_y..=max_y {
                    for cell_x in min_x..=max_x {
                        let cell = self.cell_index(cell_x, cell_y);
                        let header = &mut self.cells[cell];

                        if header.generation != self.generation {
                            self.active_cells
                                .try_reserve(1)
                                .map_err(|_| SpatialIndexError::AllocationFailed)?;
                            self.active_cells.push(cell);
                            *header = CellHeader {
                                generation: self.generation,
                                count: 0,
                                start: 0,
                                cursor: 0,
                            };
                        }

                        header.count = header
                            .count
                            .checked_add(1)
                            .ok_or(SpatialIndexError::MembershipCountOverflow)?;
                    }
                }
            }
        }

        // Assign each active cell one contiguous region in the flat ID array.
        let mut next_offset = 0_u32;
        for &cell in &self.active_cells {
            let header = &mut self.cells[cell];
            header.start = next_offset;
            header.cursor = next_offset;
            next_offset = next_offset
                .checked_add(header.count)
                .ok_or(SpatialIndexError::MembershipCountOverflow)?;
        }

        let total_memberships = usize::try_from(next_offset)
            .map_err(|_| SpatialIndexError::MembershipCountOverflow)?;
        self.entity_ids
            .try_reserve(total_memberships)
            .map_err(|_| SpatialIndexError::AllocationFailed)?;
        self.entity_ids
            .resize(total_memberships, EntityId(0));

        // Pass two: fill buckets in the source entity iteration order.
        for entity in entities {
            if let Some((min_x, min_y, max_x, max_y)) = self.clipped_cell_range(entity.bounds) {
                for cell_y in min_y..=max_y {
                    for cell_x in min_x..=max_x {
                        let cell = self.cell_index(cell_x, cell_y);
                        let header = &mut self.cells[cell];
                        let destination = usize::try_from(header.cursor)
                            .map_err(|_| SpatialIndexError::MembershipCountOverflow)?;
                        self.entity_ids[destination] = entity.id;
                        header.cursor += 1;
                    }
                }
            }
        }

        Ok(())
    }

    /// Returns the IDs in one occupied cell, preserving input order.
    #[must_use]
    pub fn query_cell(&self, cell_x: i32, cell_y: i32) -> &[EntityId] {
        if cell_x < 0 || cell_y < 0 || cell_x >= self.grid_width || cell_y >= self.grid_height {
            return &[];
        }

        let header = self.cells[self.cell_index(cell_x, cell_y)];
        if header.generation != self.generation {
            return &[];
        }

        let start = header.start as usize;
        let end = start + header.count as usize;
        &self.entity_ids[start..end]
    }

    /// Returns the number of cells touched by the current snapshot.
    #[must_use]
    pub fn occupied_cell_count(&self) -> usize {
        self.active_cells.len()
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

    fn next_generation(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            for header in &mut self.cells {
                header.generation = 0;
            }
            self.generation = 1;
        }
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
        let mut index = StampedSpatialIndex2D::new(128, 4, 4).expect("valid grid");
        index
            .rebuild(&[entity(7, (0, 0, 128, 128))])
            .expect("small bounds fit");

        assert_eq!(index.query_cell(0, 0), &[EntityId(7)]);
        assert!(index.query_cell(1, 0).is_empty());
        assert!(index.query_cell(0, 1).is_empty());
    }

    #[test]
    fn negative_bounds_are_clipped_to_the_world_grid() {
        let mut index = StampedSpatialIndex2D::new(128, 2, 2).expect("valid grid");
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
        let mut index = StampedSpatialIndex2D::new(64, 2, 2).expect("valid grid");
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
        let mut index = StampedSpatialIndex2D::new(128, 4, 4).expect("valid grid");
        index.rebuild(&entities).expect("test scene fits");

        for cell_y in 0..4 {
            for cell_x in 0..4 {
                let expected: Vec<_> = entities
                    .iter()
                    .filter(|entity| entity.bounds.overlaps_cell(cell_x, cell_y, index.cell_size))
                    .map(|entity| entity.id)
                    .collect();

                assert_eq!(index.query_cell(cell_x, cell_y), expected);
            }
        }
    }

    #[test]
    fn rebuild_replaces_old_buckets_and_empty_frames() {
        let mut index = StampedSpatialIndex2D::new(128, 2, 2).expect("valid grid");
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
            StampedSpatialIndex2D::new(0, 1, 1).err(),
            Some(SpatialIndexError::InvalidCellSize)
        );
        assert_eq!(
            StampedSpatialIndex2D::new(128, 0, 1).err(),
            Some(SpatialIndexError::InvalidGridDimensions)
        );
        assert_eq!(
            StampedSpatialIndex2D::new(128, 1, -1).err(),
            Some(SpatialIndexError::InvalidGridDimensions)
        );
    }
}
