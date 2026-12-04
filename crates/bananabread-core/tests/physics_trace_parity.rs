//! Deterministic 3D movement traces comparing the source-style cache with
//! the adaptive broad phase.
//!
//! The trace fixture includes a recursive static AABB octree, Sour's
//! fuzzycollidesolid() and default COLLIDE_ELLIPSE contact equations,
//! per-physics-step movement, ten spatial
//! subdivisions, collision projection and the source's bounded retry loop.
//! The trace runner uses centi-unit fixed-point coordinates and quantizes
//! contact normals only for its projection loop; the ellipse helper itself
//! returns and tests the unquantized source normal.
//!
//! This is a complete trace for the deliberately small fixture physics model.
//! Source rules are transcribed from the pinned Sour revision:
//! - game/src/engine/physics.cpp: collide(), plcollide(), ellipsecollide(),
//!   moveplayer() and updatedynentcache();
//! - game/src/engine/octa.h: octaboxoverlap() / loopoctabox().
//!   See docs/movement-reference.md for the pinned source revision and context.
//!
//! The fixture's solid axis-aligned cube leaf uses the source's
//! fuzzycollidesolid() face selection for default COLLIDE_ELLIPSE entities.
//! It is NOT a bit-for-bit reproduction of Sour's original deformed cube clip
//! planes, MPR OBB/Capsule paths, exact floating-point trajectory accumulation,
//! full floor/step-up state machine, or game callback dynentcollide(). Those
//! require the full original engine and dedicated source fixtures.

mod support;

use bananabread_core::spatial::{Aabb2i32, EntityId};
use bananabread_core::spatial_runtime::{
    AdaptiveDynEntCache, BroadPhaseConfig, DynamicEntity, SpatialLayout,
};
use std::collections::{HashMap, HashSet};
use support::{bounds, SourceDynEntCache};

// Fixture coordinates are fixed-point centi-units. Sour's world-space
// player defaults are radius=4.1, eyeheight=14 and aboveeye=1.
const COORD_SCALE: i32 = 100;
const WORLD_SIZE: i32 = 16_384 * COORD_SCALE;
const PHYS_STEPS: u32 = 4;
const MOVERES: u32 = 10;
const PLAYER_RADIUS: i32 = 410;
const PLAYER_EYEHEIGHT: i32 = 1_400;
const PLAYER_ABOVEEYE: i32 = 100;
const PLAYER_MAX_SPEED: i32 = 100;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Box3 {
    min: [i32; 3],
    max: [i32; 3],
}

impl Box3 {
    fn intersects(self, other: Self) -> bool {
        (0..3).all(|axis| self.max[axis] > other.min[axis] && self.min[axis] < other.max[axis])
    }
}

#[derive(Debug)]
enum OctreeKind {
    Empty,
    Solid,
    Branch(Vec<OctreeNode>),
}

#[derive(Debug)]
struct OctreeNode {
    bounds: Box3,
    kind: OctreeKind,
}

#[derive(Debug)]
struct StaticOctree {
    root: OctreeNode,
}

impl StaticOctree {
    fn new(world_size: i32, solid_cells: &[(i32, i32, i32)]) -> Self {
        let solid_cells: HashSet<_> = solid_cells.iter().copied().collect();
        let root_bounds = Box3 {
            min: [0, 0, 0],
            max: [world_size, world_size, world_size],
        };
        Self {
            root: Self::build_node(root_bounds, 4, world_size / 16, &solid_cells),
        }
    }

    fn empty(world_size: i32) -> Self {
        Self::new(world_size, &[])
    }

