# Performance strategy and hot-path experiments

**Status: 2026-12-01.** This document starts a performance-focused implementation track. It does not claim that BananaBreadRust is faster than BananaBread/Sour. The current production core is still only the P1/P2 movement placeholder; its tiny tick is not representative of the engine's real workload.

## Source paths worth measuring first

The observations below are tied to the Sour revision recorded in movement-reference.md:

- Sour commit: 2ed2b492d5491dfaf41fb883e6646c666e0f6035
- Map dimensions and scale bounds: [game/src/engine/world.cpp](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/engine/world.cpp)
- File: [game/src/engine/physics.cpp](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/engine/physics.cpp)

### Dynamic-entity broad phase

The source has a concrete scaling cost in its 2D dynamic-entity cell cache:

1. physicsframe() advances the physics-frame generation and invalidates logical cache entries.
2. moveplayer() divides a displacement into moveres spatial collision steps. The call path retries a failed step after collision, with a bounded retry counter.
3. collide() checks the static octree and, when requested, player/dynamic-entity collisions.
4. plcollide() visits every grid cell overlapped by the moving entity and calls checkdynentcache().
5. On a cache miss, checkdynentcache() scans game::numdynents(), filters every live entity by its horizontal bounds, and fills that cell's candidate vector.
6. The result is cached in a 1024-slot direct-mapped table for the current physics-frame generation. A hash collision can evict another cell's cached result.
7. updatedynentcache() adds moved entities to already-materialized cells. It also performs a linear find in each candidate vector to avoid inserting the same pointer twice.

This is a sensible historical compromise: it avoids scanning all entities on every collision test and keeps per-frame cache invalidation cheap. Its weakness is that the first lookup for each distinct cell can still be O(N) in the total number of dynamic entities. As the number of queried cells grows, the same world-wide entity list may be scanned repeatedly.

### Other probable costs

These are candidates to profile, not proven bottlenecks yet:

- The static world collision path descends the octree and checks clip planes. The clip-plane cache is another 1024-entry direct-mapped cache; cache collisions can cause plane regeneration.
- moveplayer() may perform several spatial collision steps and retry after contact. The count and cost of octree visits, narrow-phase checks and retries should be measured before changing the algorithm.
- modifyvelocity() and modifygravity() use pow() for friction/damping. Some velocity-friction cases use a small discrete set of constants and time steps, which may permit a lookup table. Slope damping also depends on a continuous floor-normal term, so it cannot be replaced by the same table without quantization or a different approximation.
- Collision code repeatedly reads pointer-linked entity state. A dense entity store with stable integer IDs may improve locality, but an AoS-to-SoA conversion should be driven by benchmark evidence.
- Rendering cost is a separate budget. Bevy's renderer should be profiled independently from simulation and collision work.

## First experiment: contiguous cell buckets

The prototype in crates/bananabread-core/src/spatial.rs builds a 2D index from one immutable entity snapshot:

- Convert each entity AABB to the cells it overlaps, using half-open bounds and Euclidean division for negative coordinates.
- Emit (cell key, entity ID) memberships into a reusable scratch vector.
- Sort by cell key and entity ID.
- Store all candidate IDs in one contiguous array, with a compact range per occupied cell.
- Query a cell with binary search and return a borrowed slice. The caller still performs the original exact narrow-phase test.

This changes the static-snapshot cost shape from repeated global scans on cell misses to one index build plus local bucket reads:

- Build: O(M log M), where M is the number of entity-to-cell memberships.
- Query: O(log C + K), where C is the number of occupied cells and K is the number of candidates in the requested cell.
- Storage: O(M + C), retained across rebuilds to reduce recurring allocations.

The benchmark at crates/bananabread-core/benches/spatial_broadphase.rs compares complete frame work, not just lookup time. Its source-style baseline models lazy cell filling, the 1024-slot direct-mapped cache, frame invalidation and candidate-vector reuse. The indexed path includes the full rebuild cost plus all queries. It checks the exact candidate ID lists before timing.

The scenario matrix covers map sizes 1,024, 4,096, 16,384 and 65,536, which are powers of two within the 10–16 map-scale range exposed by the pinned Sour world code. The source variable dynentsize defaults to 7 (128 world units per cell), so that is the benchmark cell size; the variable can be configured from 4 to 12 in the source. It varies 128–8,192 entities and 1–512 total cell accesses, with up to 32 distinct cells per frame so repeated accesses exercise the cache-hit path. The source's XOR-based direct-map hash makes collision behavior depend on the map's cell-coordinate range, so a single map size would be misleading.

### Second experiment: bounded dense CSR grid

