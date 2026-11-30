# Sour system architecture

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

## 1. Product shape

Sour is a multiplayer/service layer around Cube 2: Sauerbraten. It serves a browser version of the game while accepting traditional desktop clients. The browser experience is not a browser-native Rust implementation: it embeds a C++ Cube 2 client compiled to WebAssembly by Emscripten and surrounds it with a React/TypeScript application.

The repository has five major architectural planes:

1. Game client engine: Cube 2 C++ engine and FPS game, compiled for WebAssembly with Emscripten.
2. Browser host: React/TypeScript UI, Emscripten bootstrap, virtual filesystem mounting, touch controls, downloads and control messages.
3. Multiplayer service: Go cluster, user/session orchestration, server manager, matchmaking, spaces, commands and map delivery.
4. Game-server implementation: Go Sauerbraten protocol/game-mode logic, separate from the C++ client engine.
5. Content supply chain: Go map/resource analysis, Python packaging, content hashes, remote/filesystem roots, browser IndexedDB and on-demand mounting.

A sixth component, proxy/wsproxy, provides low-level WebSocket-to-TCP/UDP forwarding. It is distinct from the Go cluster's WebSocket ingress.

## 2. Component boundary map

~~~text
                         Browser
+------------------------------------------------------------+
| React / TypeScript application                             |
| UI, state, URL fragments, touch controls, CBOR control     |
| asset worker + IndexedDB + Emscripten FS mount              |
+--------------------------+---------------------------------+
                           |
               Emscripten JavaScript Module bridge
                           |
+--------------------------v---------------------------------+
| C++ Cube 2 / Sauerbraten client compiled to WASM            |
| client logic, physics, map renderer, audio and protocol     |
| SDL2 compatibility + WebGL2/OpenGL ES 3 build path         |
+--------------------------+---------------------------------+
                           |
             engine game-network socket hook
                           |
              /service/proxy/ deployment path
                           |
                  proxy / external routing
                           |
+--------------------------v---------------------------------+
| Sour Go service                                             |
| Cluster, users, sessions, matchmaking, spaces and commands |
| /ws/ control ingress, desktop ENet ingress, game server     |
+--------------------------+---------------------------------+
                           |
+--------------------------v---------------------------------+
| Go Sauerbraten game-server implementation                  |
| protocol, authoritative state, modes, teams, timers        |
+------------------------------------------------------------+

Content:
asset roots -> Go AssetFetcher/cache -> indexed assets and bundles
     ^                                           |
     |                                           v
sourdump + Python packager -> content index -> browser worker
                                                |
                                             IndexedDB
                                                |
                                          Emscripten FS
~~~

This is a conceptual decomposition, not proof that every packet traverses one path. In particular, the client includes both a cluster/control WebSocket and an Emscripten game-network socket hook. Their deployment mapping needs separate verification.

## 3. Server composition

The Go executable is cmd/sour. Its serve command:

1. Loads and validates configuration through pkg/config.
2. Requires a cache directory and creates a filesystem cache.
3. Discovers packaged asset indexes from configured roots, Homebrew share, and the current working directory.
4. Loads roots, records local filesystem roots for HTTP asset serving, and adds asset source URLs to browser config.
5. Constructs AssetFetcher, enumerates maps and starts download workers.
6. Constructs ServerManager and Cluster.
7. Starts configured desktop ENet ingress instances and optional Sauerbraten server-info services.
8. Starts cluster user and duel polling.
9. Serializes the client config and injects it into the embedded static site.
10. Mounts HTTP handlers and waits for shutdown.

ServerManager stores Go GameServer objects in the Sour process. NewServer builds a gameserver.Server from a preset, configures mode/map, starts polling goroutines and removes it when its context ends. This is not a supervisor that launches an OS process per match.

Idle, non-aliased servers are eligible for pruning after ten minutes. A server with clients or an alias is retained by that pruning condition.

## 4. HTTP and ingress surfaces

The HTTP mux in cmd/sour/serve.go registers:

| Path | Handler | Role |
|---|---|---|
| / | Embedded static site | React browser client |
| /ws/ | WSIngress | Browser-to-cluster CBOR control/payload envelope |
| /api/ | Cluster HTTP handler | Currently includes demo retrieval |
| /assets/<index>/ | Local filesystem roots | Filesystem-backed asset sources |

