# Sour repository inventory

**Inspection date:** 2026-11-30  
**Reference:** [cfoust/sour](https://github.com/cfoust/sour)  
**Branch:** main  
**Inspected tree commit:** 2ed2b492d5491dfaf41fb883e6646c666e0f6035  
**Status:** static source inventory; no build or runtime test was executed.

This inventory treats Sour as an integrated product, not as one game engine. Its C++ browser game, React host, Go service, Go game server, asset pipeline and C proxy are separate subsystems.

## Repository scale

The complete recursive Git tree at the inspected revision contains **836 entries: 742 files and 94 directories**. GitHub reported that the tree was not truncated.

| File class | Count | Notes |
|---|---:|---|
| No extension | 203 | Binary resources, generated data and scripts |
| .h | 156 | C/C++ headers |
| .go | 131 | Server, protocol, tools, maps and support |
| .cpp | 68 | Cube 2 engine and FPS game |
| .jpg | 39 | Images |
| .c | 24 | C support code, ENet and proxy |
| .png | 17 | Images/UI |
| .ts | 16 | Browser application/workers |
| .tsx | 4 | React components |
| .md | 9 | Project notes and READMEs |

These counts include vendored code and assets, not only original handwritten source.

## Top-level inventory

| Directory/file | Purpose | Technology |
|---|---|---|
| cmd | Executable entry points and developer tools | Go |
| pkg | Server, game protocol, maps, assets and infrastructure | Go plus C/C++/SWIG/cgo |
| game | Cube 2 client and Emscripten build | C/C++, Emscripten, SDL2/WebGL2 |
| client | Browser shell around the compiled game | React, TypeScript, Parcel |
| assets | Map/resource discovery, content packaging and asset build scripts | Python, Go helper, Emscripten tools, ImageMagick |
| proxy | WebSocket-to-TCP/UDP proxy | C |
| .github | CI/release workflow and GoReleaser configs | GitHub Actions |
| gh-assets | Repository header art | PNG/GIF |
| README.md | Product overview, installation and architecture outline | Markdown |
| CLAUDE.md | Maintainer architecture notes and commands | Markdown |
| LICENSE | Root MIT license | MIT |

## Executables under cmd

| Entry point | Observed responsibility |
|---|---|
| cmd/sour/main.go | CLI; default serve behavior, config output, version/debug/profiling flags |
| cmd/sour/serve.go | Composition root: configuration, roots, asset fetcher, cluster, ingresses, HTTP routes and shutdown |
| cmd/sour/http.go | HTTP wrapper for cache behavior on special index files |
| cmd/sourdump/main.go | Lists, queries, downloads and recursively resolves map/model/CFG resources |
| cmd/ogz/main.go | Reads OGZ and emits an API-oriented JSON representation |
| cmd/client/main.go | Minimal ENet client/debug tool connecting to localhost |
| cmd/cs/main.go | CubeScript VM/command smoke utility |
| cmd/demo/main.go | Demo-related developer tool; distinguish from server session recording |

## Go package map

| Package | Responsibility |
|---|---|
| pkg/config | Embedded CUE schema/defaults; YAML/JSON load, unify and validate |
| pkg/server/ingress | Browser WebSocket and desktop ENet adapters behind a common Connection interface |
| pkg/server/service | Cluster, user/session orchestration, commands, maps, auth, demos, matchmaking |
| pkg/server/servers | In-process Go game-server manager, map setup and Sauerbraten server-info/master service |
| pkg/server/verse | Named spaces/lobbies and links |
| pkg/server/static | Embeds built browser site and injects client JSON config into index.js |
| pkg/gameserver | Go Sauerbraten server implementation, clients, packet handling, relay and modes |
| pkg/gameserver/game | Mode interfaces, deathmatch variants, CTF, coop, flags, pickups and clocks |
| pkg/gameserver/protocol | Sauerbraten server messages and enum types |
| pkg/game/protocol | Game protocol messages and serializers |
| pkg/game/io | Binary packet/buffer helpers |
| pkg/game/commands | Command parser/dispatcher |
| pkg/game/constants and variables | Protocol/game constants and variable types |
| pkg/assets | Asset roots, CBOR indexes, remote/filesystem sources, fetching and cache |
| pkg/maps | OGZ structures, decoding, encoding and map API |
| pkg/maps/worldio | SWIG/Cgo bridge to Cube 2 C++ world I/O |
| pkg/min | CubeScript/CFG-driven resource resolver for map/model/texture/sound dependencies |
| pkg/cs | CubeScript VM, C++ implementation and SWIG interface |
| pkg/enet | Go ENet wrappers plus nested ENet C source |
| pkg/chanlock | Channel-based locking utility |
| pkg/mmr | Rating/MMR support |
| pkg/utils and pkg/version | Shared session/topic helpers and build metadata |

**Language boundary warning:** pkg/gameserver describes its game-server behavior as Go, but Sour as a whole is not pure Go. pkg/maps/worldio and pkg/cs use C++/SWIG/cgo; pkg/enet contains C; the browser client is C++/Emscripten; and proxy is C.

## Browser client source inventory

The client/src source list is:

| File | Role |
|---|---|
| index.html | Global Emscripten Module, WASM readiness promise and script loading |
| index.tsx | Main React application, connection/control state, routing and engine startup |
| game.ts | Cube/Sauerbraten packet vocabulary and number/string codec |
| protocol.ts | CBOR control-channel message definitions |
| config.ts | Injected runtime config and host/origin substitutions |
| unsafe-startup.js | Emscripten module configuration and engine startup callbacks |
| discord.ts | Auth state/UI scaffold and avatar mounting |
| MobileControls.tsx | Touch joystick and on-screen weapon/action controls |
| FileDropper.tsx | Drag/drop for demo and OGZ files |
| Loading.tsx | Download, startup, map-change and error overlays |
| types.ts | React/game state and player HUD types |
| utils.ts | Browser detection and Promise helpers |
| logging.ts, names.ts | UI logging and generated names |
| assets/types.ts | Asset index, bundle, request/response and status types |
| assets/worker.ts | Worker-side source/index/blob fetching and bundle unpacking |
| assets/hook.ts | React-worker bridge, layering and Emscripten FS mounting |
| assets/storage.ts | IndexedDB blob store |
| assets/utils.ts | Asset presentation helpers |

Other client directories include definitions, scripts and static UI assets. package.json pins React 17, TypeScript 4.3, Parcel 2.7, Chakra UI, Emotion, Ramda, cbor-js, idb, nipplejs, detect-browser and react-resize-detector.

## C++ game source inventory

The game/src Makefile groups the engine client into:

- shared: crypto, geometry, GL utility, streams, tools and ZIP/filesystem helpers;
- engine: GUI, console, cube/map loader, decals, dynamic lights, grass, lightmaps, octree/world rendering, physics, PVS, models, particles, sky, text, server browser, shaders, shadow maps, sound, textures and water;
- fpsgame: AI, client, entities, FPS rules, monsters, movable entities, rendering, scoreboard, server, waypoints and weapons;
- enet: ENet networking source;
- include: platform/library headers, including SDL compatibility headers.

The build script compiles the client target. The presence of server/master targets in the Makefile does not prove that the release workflow ships those targets.

## Asset and proxy inventory

- assets/base.py: base game maps, models, textures and mods.
- assets/package.py: source mapping, content hashing, web/desktop bundles and index generation.
- assets/quadropolis.py: external Quadropolis archive intake and suffix filtering.
- assets/setup, setup-quad, build, build-base and ci: setup/build/upload scripts.
- assets/requirements.txt: cbor2==5.4.6.
- assets/shims: 164 extensionless/hash-named checked-in files; retain as data until individually classified.
- proxy: C wsproxy executable and Makefile, separate from the Go WebSocket ingress.

## Explicit Go test files

The inspected tree contains:
- pkg/config/config_test.go
- pkg/game/commands/command_test.go
- pkg/game/io/serde_test.go
- pkg/gameserver/game/game_test.go
- pkg/maps/api/entities/serde_test.go

This is a test-file inventory only. It does not establish coverage or current pass/fail status, and it does not reveal browser, C++ engine, live network, or end-to-end tests.

## Documentation drift observed

- The root README links its asset guide as services/assets, but the current tree stores it at assets/README.md.
- The asset guide contains historical size/map-count estimates; do not promote them to current deployment totals.
- The root README says each forked project keeps its original license while Sour glue/modifications use root MIT. This must be interpreted per component and per asset, not as one blanket repository license.
- When maintainer notes and source disagree, the pinned source is the audit authority.

## Pinned source links

- [Sour README](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/README.md)
- [CLAUDE.md architecture notes](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/CLAUDE.md)
- [Complete inspected tree](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035)
- [pkg](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg) · [game](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game) · [client](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client) · [assets](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets)