The map is a finite square and its grid dimensions are known. The second prototype in crates/bananabread-core/src/spatial_dense.rs uses that fact instead of sorting sparse cell keys:

1. Count entity memberships into a flat per-cell offset array.
2. Prefix-sum the counts into contiguous bucket ranges.
3. Fill one contiguous ID array in the source entity iteration order.

The build is O(C + M), where C is the number of map cells and M is the number of entity-to-cell memberships. Query is O(1 + K), where K is the number of candidates in the bucket. It makes no per-cell heap allocations and does not comparison-sort memberships. Its trade-off is O(C + M) storage and zero/prefix-sum work across the whole bounded map, even when only a small region is queried. The grid is clipped to the map bounds, and IDs keep the caller's input order.

### Third experiment: generation-stamped direct-address buckets

The third prototype in crates/bananabread-core/src/spatial_stamped.rs retains direct-address O(1) cell lookup but avoids touching all C cells on every rebuild:

- Each cell has a compact generation/count/start/cursor header allocated once.
- A frame generation marks whether the cell belongs to the current snapshot.
- active_cells records each touched cell only once.
- Rebuild counts only actual memberships, assigns ranges only to active cells, then fills the contiguous ID array in source entity order.
- Queries check the generation stamp, so untouched cells are logically empty without clearing the entire table.

Its steady-state build is O(M + A), where A is the number of occupied cells, and query is O(1 + K). The dense header table still costs O(C) memory once, but there is no O(C) per-frame clear or prefix scan. The trade-off is a bounded world and a small fixed header per possible map cell.

The benchmark compares four complete frame strategies: the source-style direct-mapped cache, sparse sorted index, dense CSR grid, and generation-stamped direct-address buckets. It records the source-cache hits/misses/hash slots for each query sequence, verifies exact ordered candidate IDs for all queried cells before timing, and includes each index's rebuild cost. CI runs this matrix as a non-gating diagnostic; hosted-runner numbers are useful for detecting workload shape and crossover points, not for a stable cross-run speed claim.

## Important integration boundary

The first index prototype is **not wired into gameplay**. The source cache has an incremental mid-frame contract: updatedynentcache() inserts an entity into cells after it moves, while stale entries may remain as conservative extra candidates until the next frame. A read-only CSR index does not implement that behavior.

Before integration, one of these designs must be implemented and measured:

1. A base snapshot index plus a small per-frame mutable overlay for moved entities, preserving the source's conservative candidate semantics.
2. Mutable cell buckets with reusable capacity and a cheap per-entity membership/version scheme.
3. A batched update phase, but only if differential tests prove that changing update order preserves collision and platform-pushing behavior.

Do not choose one solely because its asymptotic notation looks attractive. The correct design must preserve the source's sequential movement/collision semantics and must not lose a possible collider.

## Measurement protocol

Every optimization candidate should report:

- Source revision and exact compile profile.
- CPU, OS, compiler version, optimization flags and benchmark scenario.
- Dynamic entity count, active entity count, unique cell queries per physics frame and entity movement/update count.
- Broad-phase candidate count and narrow-phase collision-test count.
- Cache hits/misses, hash collisions, octree node visits, clip-plane cache hits/misses and collision retries.
- Median, p95 and p99 simulation-step time, not only average FPS.
- Rendering frame time and GPU time separately from simulation.
- Native and WASM results separately. Browser startup, memory and steady-state frame time are different measurements.

Do not change the source 5 ms nominal physics step, time scaling, collision subdivision or collision retry behavior just to improve a benchmark. Those are behavior contracts, not tuning knobs, until parity tests cover the altered behavior.

## Optimization order

1. Establish differential fixtures for movement, collision and entity ordering.
2. Measure the dynamic-entity broad phase and its incremental updates.
3. Measure the static octree/clip-plane path separately.
4. Profile repeated transcendental math and only precompute exact discrete cases.
5. Compare AoS/SoA and flat-node storage using the same maps and collision traces.
6. Profile Bevy presentation separately; change renderer abstraction only when a measured render bottleneck requires it.

A fast broad phase that changes the candidate set is a bug. A faster tick that moves a player differently is also a bug. Performance wins count only when the same fixtures, collision outcomes and deterministic replay checks still pass.

## Current validation boundary

- The spatial index has unit tests for half-open cell edges, negative coordinates, deterministic bucket ordering, frame replacement and equivalence with a linear scan across a test grid.
- The benchmark is a synthetic diagnostic. It is not a benchmark of the complete BananaBread/Sour engine.
- The prototype does not yet reproduce mid-frame entity updates, static octree collision, clip-plane caching, or the full physics scheduler.
- No speedup claim should be made until the benchmark has run on a recorded machine and the result is compared against a representative source workload.