    fn build_node(
        bounds: Box3,
        depth: u32,
        leaf_size: i32,
        solid_cells: &HashSet<(i32, i32, i32)>,
    ) -> OctreeNode {
        let contains_solid = solid_cells.iter().any(|&(x, y, z)| {
            let cell = Box3 {
                min: [x * leaf_size, y * leaf_size, z * leaf_size],
                max: [
                    (x + 1) * leaf_size,
                    (y + 1) * leaf_size,
                    (z + 1) * leaf_size,
                ],
            };
            bounds.intersects(cell)
        });

        if !contains_solid {
            return OctreeNode {
                bounds,
                kind: OctreeKind::Empty,
            };
        }

        if depth == 0 {
            return OctreeNode {
                bounds,
                kind: OctreeKind::Solid,
            };
        }

        let half = (bounds.max[0] - bounds.min[0]) / 2;
        let mut children = Vec::with_capacity(8);
        for child in 0..8 {
            let min = [
                bounds.min[0] + if child & 1 != 0 { half } else { 0 },
                bounds.min[1] + if child & 2 != 0 { half } else { 0 },
                bounds.min[2] + if child & 4 != 0 { half } else { 0 },
            ];
            let child_bounds = Box3 {
                min,
                max: [min[0] + half, min[1] + half, min[2] + half],
            };
            children.push(Self::build_node(
                child_bounds,
                depth - 1,
                leaf_size,
                solid_cells,
            ));
        }

        OctreeNode {
            bounds,
            kind: OctreeKind::Branch(children),
        }
    }

    fn collide(&self, body: Body, direction: [i32; 3]) -> (Option<[i32; 3]>, u32) {
        let bounds = body.bounds3();
        let mut visits = 0;
        let contact = Self::visit(&self.root, body, bounds, direction, &mut visits);
        (contact, visits)
    }

    fn visit(
        node: &OctreeNode,
        body: Body,
        body_bounds: Box3,
        direction: [i32; 3],
        visits: &mut u32,
    ) -> Option<[i32; 3]> {
        if !node.bounds.intersects(body_bounds) {
            return None;
        }
        *visits += 1;

        match &node.kind {
            OctreeKind::Empty => None,
            OctreeKind::Solid => source_fuzzy_solid_contact(body, direction, node.bounds, 0.0),
            OctreeKind::Branch(children) => {
                // Source octacollide() uses loopoctabox(), which computes an
                // 8-bit octant mask and visits only intersecting children in
                // ascending source octant order.
                let possible = octabox_overlap_mask(node.bounds, body_bounds);
                for (index, child) in children.iter().enumerate() {
                    if possible & (1 << index) == 0 {
                        continue;
                    }
                    if let Some(normal) = Self::visit(child, body, body_bounds, direction, visits) {
                        return Some(normal);
                    }
                }
                None
            }
        }
    }
}

/// Mirrors octa.h's octaboxoverlap() bit mask for loopoctabox().
///
/// Octant index bits are X=0, Y=1, Z=2. AABB bounds are half-open, and the
/// caller has already added Sour's one-unit upper-corner guard.
fn octabox_overlap_mask(node: Box3, body: Box3) -> u8 {
    let midpoint = [
        node.min[0] + (node.max[0] - node.min[0]) / 2,
        node.min[1] + (node.max[1] - node.min[1]) / 2,
        node.min[2] + (node.max[2] - node.min[2]) / 2,
    ];
    let mut possible = 0xff_u8;

    if midpoint[2] <= body.min[2] {
        possible &= 0xf0;
    } else if midpoint[2] >= body.max[2] {
        possible &= 0x0f;
    }
    if midpoint[1] <= body.min[1] {
        possible &= 0xcc;
    } else if midpoint[1] >= body.max[1] {
        possible &= 0x33;
    }
    if midpoint[0] <= body.min[0] {
        possible &= 0xaa;
    } else if midpoint[0] >= body.max[0] {
        possible &= 0x55;
    }

    possible
}

