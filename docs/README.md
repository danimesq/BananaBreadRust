# BananaBreadRust documentation

**Project objective:** build a Rust game/runtime codebase that can target native platforms and WebAssembly without maintaining a separate gameplay implementation for the browser.

**Current status:** research and architecture planning only. This repository does not yet claim a playable engine, renderer, physics runtime, multiplayer implementation or verified WASM build.

## Selected reference: Sour

The detailed reference audit in this documentation set focuses on [cfoust/sour](https://github.com/cfoust/sour), inspected at commit [2ed2b492d5491dfaf41fb883e6646c666e0f6035](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035).

Sour is a system around Cube 2: Sauerbraten, not one monolithic engine. Its repository combines a C++ client compiled to WASM, a React/TypeScript browser host, a Go multiplayer cluster, a separate Go game-server implementation, a content/index/bundle pipeline, C/C++/SWIG support and a C WebSocket proxy.

This inventory deliberately concentrates on Sour. The original [BananaBread repository](https://github.com/kripken/BananaBread) remains a historical lineage reference in Sour's own README; it was not re-audited in this documentation pass. [StreetChavesRust](https://github.com/danimesq/StreetChavesRust) is a methodological inspiration for evidence-first reconstruction, not another codebase audited here.

## Sour audit documents

| Document | Coverage |
|---|---|
| [Repository inventory](sour-repository-inventory.md) | Complete tree scale, top-level directories, Go packages, client files, C++ engine areas, commands, tests and documentation drift |
| [System architecture](sour-architecture.md) | Runtime composition, server lifecycle, ingress surfaces, client/server boundaries, content and persistence |
| [Browser client and WASM](sour-web-client-and-wasm.md) | React host, Emscripten Module bridge, boot ordering, loader patches, mobile controls, virtual FS and incomplete auth scaffold |
| [Server, protocol and multiplayer](sour-server-protocol-and-multiplayer.md) | CBOR control channel, Sauerbraten packet layer, ENet, proxy distinction, cluster, Go modes, matchmaking, map transfer and sessions |
| [Assets and map pipeline](sour-assets-and-map-pipeline.md) | CBOR source indexes, custom .sour bundles, hashes, cache, sourdump, OGZ/CFG discovery, Python builder and runtime layers |
| [Build, CI and dependencies](sour-build-ci-and-dependencies.md) | Go, Parcel, Emscripten, asset build, C/C++/SWIG boundaries, release workflow and reproducibility flags |
| [Provenance, licenses and open questions](sour-provenance-licensing-and-open-questions.md) | Component-level licenses, assets, proxy LGPL reference, observed mismatches and prioritized validation questions |
| [Rust port roadmap](sour-rust-port-roadmap.md) | Recommended boundaries, native/WASM vertical slice, deterministic testing and optional multiplayer/asset tracks |

## Audit result and known boundaries

The P0 source-inventory pass is documented, but it is **not** a runtime verification. No Sour build was executed, no server was deployed, no packet capture was collected and no browser gameplay parity test was run.

The audit deliberately records unresolved facts rather than filling them with assumptions. The most important examples are:

- The browser engine constructs a game socket URL under /service/proxy/, while the Go HTTP mux visibly registers /, /ws/, /api/ and local asset routes. A separate C wsproxy exists, but the exact deployment mapping is not established by the inspected source.
- The README describes source indexes as JSON, but current Go and TypeScript code decode the source index as CBOR. The .sour bundle contains separate JSON metadata sections.
- A websocket_hook.patch exists but is not applied by the current game/build script.
- The current browser auth module contains empty methods and should not be treated as a completed Discord integration.
- The OGZ map conversion path still uses SWIG/C++ world I/O and contains TODOs for vslot fields and map-save metadata.
- The asset builder chooses SHA-256 on non-macOS and SHA3-256 on macOS in the inspected code; cross-platform content-ID reproducibility needs a fixture.
- The proxy source cites an LGPLv3 license file path that is not present in the inspected repository tree; resolve before copying or redistributing it.

See the open-questions document for the complete list and evidence labels.

## Engineering principles

1. **One gameplay implementation.** Native and browser builds should compile the same Rust-owned game/runtime logic.
2. **Platform adapters stay outside the core.** DOM, WebSocket, IndexedDB, SDL handles, GPU objects and wall-clock APIs do not leak into game-domain types.
3. **Determinism is explicit.** Inject RNG, define update ordering, use logical input and preserve reproducible checkpoints.
4. **Evidence before compatibility claims.** A successful WASM build is not proof of parity; an adapter is not the same as a complete game port.
5. **Do not inherit unnecessary services.** Sour's cluster, matchmaking, Redis, spaces, proxy and asset server are optional product features, not prerequisites for a shared Rust game core.
6. **Track provenance separately.** Code license, upstream source and each asset's license/author/source must remain visible.
7. **Small vertical slices.** Every milestone should compile, run or produce tests that prove its advertised behavior.

## Roadmap

- [x] P0 — Static inventory of Sour's repository, browser/WASM, server, protocol, assets, build and license boundaries.
- [ ] P1 — Choose one narrow gameplay slice and document its state/input/output contract.
- [ ] P2 — Build a deterministic headless Rust core with fixture tests.
- [ ] P3 — Add the first native host and renderer/input/audio adapters.
- [ ] P4 — Compile the same core to wasm32 and add a minimal browser host.
- [ ] P5 — Prove native/WASM state parity using identical deterministic input fixtures.
- [ ] P6 — Add required asset/map support incrementally.
- [ ] P7 — Design multiplayer protocol and server authority only if product scope requires it.
- [ ] P8 — Reproducible releases, compatibility tests and complete provenance audit.

P0 is marked complete as a **source inspection and documentation task only**. It does not mean all Sour behavior is understood or tested.

## Change discipline

- Pin the source revision used for each audit.
- Put exact file/function links next to technical conclusions.
- Distinguish observed code, upstream documentation, inference and unknowns.
- Keep generated assets and external dependencies out of the project until licensing and provenance are recorded.
- Update this index when a document is added or its conclusions change.
