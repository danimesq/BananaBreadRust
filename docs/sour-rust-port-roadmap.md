# BananaBreadRust: implications and staged port roadmap from Sour

**Reference snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.  
**Decision status:** architectural recommendations, not implementation claims.

## 1. What Sour proves, and what it does not

Sour demonstrates that Cube 2 can be delivered to browsers through an Emscripten-compiled C++ client, a React host, custom asset packaging and server-side WebSocket/ENet infrastructure.

It does **not** demonstrate that the same source code is a Rust codebase, that its Go server shares the C++ client simulation, or that its WebSocket proxy is part of the Go HTTP mux. Those distinctions matter for BananaBreadRust's goal: one project-owned Rust game/runtime core compiled for native and WASM targets.

## 2. Keep the scope explicit

Possible project tracks:

| Track | Scope | First priority? |
|---|---|---|
| Game/runtime core | Game state, simulation, input actions, physics, rules and game events | Yes |
| Native host | Window, input devices, audio, graphics and filesystem | Yes, first vertical slice |
| Browser host | WASM lifecycle, canvas/WebGPU/WebGL, browser input/audio, assets | Yes, same core after native slice |
| Asset pipeline | Index, content IDs, bundles, map/resource resolver and cache | Early research; implement only required subset |
| Multiplayer client | Transport, protocol, prediction/reconciliation and reconnect | After deterministic local core |
| Multiplayer server | Authoritative simulation, rooms, modes, sessions and matchmaking | Separate milestone |
| Sour-compatible deployment | CBOR control channel, Sauerbraten game protocol, ENet/WS proxy compatibility | Optional; only if compatibility is a requirement |
| Community content importer | Map/mod archive ingestion and dependency resolver | Later, after provenance/security design |

Do not automatically reproduce Sour's Go cluster, Redis, GORM, matchmaking, spaces, ELO, demo API or asset server just to call the Rust game a web port.

## 3. Recommended Rust boundaries

A small workspace can begin with fewer crates than the final architecture:

- game-core: authoritative local state, deterministic update, game rules and event output;
- game-data: validated configuration, maps and asset references;
- game-platform: narrow traits for clock, input, audio, filesystem and renderer submission;
- host-native: native window/input/audio/renderer adapters;
- host-web: WASM entry point, canvas renderer, browser event/audio adapters and asset loader;
- tools: map/asset inspection and deterministic fixture tools.

Split more crates only when the dependencies and ownership boundaries justify it. Do not choose wgpu, SDL3, Bevy, Rapier or any renderer/physics crate solely because it appears in the reference architecture. Prototype API coverage, WASM/native behavior, licensing, maintenance, binary size and target support before selecting.

The shared simulation must not import DOM, WebSocket, IndexedDB, SDL handles, native clocks or GPU resource types. Native and Web hosts may differ; game state and update rules must not.

## 4. First vertical slice

The first implementation should be deliberately small but end-to-end:

1. A Rust-owned game state with one map/scene fixture.
2. Logical input actions, independent of keyboard/touch/controller events.
3. Explicit update step driven by a fixed or otherwise deterministic simulation clock.
4. A renderer-neutral snapshot or command stream.
5. Native host that consumes the same core output.
6. A headless test that advances a known input sequence and asserts state.
7. A WASM build of the same core with a thin browser host.
8. A browser fixture that verifies startup/readiness, input, rendering and shutdown.

The first milestone is not multiplayer, a complete Cube 2 importer, all map formats or a clone of Sour's UI. It is proof that gameplay code is shared across native and browser builds.

## 5. Determinism and observability

Sour's Go server uses ordinary process/runtime state and its game-server code is not documented as a deterministic replay runtime. BananaBreadRust should make determinism an explicit design property:

- inject one RNG state into the simulation;
- define tick/update ordering;
- use logical input events rather than platform keycodes;
- make serialization/versioning explicit;
- emit state checkpoints for tests/replay;
- separate wall-clock timers from game time;
- capture the first divergent field/tick in comparisons.

Do not infer that the C++ client and Go server currently use identical simulation rules. The reference has separate client and server implementations.

## 6. Asset pipeline strategy

Do not reimplement the full Sour content pipeline before a Rust game can load a fixture.

Stage it:

1. Read a small known asset set from a local directory.
2. Define a versioned asset manifest with stable content IDs.
3. Load resources asynchronously into host storage and expose a platform-neutral resource API.
4. Add browser IndexedDB caching after the host contract works.
5. Add deterministic bundle packaging and integrity checks.
6. Add map/CFG dependency discovery only when the supported map format is specified.
7. Add untrusted community archive ingestion only with explicit path validation, limits and license/provenance capture.

Sour's source index is CBOR in the inspected code, while .sour bundle metadata contains JSON length-prefixed sections. Do not copy one format name onto both layers.

## 7. Multiplayer strategy

Make a separate design decision before copying Sour's networking model:

- **Local-first:** one local game session, no network until gameplay is stable.
- **Client/server:** define server authority, packet schema, tick rate, prediction, reconciliation, reconnect and anti-cheat assumptions.
- **Sour compatibility:** requires the actual Sauerbraten protocol vocabulary, the CBOR cluster envelope, and a transport mapping. /ws/ and /service/proxy/ are separate paths in the source and need deployment clarification.
- **Rust-native server:** share deterministic game rules where appropriate, but keep server-only authorization, sessions, persistence and matchmaking outside the client simulation.

An iroh/QUIC transport or another modern network should be a deliberate protocol redesign, not described as Sauerbraten compatibility.

## 8. Suggested phases

- [ ] P0: pin Sour revision and preserve this source inventory.
- [ ] P1: define the first gameplay domain and fixture, with deterministic update contract.
- [ ] P2: compile and test the headless Rust core natively.
- [ ] P3: add one native host renderer/input/audio slice.
- [ ] P4: compile the same core to wasm32 and implement browser lifecycle + canvas host.
- [ ] P5: prove input/state/render parity across native and browser for the same fixture.
- [ ] P6: add asset manifests, cache and map loading incrementally.
- [ ] P7: add multiplayer protocol and authority design.
- [ ] P8: add server, lobbies, matchmaking, persistence and demos only if product scope requires them.
- [ ] P9: release pipeline, dependency/licensing audit, security hardening and reproducible builds.

## 9. Definition of done for the shared-codebase claim

Do not claim “one Rust codebase, native + WASM” until all of these are demonstrated:

- the gameplay/state/update implementation is the same crate/source for both builds;
- native and WASM builds compile from the same commit and configuration contract;
- one deterministic input fixture produces equivalent game-state checkpoints;
- host-specific code is limited to platform adapters;
- no second gameplay implementation or Emscripten C++ copy is required for browser execution;
- the browser build has an automated smoke test for startup, input and rendering.

## 10. Do not port these Sour systems by default

These are useful references but not mandatory parts of BananaBreadRust's core milestone:

- Go Cluster and UserOrchestrator;
- duel queue/ELO/MMR;
- persistent named spaces;
- Cbor control envelopes and Discord auth;
- Go ENet server-info/master registration;
- server-side autoexec consent/map transfer;
- Redis session storage and demo API;
- Quadropolis archive crawler/importer;
- full Sauerbraten map/CFG resource dependency parser.

Their inclusion should follow an explicit product requirement and an independently reviewed architecture decision.

## 11. Immediate next engineering task

The next task after this documentation PR should be a source-level vertical-slice specification for BananaBreadRust itself: choose one narrow behavior, define the expected state/input/output, create a deterministic fixture, and decide the native/browser host APIs. Do not start by cloning Sour's whole workspace or selecting its dependency stack.