Desktop ingress is separate. ENetIngress listens on configured UDP ports; published defaults document 28785. Optional server-info services use the adjacent port and can register with a master.

**Unresolved route boundary:** Emscripten browser bootstrap constructs a WebSocket URL under /service/proxy/ (or /service/proxy/u/<host>:<port>). That route is not registered by the Go mux above. A separate C proxy/wsproxy source exists, but the full deployment mapping from /service/proxy/ to that executable is not present in this source snapshot. Do not document the mapping as an integrated Go route.

## 5. Two WebSocket concepts

Do not conflate:

- Cluster ingress /ws/: Go WSIngress accepts CBOR Sour control messages and raw Sauerbraten packet payloads wrapped in typed messages. It creates the unified Connection implementation consumed by UserOrchestrator.
- Engine socket hook /service/proxy/: Emscripten's C++ game networking layer has its URL rewritten to a proxy path. The proxy source is a separate C utility, not the WSIngress handler.

The repository shows both but does not fully describe their deployment relationship. This is a required follow-up, not an implementation detail to guess.

## 6. Client and server responsibilities

The C++ client owns the client game engine: map rendering, local game behavior, client input, physics/render/audio code and the original Sauerbraten client protocol.

The Go game server handles authoritative multiplayer state, players, packets, teams, spawn policy, scoring, timers, pickups and flags for supported modes.

The Go cluster manages users, server selection, matchmaking, spaces, commands, sessions and content delivery around those game servers.

The Go game-server package is documented as forked from Sauerbraten/Waiter. That package's mode support and missing features are described in sour-server-protocol-and-multiplayer.md.

The whole product is not pure Go: pkg/maps/worldio and pkg/cs use C++/SWIG/cgo; pkg/enet contains C source; the browser game is C++/Emscripten; and proxy is C.

## 7. Content as a runtime subsystem

Sour's browser client does not receive a full desktop asset tree at page load. Instead:

- server-side roots can be filesystem or HTTP content sources;
- a Go fetcher reads individual blobs or materializes bundles and caches them;
- server configuration supplies source URLs and the static site injects them;
- a browser worker fetches the index and data;
- IndexedDB caches fetched bytes;
- the browser mounts files into Emscripten's virtual filesystem;
- prioritized layers support mod/resource override behavior.

See sour-assets-and-map-pipeline.md.

## 8. State and persistence boundaries

- React: page, map-change, player HUD and auth/UI state.
- localStorage: installed mods (sour-mods) and auth code scaffolding.
- IndexedDB: database sour-blobs, object store blobs.
- Emscripten FS: mounted game data, mods, maps and demos.
- Go process: users, sessions, game servers, duel queues, spaces and game state.
- Filesystem cache: configured server cache directory.
- Redis: session/demo storage code uses keys with 48-hour TTL; actual deployment initialization must be verified.
- Map transfer: consent and CubeScript authorization precede missing map/bundle delivery.

## 9. Configuration

pkg/config embeds schema.cue and default.yaml. It accepts YAML and JSON, compiles the schema with CUE, unifies files in order, validates the merged value and converts it to Go structs.

Important areas include server presets, map/game-mode defaults, cache directory, asset sources, browser bind address/port, desktop ENet ports and target server, server-info/master options, named spaces, explore mode, duel matchmaking settings, and browser URLs for assets, servers, proxy and menu options.

## 10. Porting implications

BananaBreadRust should not copy every layer merely because it is present in Sour. A Rust-first architecture can independently decide:

1. Shared Rust game/runtime core.
2. Renderer/input/audio host contracts.
3. Native and browser adapters hosting the same game core.
4. Optional resource-index, cache and layered-loader components.
5. Optional network/server track with explicit protocol and authority.

Do not port the Go cluster until the desired multiplayer scope is decided. A local playable vertical slice can validate the shared game core before user management, matchmaking, ELO, spaces, demos, map consent or desktop ENet compatibility.

## Evidence boundary

This is a static architecture map based on the pinned tree and selected source files. It does not prove compilation, live behavior, route deployment, security, performance, browser compatibility or gameplay parity.
