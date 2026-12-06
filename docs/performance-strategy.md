# Performance strategy and hot-path experiments

**Status: 2026-12-06.** P5 measures the adaptive dynamic-entity cache in two synthetic workloads: static bounds and same-frame movers. Exact ordered candidates are compared with the source-style reference before timings are accepted. The measurements inform the adaptive crossover; they do not claim that BananaBreadRust is faster than BananaBread/Sour or that the whole game is faster.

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

### First four-way measurement

Run: [GitHub Actions 46798370941](https://github.com/danimesq/BananaBreadRust/actions/runs/46798370941), commit `162b20af70166985f51faf19f86d4fa1b5f19d4e`. Toolchain: rustc 1.100.1, Ubuntu 26.04 x86_64, 4-vCPU AMD EPYC 7763 hosted runner. The following rows use 8,192 live synthetic entities and 512 cell accesses per frame, with 32 distinct randomly distributed cells revisited in the same sequence:

| Map size | Source cache | Sparse sorted | Dense CSR | Generation-stamped |
|---:|---:|---:|---:|---:|
| 1,024 | 17.785 ms | 0.501 ms | 0.219 ms | 0.245 ms |
| 4,096 | 7.031 ms | 0.502 ms | 0.210 ms | 0.265 ms |
| 16,384 | 2.773 ms | 0.540 ms | 0.272 ms | 0.304 ms |
| 65,536 | 1.064 ms | 0.504 ms | 0.684 ms | 0.325 ms |

The direct-mapped source cache's access-sequence stats were:

| Map size | Hash slots touched | Cache hits | Cache misses |
|---:|---:|---:|---:|
| 1,024 | 7 | 0 | 512 |
| 4,096 | 20 | 180 | 332 |
| 16,384 | 27 | 345 | 167 |
| 65,536 | 31 | 450 | 62 |

This reveals a real design weakness in the source cache: for the smallest world, 32 distinct cells repeatedly evict one another from only 7 of the 1,024 direct-map slots. As the map grid grows, more hash slots become reachable and the original cache behaves much better. The generation-stamped table avoids that aliasing while retaining direct cell addressing. For the largest map and this workload it measured 0.325 ms, versus 1.064 ms for the source-style cache and 0.504 ms for the sparse sorted index.

The crossover is visible before the 512-access case. With 8,192 entities, these are the source and generation-stamped costs for 8 versus 32 unique cells:

| Map size | Source, 8 cells | Stamped, 8 cells | Source, 32 cells | Stamped, 32 cells |
|---:|---:|---:|---:|---:|
| 1,024 | 223.270 µs | 250.280 µs | 1.110 ms | 220.936 µs |
| 4,096 | 149.124 µs | 235.194 µs | 755.489 µs | 251.693 µs |
| 16,384 | 133.302 µs | 295.022 µs | 709.340 µs | 302.820 µs |
| 65,536 | 143.098 µs | 321.011 µs | 686.131 µs | 320.524 µs |

At 8 unique cells, rebuilding is still wasteful. At 32 unique cells, the index wins in all four tested maps. The likely future design is therefore adaptive: keep a cheap lazy path when a frame touches few cells, and build/use the broad phase when observed movement/query volume justifies it. This remains a hypothesis until same-frame entity updates are implemented and benchmarked.


These numbers are one hosted-runner sample, not a stable performance claim. Queries are synthetic and globally scattered rather than generated from actual player traces; entity movement, the source's same-frame update hook, static octree traversal and narrow-phase collision are not included. The result is useful for choosing the next experiment, not for claiming a faster game.


## Runtime-policy benchmark (P5 follow-up)

The benchmark now includes the actual `AdaptiveDynEntCache` runtime as a fifth
strategy, alongside the source-style reference cache and the three underlying
snapshot layouts. It constructs the bounded runtime cache once per workload,
then measures complete frames through its public `begin_frame()` and
`query_cell()` API. This exercises the real lazy path, the configurable miss
threshold, layout selection, cache-slot hits/evictions, and snapshot build
inside the timed path rather than approximating the adaptive policy in the
benchmark itself.

Before timing, each queried cell's ordered candidate slice is compared with
the source-style cache. The full-frame candidate checksum is also compared
before any timings are accepted. The CSV adds runtime median nanoseconds per
frame, relative time against the source-style baseline, cache hits, cache
misses, and the number of index builds. The runtime counters are sampled from
the final measured frame and should be read together with the query workload.

This new measurement still uses static entity bounds during each timed frame.
Same-frame movement, death/revival, stale materialized candidates and delayed
movement completion remain covered by the deterministic differential tests in
`tests/dynent_cache_parity.rs`, not by the timed matrix yet. A follow-up
measurement should add representative mover traces only after their candidate
order and state-transition semantics are kept identical between the source
reference and adaptive runtime.

The benchmark therefore answers a narrower but more useful question than the
old index-only matrix: **what does the implemented adaptive runtime cost for
the same static-frame query workload?** It still does not measure the full
physics step, static octree, narrow phase, rendering, or native-versus-WASM
performance. Do not convert the CSV's relative ratios into a whole-engine
speedup claim.


### First runtime-policy sample

GitHub Actions run [47658885010](https://github.com/danimesq/BananaBreadRust/actions/runs/47658885010),
commit `d743dbc4fcd357cfbd9c67ef20beb64329672537`, completed the full
80-workload matrix on Ubuntu 26.04 x86_64, a 4-vCPU AMD EPYC 9V74 hosted
runner, with rustc 1.100.1. The table below selects representative 8,192-entity
workloads from that one run. Times are median nanoseconds per complete frame,
shown here in microseconds; the ratio is source-cache time divided by adaptive
runtime time.

| World size | Cell queries | Source cache | Adaptive runtime | Ratio |
|---:|---:|---:|---:|---:|
| 1,024 | 32 | 1,025.781 µs | 671.982 µs | 1.527× |
| 1,024 | 128 | 3,987.269 µs | 891.259 µs | 4.474× |
| 4,096 | 8 | 43.384 µs | 59.499 µs | 0.729× |
| 4,096 | 32 | 627.857 µs | 460.181 µs | 1.364× |
| 65,536 | 32 | 474.474 µs | 426.460 µs | 1.113× |
| 65,536 | 512 | 667.217 µs | 425.380 µs | 1.569× |

The low-query case is a useful loss to keep visible: with eight cell queries
the adaptive path does not build the index and its runtime bookkeeping costs
more than the simpler benchmark reference. Once the number of misses crosses
the configured threshold, the 8,192-entity cases above amortize the build,
with gains varying by world size and collision pattern. This supports retaining
the lazy path and treating the miss threshold as tunable, not using an index
unconditionally.

These are single-run hosted-runner measurements of static entity bounds and
synthetic query sequences. They are not stable cross-machine ratios and do not
include moving entities during timed frames, the static octree, narrow phase,
full player physics, renderer cost, or a Rust-versus-C++ comparison.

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

## P5 follow-up: source-compatible movement traces

The broad-phase prototype now has an adaptive runtime cache in
`crates/bananabread-core/src/spatial_runtime.rs`. It retains Sour's 1024-slot
direct-mapped cache for low-miss frames, then builds the configured spatial
snapshot once the per-frame miss threshold is reached. The moved-entity overlay
preserves already-materialized candidate vectors and appends later movements
only to destination cells whose source hash slot still owns that exact cell.

The differential tests in `tests/dynent_cache_parity.rs` cover entity movement,
alive/dead transitions, stable input order, cache-slot eviction, stale candidate
retention, generation invalidation, and a 4,096-operation deterministic trace
against Dense CSR, generation-stamped and sparse layouts.

The runtime separates two source events. `set_entity_state()` updates the live
state observed by new cache fills during a mover's subdivisions; it does not
mutate already-materialized slots. `finish_entity_move()` performs the delayed
append corresponding to `updatedynentcache()` after the movement step.
`update_entity()` remains a convenience for callers with no intervening
collision queries. A regression test verifies that a fresh miss sees the
in-flight entity, a frozen hit remains frozen, and the finish hook appends it
without duplicating candidates.

The fixture trace in `tests/physics_trace_parity.rs` was tightened against
additional source details:

- Static octree traversal uses the same `octaboxoverlap()` bit mask and
  `loopoctabox()` child order from Sour's `octa.h`. The body AABB also keeps
  the one-unit maximum-corner guard in `collide()`.
- Solid axis-aligned leaves use the source `fuzzycollidesolid()` face
  selection for default `COLLIDE_ELLIPSE` bodies, including face order,
  movement cutoffs, and player z/radius margins.
- Dynamic player collision uses the default `COLLIDE_ELLIPSE` angle-dependent
  radius calculation, vertical-overlap gates, movement-direction gate and
  contact-normal classification from `ellipsecollide()`.
- Several nominal 5 ms physics steps share one dynamic-cache generation.
  Pinned Sour `updateworld()` runs remote-player, AI, ragdoll, movable and
  monster updates before the local player's `moveplayer()`. The fixture models
  earlier dynamic movers in source order, commits their sequential cache
  updates, then runs the local player's ten spatial subdivisions against that
  same generation.
- All three layouts (Dense CSR, generation-stamped and sparse fallback) are
  exercised against the same deterministic traces.

The trace uses centi-unit fixed-point coordinates for the source
physent defaults (radius 4.1, eyeheight 14, aboveeye 1), the nominal 5 ms step,
100 world-units/second movement, and ten 0.05-unit subdivisions. It preserves
the source's integer octree query bounds and one-world-unit maximum-corner
guard. Contact normals are quantized only for the fixture's integer projection
loop.

This is a more faithful source-shaped fixture, not an engine-level proof of
physics parity. It does not port Sour's deformed-cube clip-plane generation,
MPR OBB/Capsule paths, full floor/step-up state machine, velocity/gravity
interpolation into this integrated trace, exact floating-point accumulation,
or game callbacks. The independent formula oracle remains separate. Those
remain explicit follow-ups; no whole-engine performance claim follows from
these tests.

The source references are pinned in `docs/movement-reference.md` and in the
test module comments. The test is intended to make broad-phase substitutions
provably non-regressive within the modeled movement path before any production
gameplay integration.


## Same-frame mover benchmark (P5 completion)

The second benchmark, `benches/spatial_movers.rs`, exercises the two-phase
movement contract rather than only static entity bounds. Each frame moves
eight dynamic entities through a deterministic closed cell path. For every
movement, the benchmark materializes destination and origin cells, changes
the live entity bounds, checks the still-frozen destination entry, calls
`finish_entity_move()`, then queries the destination and old cell again.

Before any timing, `compare_candidate_trace()` compares each ordered candidate
slice with the independent source-style 1024-slot cache model at every query
boundary. This covers the old-cell stale candidate retention, delayed append
into already-materialized destination cells, and same-frame visibility at
fresh misses. The timed frame repeats the same movement/query sequence on
both caches. The benchmark matrix also reports cache hits/misses and index
builds. It remains non-gating in CI.

Run: [GitHub Actions 47668070396, successful headless benchmark job](https://github.com/danimesq/BananaBreadRust/actions/runs/47668070396/job/146140526321),
commit `e880be25c4fec62a7ae0536a275d9a86edf50bae`, Ubuntu 26.04 x86_64,
4-vCPU AMD EPYC 9V74 hosted runner, rustc 1.100.1. One sample of median
nanoseconds per complete frame:

| Live entities | Movers | Movement operations | Queries | Source cache | Adaptive runtime | Ratio |
|---:|---:|---:|---:|---:|---:|---:|
| 512 | 8 | 64 | 320 | 30.6 µs | 39.1 µs | 0.783× |
| 2,048 | 8 | 64 | 320 | 117.8 µs | 86.2 µs | 1.366× |
| 8,192 | 8 | 64 | 320 | 452.0 µs | 366.5 µs | 1.233× |

In this trace, the adaptive cache builds one snapshot and records 220 hits and
100 misses. Each of the 64 mover steps performs five cell queries, for 320
queries per frame. It loses at 512 entities, where the lazy source scan is
cheaper, and wins at 2,048 and 8,192 entities. This supports retaining the lazy path
below the crossover and measuring the real workload rather than forcing an
index on every map/frame.

These numbers are a single hosted-runner sample with eight movers and a
synthetic closed path. They are not a map/gameplay trace distribution, a
whole-physics-step result, or a Rust-versus-C++ comparison. The benchmark
validates cost and source candidate semantics for this explicit same-frame
workload; it does not yet wire the adaptive cache into the P5 player's flat
floor physics or the static octree. That integration is deliberately left for
a later collision stage, once map and dynamic-entity collision fixtures exist.