/// Transcription of Sour's fuzzycollidesolid() face selection for the
/// default COLLIDE_ELLIPSE player volume (EntCapsule broad bounds).
///
/// The source tests six visible cube faces in enum order, applies the movement
/// cutoff and z-margin rules, then keeps the accepted face with the greatest
/// signed separation. This deliberately differs from a generic minimum-axis
/// penetration normal.
fn source_fuzzy_solid_contact(
    body: Body,
    direction: [i32; 3],
    cube: Box3,
    cutoff: f32,
) -> Option<[i32; 3]> {
    let size = cube.max[0] - cube.min[0];
    let half = size as f32 * 0.5;
    if ((body.position[0] - cube.min[0]) as f32 - half).abs() > body.radius as f32 + half
        || ((body.position[1] - cube.min[1]) as f32 - half).abs() > body.radius as f32 + half
        || body.position[2] + body.aboveeye < cube.min[2]
        || body.position[2] - body.eyeheight > cube.max[2]
    {
        return None;
    }

    // Sour's fully-solid fixture cube has every side marked visible.
    let sides = [
        (
            cube.min[0] - (body.position[0] + body.radius),
            -(direction[0] as f32),
            -(body.radius as f32),
            [-1, 0, 0],
        ),
        (
            body.position[0] - body.radius - cube.max[0],
            direction[0] as f32,
            -(body.radius as f32),
            [1, 0, 0],
        ),
        (
            cube.min[1] - (body.position[1] + body.radius),
            -(direction[1] as f32),
            -(body.radius as f32),
            [0, -1, 0],
        ),
        (
            body.position[1] - body.radius - cube.max[1],
            direction[1] as f32,
            -(body.radius as f32),
            [0, 1, 0],
        ),
        (
            cube.min[2] - (body.position[2] + body.aboveeye),
            -(direction[2] as f32),
            body.zmargin as f32 - (body.eyeheight + body.aboveeye) as f32 / 4.0,
            [0, 0, -1],
        ),
        (
            body.position[2] - body.eyeheight - cube.max[2],
            direction[2] as f32,
            body.zmargin as f32 - (body.eyeheight + body.aboveeye) as f32 / 3.0,
            [0, 0, 1],
        ),
    ];

    let direction_magnitude = ((direction[0] * direction[0]
        + direction[1] * direction[1]
        + direction[2] * direction[2]) as f32)
        .sqrt();
    let direction_is_zero = direction == [0, 0, 0];
    let mut best_distance = -1.0e10_f32;
    let mut best_normal = None;

    for (distance, dot, margin, normal) in sides {
        if distance > 0 {
            // Mirrors CHECKSIDE's early return when any cube axis is separated.
            return None;
        }
        if distance as f32 <= best_distance {
            continue;
        }
        if !direction_is_zero {
            if dot >= -cutoff * direction_magnitude {
                continue;
            }
            if body.entity_type < 3 && dot < 0.0 && (distance as f32) < margin {
                continue;
            }
        }
        best_normal = Some(normal);
        best_distance = distance as f32;
    }

    best_normal
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Body {
    id: EntityId,
    position: [i32; 3],
    radius: i32,
    eyeheight: i32,
    aboveeye: i32,
    // Sour's default player collision shape is COLLIDE_ELLIPSE. Keep its
    // per-axis radii and yaw so narrow-phase fixtures use ellipsecollide(),
    // while radius remains the conservative broad-phase/cache bound.
    xradius: i32,
    yradius: i32,
    yaw_degrees: i32,
    zmargin: i32,
    entity_type: u8,
    alive: bool,
}

fn source_integer_world(value: i32) -> i32 {
    // Rust integer division truncates toward zero, matching C++ int(float).
    (value / COORD_SCALE) * COORD_SCALE
}

impl Body {
    fn bounds3(self) -> Box3 {
        // Sour's collide() truncates the float bounds to integer world units,
        // then adds one whole world unit to the maximum corner. Convert that
        // integer box back to the fixture's centi-unit coordinate space.
        Box3 {
            min: [
                source_integer_world(self.position[0] - self.radius),
                source_integer_world(self.position[1] - self.radius),
                source_integer_world(self.position[2] - self.eyeheight),
            ],
            max: [
                source_integer_world(self.position[0] + self.radius) + COORD_SCALE,
                source_integer_world(self.position[1] + self.radius) + COORD_SCALE,
                source_integer_world(self.position[2] + self.aboveeye) + COORD_SCALE,
            ],
        }
    }

    fn bounds2(self) -> Aabb2i32 {
        bounds(
            self.position[0] - self.radius,
            self.position[1] - self.radius,
            self.position[0] + self.radius,
            self.position[1] + self.radius,
        )
    }

    fn dynamic(self) -> DynamicEntity {
        DynamicEntity::new(self.id, self.bounds2(), self.alive)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Contact {
    Static,
    Dynamic(EntityId),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct TraceEvent {
    physics_step: u32,
    substep: u32,
    attempt: u32,
    position: [i32; 3],
    direction: [i32; 3],
    contact: Option<Contact>,
    octree_nodes_visited: u32,
    dynamic_candidates_examined: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct PhysicsTrace {
    final_position: [i32; 3],
    events: Vec<TraceEvent>,
    // Position updates applied to the remaining entities in source iteration
    // order after the player mover, within the same physics-cache generation.
    sequential_entity_updates: Vec<(usize, u32, EntityId, [i32; 3])>,
    static_contacts: u32,
    dynamic_contacts: u32,
    total_octree_nodes_visited: u64,
    total_dynamic_candidates_examined: u64,
}

trait CandidateCache {
    fn begin_frame(&mut self);
    fn query_cell(&mut self, x: i32, y: i32) -> Vec<EntityId>;
    fn set_entity_state(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool);
    fn finish_entity_move(&mut self, id: EntityId);
}

impl CandidateCache for SourceDynEntCache {
    fn begin_frame(&mut self) {
        SourceDynEntCache::begin_frame(self);
    }

    fn query_cell(&mut self, x: i32, y: i32) -> Vec<EntityId> {
        SourceDynEntCache::query_cell(self, x, y)
    }

    fn set_entity_state(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool) {
        SourceDynEntCache::set_entity_state(self, id, bounds, alive);
    }

    fn finish_entity_move(&mut self, id: EntityId) {
        SourceDynEntCache::finish_entity_move(self, id);
    }
}

struct AdaptiveCache(AdaptiveDynEntCache);

impl CandidateCache for AdaptiveCache {
    fn begin_frame(&mut self) {
        self.0.begin_frame();
    }

    fn query_cell(&mut self, x: i32, y: i32) -> Vec<EntityId> {
        self.0
            .query_cell(x, y)
            .expect("adaptive cell query must succeed")
            .to_vec()
    }

    fn set_entity_state(&mut self, id: EntityId, bounds: Aabb2i32, alive: bool) {
        self.0
            .set_entity_state(id, bounds, alive)
            .expect("moved entity must be known");
    }

    fn finish_entity_move(&mut self, id: EntityId) {
        self.0
            .finish_entity_move(id)
            .expect("moved entity must be known");
    }
}

/// Source-level transcription of Sour's COLLIDE_ELLIPSE narrow phase.
///
/// The broad phase is still 2D and conservative, as in Sour. This function
/// reproduces the angle-dependent ellipse radii, vertical separation,
/// movement-direction gate and contact-normal selection from ellipsecollide().
fn source_ellipse_contact(body: Body, direction: [i32; 3], other: Body) -> Option<[f32; 3]> {
    let below = (other.position[2] - other.eyeheight) - (body.position[2] + body.aboveeye);
    let above = (body.position[2] - body.eyeheight) - (other.position[2] + other.aboveeye);
    if below >= 0 || above >= 0 {
        return None;
    }

    // The source plcollide() call passes a zero center offset for physents.
    let x = (other.position[0] - body.position[0]) as f32;
    let y = (other.position[1] - body.position[1]) as f32;
    let angle = y.atan2(x);
    let radians_per_degree = std::f32::consts::PI / 180.0;
    let body_angle = angle - (body.yaw_degrees as f32 + 90.0) * radians_per_degree;
    let other_angle = angle - (other.yaw_degrees as f32 + 90.0) * radians_per_degree;

    let dx = body.xradius as f32 * body_angle.cos();
    let dy = body.yradius as f32 * body_angle.sin();
    let ex = other.xradius as f32 * other_angle.cos();
    let ey = other.yradius as f32 * other_angle.sin();
    let distance = (x * x + y * y).sqrt() - (dx * dx + dy * dy).sqrt() - (ex * ex + ey * ey).sqrt();

    if distance >= 0.0 {
        return None;
    }

    let vertical_gap = if body.position[2] < other.position[2] {
        below as f32
    } else {
        above as f32
    };
    let direction_is_zero = direction == [0, 0, 0];
    let moving_into_horizontal_contact = (x * direction[0] as f32 + y * direction[1] as f32) > 0.0;

    if distance > vertical_gap && (direction_is_zero || moving_into_horizontal_contact) {
        let magnitude = (x * x + y * y).sqrt();
        if magnitude > 0.0 {
            return Some([-x / magnitude, -y / magnitude, 0.0]);
        }
    }

    // Preserve the source's vertical contact gates. ENT_INANIMATE is 2.
    if body.position[2] < other.position[2] {
        if direction_is_zero
            || (direction[2] > 0
                && (body.entity_type >= 2
                    || below as f32
                        >= body.zmargin as f32 - (body.eyeheight + body.aboveeye) as f32 / 4.0))
        {
            return Some([0.0, 0.0, -1.0]);
        }
    } else if direction_is_zero
        || (direction[2] < 0
            && (body.entity_type >= 2
                || above as f32
                    >= body.zmargin as f32 - (body.eyeheight + body.aboveeye) as f32 / 3.0))
    {
        return Some([0.0, 0.0, 1.0]);
    }

    // ellipsecollide() increments collideinside but returns false here.
    None
}

#[allow(clippy::too_many_arguments)] // Keep the source-shaped query parameters explicit in this fixture.
fn dynamic_contact(
    body: Body,
    direction: [i32; 3],
    bodies: &[Body],
    body_order: &HashMap<EntityId, usize>,
    cache: &mut impl CandidateCache,
    cell_size: i32,
    grid_width: i32,
    grid_height: i32,
) -> (Option<(Contact, [i32; 3])>, u32) {
    let Some((min_x, min_y, max_x, max_y)) =
        body.bounds2()
            .source_update_cell_range(cell_size, grid_width, grid_height)
    else {
        return (None, 0);
    };

    let mut examined = 0;

    // Sour's loopdynentcache visits X cells outside and Y cells inside.
    for cell_x in min_x..=max_x {
        for cell_y in min_y..=max_y {
            for candidate_id in cache.query_cell(cell_x, cell_y) {
                if candidate_id == body.id {
                    continue;
                }

                let Some(&order) = body_order.get(&candidate_id) else {
                    continue;
                };
                let other = bodies[order];
                if !other.alive {
                    continue;
                }
                examined += 1;

                if let Some(normal) = source_ellipse_contact(body, direction, other) {
                    // This trace uses integer positions and directions. Keep
                    // the exact float normal in source_ellipse_contact() tests,
                    // then quantize only for the fixture's integer projection.
                    let quantized = normal.map(|component| {
                        if component > 0.5 {
                            1
                        } else if component < -0.5 {
                            -1
                        } else {
                            0
                        }
                    });
                    return (Some((Contact::Dynamic(candidate_id), quantized)), examined);
                }
            }
        }
    }

    (None, examined)
}

fn run_trace(
    mut cache: impl CandidateCache,
    mut bodies: Vec<Body>,
    octree: &StaticOctree,
    world_size: i32,
    cell_size: i32,
) -> PhysicsTrace {
    let body_order: HashMap<_, _> = bodies
        .iter()
        .enumerate()
        .map(|(order, body)| (body.id, order))
        .collect();
    let player_id = bodies[0].id;
    let player_order = body_order[&player_id];
    let grid_width = world_size / cell_size;
    let grid_height = grid_width;
    // Keep the nominal source PHYSFRAMETIME=5ms and maxspeed=100
    // world-units/second. A centi-unit fixture therefore moves 50 units per
    // physics step, divided into ten 5-centi-unit collision subdivisions.
    let per_physics_step = PLAYER_MAX_SPEED * COORD_SCALE * 5 / 1_000;
    let per_substep = per_physics_step / MOVERES as i32;

    let mut events = Vec::new();
    let mut sequential_entity_updates = Vec::new();
    let mut static_contacts = 0;
    let mut dynamic_contacts = 0;
    let mut total_octree_nodes_visited = 0_u64;
    let mut total_dynamic_candidates_examined = 0_u64;

    // updateworld() calls physicsframe() once, then advances remote players,
    // AI, movables and monsters before it calls moveplayer() for the local
    // player. These fixture targets stand in for those earlier dynamic movers.
    // All updates share this one source-cache generation.
    cache.begin_frame();
    for (order, body) in bodies.iter_mut().enumerate() {
        if order == player_order || !body.alive {
            continue;
        }
        for physics_step in 0..PHYS_STEPS {
            body.position[1] += per_physics_step * order as i32;
            let moved = *body;
            cache.set_entity_state(moved.id, moved.bounds2(), moved.alive);
            cache.finish_entity_move(moved.id);
            sequential_entity_updates.push((order, physics_step, moved.id, moved.position));
        }
    }

    // The local player's complete moveplayer() sequence happens after the
    // other updateworld() movers have run for this presentation frame.
    for physics_step in 0..PHYS_STEPS {
        let mut direction = [per_substep, 0, 0];
        let mut substep = 0;
        let mut collisions = 0;
        let mut attempt = 0;

        while substep < MOVERES {
            attempt += 1;
            let old_position = bodies[player_order].position;
            for axis in 0..3 {
                bodies[player_order].position[axis] += direction[axis];
            }

            let moved_body = bodies[player_order];
            // A fresh source cache miss scans live physent pointers, so it
            // must see this temporary substep position immediately. Existing
            // cache hits remain frozen until finish_entity_move() below.
            cache.set_entity_state(player_id, moved_body.bounds2(), moved_body.alive);

            let (static_normal, octree_visits) = octree.collide(moved_body, direction);
            total_octree_nodes_visited += u64::from(octree_visits);

            // Mirrors collide(): static octree collision short-circuits the
            // dynamic-player broad phase when a static contact is found.
            let (contact, dynamic_examined) = if let Some(normal) = static_normal {
                (Some((Contact::Static, normal)), 0)
            } else {
                dynamic_contact(
                    moved_body,
                    direction,
                    &bodies,
                    &body_order,
                    &mut cache,
                    cell_size,
                    grid_width,
                    grid_height,
                )
            };
            total_dynamic_candidates_examined += u64::from(dynamic_examined);

            if let Some((kind, normal)) = contact {
                bodies[player_order].position = old_position;
                // collide()/move() restores d->o on failure before trying
                // another spatial subdivision. Fresh misses must see it.
                let restored = bodies[player_order];
                cache.set_entity_state(player_id, restored.bounds2(), restored.alive);
                let dot =
                    direction[0] * normal[0] + direction[1] * normal[1] + direction[2] * normal[2];
                for axis in 0..3 {
                    direction[axis] -= normal[axis] * dot;
                }

                match kind {
                    Contact::Static => static_contacts += 1,
                    Contact::Dynamic(_) => dynamic_contacts += 1,
                }

                events.push(TraceEvent {
                    physics_step,
                    substep,
                    attempt,
                    position: bodies[player_order].position,
                    direction,
                    contact: Some(kind),
                    octree_nodes_visited: octree_visits,
                    dynamic_candidates_examined: dynamic_examined,
                });

                // Mirrors moveplayer's discrete-step retry:
                // a failed move repeats this substep until five collisions
                // have been counted for the current 5 ms physics step.
                collisions += 1;
                if collisions < 5 {
                    continue;
                }
                substep += 1;
            } else {
                events.push(TraceEvent {
                    physics_step,
                    substep,
                    attempt,
                    position: bodies[player_order].position,
                    direction,
                    contact: None,
                    octree_nodes_visited: octree_visits,
                    dynamic_candidates_examined: dynamic_examined,
                });
                substep += 1;
            }
        }

        // Sour's moveplayer() calls updatedynentcache() after all moveres
        // subdivisions for each nominal physics step, while retaining this
        // physicsframe() generation.
        let player = bodies[player_order];
        cache.finish_entity_move(player_id);
    }

    PhysicsTrace {
        final_position: bodies[player_order].position,
        events,
        sequential_entity_updates,
        static_contacts,
        dynamic_contacts,
        total_octree_nodes_visited,
        total_dynamic_candidates_examined,
    }
}

fn run_against_all_layouts(
    bodies: Vec<Body>,
    octree: &StaticOctree,
    cell_size: i32,
) -> (SpatialLayout, PhysicsTrace) {
    let entities: Vec<_> = bodies.iter().copied().map(Body::dynamic).collect();
    let world_width = WORLD_SIZE / cell_size;
    let config = BroadPhaseConfig {
        build_after_cache_misses: 1,
        ..BroadPhaseConfig::default()
    };

    let source = SourceDynEntCache::new(cell_size, world_width, world_width, &entities);
    let source_trace = run_trace(source, bodies.clone(), octree, WORLD_SIZE, cell_size);

    let adaptive =
        AdaptiveDynEntCache::with_config(cell_size, world_width, world_width, &entities, config)
            .expect("adaptive broad phase should initialize");
    let layout = adaptive.layout();
    let adaptive_trace = run_trace(
        AdaptiveCache(adaptive),
        bodies,
        octree,
        WORLD_SIZE,
        cell_size,
    );

    assert_eq!(
        adaptive_trace, source_trace,
        "full physics trace differed for {layout:?} with cell size {cell_size}"
    );

    (layout, adaptive_trace)
}

fn player_at(id: u32, x: i32, y: i32, z: i32) -> Body {
    Body {
        id: EntityId(id),
        position: [x, y, z],
        radius: PLAYER_RADIUS,
        eyeheight: PLAYER_EYEHEIGHT,
        aboveeye: PLAYER_ABOVEEYE,
        xradius: PLAYER_RADIUS,
        yradius: PLAYER_RADIUS,
        yaw_degrees: 0,
        zmargin: 0,
        entity_type: 0,
        alive: true,
    }
}

#[test]
fn source_ellipse_narrow_phase_respects_axis_radii_and_move_direction() {
    let mover = Body {
        radius: 100 * COORD_SCALE,
        xradius: 20 * COORD_SCALE,
        yradius: 100 * COORD_SCALE,
        ..player_at(
            100,
            1_000 * COORD_SCALE,
            1_000 * COORD_SCALE,
            1_000 * COORD_SCALE,
        )
    };
    let distant_on_minor_axis = Body {
        radius: 100 * COORD_SCALE,
        xradius: 80 * COORD_SCALE,
        yradius: 80 * COORD_SCALE,
        ..player_at(
            700,
            1_000 * COORD_SCALE,
            1_180 * COORD_SCALE,
            1_000 * COORD_SCALE,
        )
    };

    // At this bearing, Sour's ellipsecollide() projects the mover's xradius.
    // 20 + 80 is below the 180-unit center separation, despite both entities
    // having a 100-unit conservative broad-phase radius.
    assert_eq!(
        source_ellipse_contact(mover, [0, 1, 0], distant_on_minor_axis),
        None
    );

    let close_on_same_axis = Body {
        position: [
            1_000 * COORD_SCALE,
            1_090 * COORD_SCALE,
            1_000 * COORD_SCALE,
        ],
        ..distant_on_minor_axis
    };
    assert!(source_ellipse_contact(mover, [0, 1, 0], close_on_same_axis).is_some());

    // The same overlap is not a horizontal collision when motion points away.
    assert_eq!(
        source_ellipse_contact(mover, [0, -1, 0], close_on_same_axis),
        None
    );
}
#[test]
fn source_fuzzy_solid_contact_uses_face_order_direction_and_margin() {
    let cube = Box3 {
        min: [
            4_096 * COORD_SCALE,
            2_048 * COORD_SCALE,
            2_048 * COORD_SCALE,
        ],
        max: [
            5_120 * COORD_SCALE,
            3_072 * COORD_SCALE,
            3_072 * COORD_SCALE,
        ],
    };
    let touching = player_at(
        1,
        4_096 * COORD_SCALE - PLAYER_RADIUS,
        2_560 * COORD_SCALE,
        2_560 * COORD_SCALE,
    );

    // At exact contact, moving into the left face selects O_LEFT.
    assert_eq!(
        source_fuzzy_solid_contact(touching, [1, 0, 0], cube, 0.0),
        Some([-1, 0, 0])
    );

    // Moving away rejects the same face, and the far opposite face is outside
    // the player's negative radius margin.
    assert_eq!(
        source_fuzzy_solid_contact(touching, [-1, 0, 0], cube, 0.0),
        None
    );

    // Source CHECKSIDE ignores a horizontal face after penetration exceeds
    // the player's radius margin, instead of inventing a recovery normal.
    let deeply_overlapping = Body {
        position: [
            4_197 * COORD_SCALE,
            2_560 * COORD_SCALE,
            2_560 * COORD_SCALE,
        ],
        ..touching
    };
    assert_eq!(
        source_fuzzy_solid_contact(deeply_overlapping, [1, 0, 0], cube, 0.0),
        None
    );
}

#[test]
fn source_octabox_overlap_mask_matches_half_open_child_intersections() {
    let root = Box3 {
        min: [0, 0, 0],
        max: [128, 128, 128],
    };
    let children: Vec<_> = (0..8)
        .map(|index| {
            let min = [
                if index & 1 != 0 { 64 } else { 0 },
                if index & 2 != 0 { 64 } else { 0 },
                if index & 4 != 0 { 64 } else { 0 },
            ];
            Box3 {
                min,
                max: [min[0] + 64, min[1] + 64, min[2] + 64],
            }
        })
        .collect();

    for min_x in [0, 1, 63, 64, 65, 127] {
        for min_y in [0, 63, 64, 65, 127] {
            for min_z in [0, 63, 64, 65, 127] {
                let body = Box3 {
                    min: [min_x, min_y, min_z],
                    max: [
                        (min_x + 3).min(129),
                        (min_y + 5).min(129),
                        (min_z + 7).min(129),
                    ],
                };
                let mask = octabox_overlap_mask(root, body);
                for (index, child) in children.iter().enumerate() {
                    assert_eq!(
                        mask & (1 << index) != 0,
                        child.intersects(body),
                        "octant {index}, body {body:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn static_octree_contacts_and_movement_substeps_match_for_all_layouts() {
    // One solid leaf in a four-level AABB octree. The player travels along +X
    // through the leaf, hits the wall, projects the remaining movement, and
    // retries the failed spatial subdivision.
    let leaf_size = WORLD_SIZE / 16;
    let octree = StaticOctree::new(WORLD_SIZE, &[(2, 2, 2)]);
    let player = player_at(
        100,
        2 * leaf_size - 6 * COORD_SCALE,
        2 * leaf_size + leaf_size / 2,
        2 * leaf_size + leaf_size / 2,
    );

    for cell_size in [128 * COORD_SCALE, 32 * COORD_SCALE, 8 * COORD_SCALE] {
        let (layout, trace) = run_against_all_layouts(vec![player], &octree, cell_size);
        match cell_size {
            value if value == 128 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::DenseCsr)
            }
            value if value == 32 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::GenerationStamped)
            }
            value if value == 8 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::SparseSorted)
            }
            _ => unreachable!(),
        }

        assert!(trace.static_contacts > 0);
        assert_eq!(trace.dynamic_contacts, 0);
        assert!(trace.total_octree_nodes_visited > 0);
        assert!(trace.events.iter().any(|event| event.attempt > 1));
        assert!(trace
            .events
            .iter()
            .any(|event| event.contact == Some(Contact::Static)));
    }
}

#[test]
fn dynamic_collision_candidate_order_and_incremental_updates_match_for_all_layouts() {
    let octree = StaticOctree::empty(WORLD_SIZE);
    let player = player_at(
        100,
        1_024 * COORD_SCALE,
        2_048 * COORD_SCALE,
        2_048 * COORD_SCALE,
    );
    // The two targets overlap the player after a short movement. Their IDs
    // are deliberately non-monotonic: source iteration order must win.
    let first_target = player_at(
        700,
        1_030 * COORD_SCALE,
        2_048 * COORD_SCALE,
        2_048 * COORD_SCALE,
    );
    let second_target = player_at(
        4,
        1_030 * COORD_SCALE,
        2_048 * COORD_SCALE,
        2_048 * COORD_SCALE,
    );

    for cell_size in [128 * COORD_SCALE, 32 * COORD_SCALE, 8 * COORD_SCALE] {
        let (layout, trace) = run_against_all_layouts(
            vec![player, first_target, second_target],
            &octree,
            cell_size,
        );
        match cell_size {
            value if value == 128 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::DenseCsr)
            }
            value if value == 32 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::GenerationStamped)
            }
            value if value == 8 * COORD_SCALE => {
                assert_eq!(layout, SpatialLayout::SparseSorted)
            }
            _ => unreachable!(),
        }

        assert!(trace.dynamic_contacts > 0);
        assert_eq!(trace.static_contacts, 0);
        assert_eq!(
            trace.sequential_entity_updates.len(),
            PHYS_STEPS as usize * 2
        );
        assert!(trace
            .sequential_entity_updates
            .windows(2)
            .all(|updates| { (updates[0].0, updates[0].1) <= (updates[1].0, updates[1].1) }));
        // The source updateworld() advances each earlier dynamic mover fully
        // before starting the local player's moveplayer() sequence.
        assert!(trace
            .sequential_entity_updates
            .iter()
            .all(|update| update.2 != EntityId(100)));
        assert!(trace.total_octree_nodes_visited > 0);
        assert!(trace.total_dynamic_candidates_examined > 0);
        assert!(trace
            .events
            .iter()
            .any(|event| { event.contact == Some(Contact::Dynamic(EntityId(700))) }));
        assert!(trace.events.iter().any(|event| event.attempt > 1));
    }
}
