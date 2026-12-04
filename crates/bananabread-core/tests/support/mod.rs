//! Test-only transcription of the pinned Sour dynamic-entity cache.
//!
//! Source: cfoust/sour game/src/engine/physics.cpp at
//! 2ed2b492d5491dfaf41fb883e6646c666e0f6035.
//! This model mirrors checkdynentcache(), updatedynentcache(),
//! DYNENTHASH and the 1024-slot direct-mapped cache. It is not linked to
//! production code and is intentionally simple enough to audit.

use bananabread_core::spatial::{Aabb2i32, EntityId};
use bananabread_core::spatial_runtime::{source_dynent_hash, DynamicEntity};
use std::collections::HashMap;

#[derive(Default)]
struct ReferenceSlot {
    cell_x: i32,
    cell_y: i32,
    generation: u32,
    entity_ids: Vec<EntityId>,
}

/// Independent, test-only source cache reference.
pub struct SourceDynEntCache {
    cell_size: i32,
    grid_width: i32,
    grid_height: i32,
    generation: u32,
    entities: Vec<DynamicEntity>,
    id_to_order: HashMap<EntityId, usize>,
    slots: Vec<ReferenceSlot>,
}

impl SourceDynEntCache {
    pub fn new(
        cell_size: i32,
        grid_width: i32,
        grid_height: i32,
        entities: &[DynamicEntity],
    ) -> Self {
        let id_to_order = entities
            .iter()
            .enumerate()
            .map(|(order, entity)| (entity.id, order))
            .collect();

        Self {
            cell_size,
            grid_width,
            grid_height,
            generation: 1,
            entities: entities.to_vec(),
            id_to_order,
            slots: (0..1024).map(|_| ReferenceSlot::default()).collect(),
        }
    }

    pub fn begin_frame(&mut self) {
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 || self.generation == 1 {
            for slot in &mut self.slots {
                slot.generation = 0;
            }
        }
        if self.generation == 0 {
            self.generation = 1;
        }
    }

    /// Mirrors the source cache: a miss scans all alive entities in source
    /// iteration order, and a hit returns the frozen candidate vector.
    pub fn query_cell(&mut self, cell_x: i32, cell_y: i32) -> Vec<EntityId> {
        if cell_x < 0 || cell_y < 0 || cell_x >= self.grid_width || cell_y >= self.grid_height {
            return Vec::new();
        }

        let slot_index = source_dynent_hash(cell_x, cell_y);
        let slot = &mut self.slots[slot_index];

        if slot.cell_x != cell_x || slot.cell_y != cell_y || slot.generation != self.generation {
            slot.cell_x = cell_x;
            slot.cell_y = cell_y;
            slot.generation = self.generation;
            slot.entity_ids.clear();

            for entity in &self.entities {
                if entity.alive && entity.bounds.overlaps_cell(cell_x, cell_y, self.cell_size) {
                    slot.entity_ids.push(entity.id);
                }
            }
        }

        slot.entity_ids.clone()
    }

    /// Updates the live pointer-observed state without invoking the append hook.
    pub fn set_entity_state(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool) {
        let order = *self.id_to_order.get(&id).expect("known reference entity");
        self.entities[order].bounds = bounds;
        self.entities[order].alive = alive;
    }

    /// Mirrors updatedynentcache(), called after the mover's complete physics step.
    pub fn finish_entity_move(&mut self, id: EntityId) {
        let order = *self.id_to_order.get(&id).expect("known reference entity");
        let entity = self.entities[order];

        // The source movement path invokes updatedynentcache() only while
        // the moving entity is still CS_ALIVE.
        if entity.alive {
            if let Some((min_x, min_y, max_x, max_y)) = entity.bounds.source_update_cell_range(
                self.cell_size,
                self.grid_width,
                self.grid_height,
            ) {
                // Same source loopdynentcache() nesting: X outside, Y inside.
                for cell_x in min_x..=max_x {
                    for cell_y in min_y..=max_y {
                        let slot = &mut self.slots[source_dynent_hash(cell_x, cell_y)];
                        if slot.cell_x != cell_x
                            || slot.cell_y != cell_y
                            || slot.generation != self.generation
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

    /// Convenience helper for an entity update completed without intervening queries.
    #[allow(dead_code)] // This shared fixture helper is used by only one integration-test crate.
    pub fn update_entity(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool) {
        self.set_entity_state(id, bounds, alive);
        self.finish_entity_move(id);
    }
}

pub fn bounds(min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Aabb2i32 {
    Aabb2i32::new(min_x, min_y, max_x, max_y).expect("fixture AABB must be non-empty")
}
