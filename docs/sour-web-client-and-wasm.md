# Sour browser client and WebAssembly integration

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

## 1. What runs in the browser

The browser application is React 17 + TypeScript, bundled with Parcel. It does not contain a Rust game engine. It loads an Emscripten-generated Cube 2/Sauerbraten client:

- client/src/index.html declares the global Emscripten Module object and its preInit, preRun and postRun arrays.
- It disables automatic execution with Module.noInitialRun = true.
- It creates WASM_PROMISE and a resolver that is called by a patch to the generated Emscripten loader after WebAssembly instantiation.
- It loads /index.js, /game/api.js and /game/sauerbraten.js.
- client/src/index.tsx mounts React and decides when the engine's Module.run() should execute.

This is a browser host around a separately built C++ game. It is not the same architecture as compiling a Rust gameplay crate directly to WASM and exposing a narrow host ABI.

## 2. Main React application

client/src/index.tsx combines:

- page/game states: page loading, downloading, running, ready, map change and error;
- canvas/container sizing and resize handling;
- initialization and callback registration on the global Emscripten Module;
- a CBOR control WebSocket and a queue for messages sent before the socket is ready;
- player HUD state populated from engine callbacks (health, max health, selected weapon and ammunition);
- asset-source/index loading through useAssets;
- optional auth state through useAuth;
- menu generation by issuing CubeScript commands;
- URL/hash routing for servers, maps and demos;
- map/demo loading and file-drop integration;
- mod selection/safe mode;
- mobile controls and loading/error overlays.

The app recognizes safemode and mods query parameters. Installed mod IDs are persisted in localStorage under sour-mods. Hash routes include #/server/<name>/<port?>, #/map/<name> and #/demo/<name>.

The dependency set in client/package.json includes React 17, TypeScript 4.3, Parcel 2.7, Chakra UI, Emotion, Ramda, cbor-js, idb, nipplejs, detect-browser and react-resize-detector.

## 3. Emscripten bridge

The bridge lives in game/js/api.js and client/src/unsafe-startup.js.

The API adapter uses Module.cwrap to expose C++ functions for:

- registering player-model metadata;
- executing a CubeScript command or expression;
- console output and loading progress;
- injecting a server endpoint;
- loading a world and toggling loading state;
- mouse movement and menu state;
- clicking in the 3D GUI;
- forced camera orientation;
- particle effects and named sound playback.

The startup script configures Module callbacks, locates the .wasm file under /game/, handles fullscreen/resolution changes, status/error logging and model registration. Models registered in the source include mrfixit, snoutx10k, ogro2, inky and captaincannon.

This large global Module interface is a migration seam. A Rust port should replace ad hoc global callbacks with a versioned, narrow host ABI and explicit lifecycle/resource contracts.

## 4. WASM readiness and boot ordering

The browser app waits for WASM_PROMISE before mounting files. The source comment explains that the wait avoids mounting assets before the Emscripten filesystem/heap is initialized.

The Emscripten loader is patched at WASM instantiation to call WASM_PROMISE_RESOLVE(). The application then loads required environment, base and fps layers before optional user mods and engine execution.

The current HTML bootstrap, generated-loader patch and application code are coupled. A Rust/WASM host should make module readiness explicit rather than depending on patches to generated loader internals.

## 5. Engine build adaptations

game/build:

1. Checks an Emscripten zlib cache file and may run emmake make clean.
2. Runs emmake make client -j8.
3. Applies file_create.patch, arbitrary_ws.patch and resolve_wasm.patch.
4. Copies js/api.js and generated sauerbraten outputs to GAME_OUTPUT_DIR (default dist/game).

Patch roles:

- arbitrary_ws.patch routes engine WebSocket creation through Module.socket(addr, port), allowing host URL rewriting.
- resolve_wasm.patch resolves the host WASM_PROMISE after instantiation.
- file_create.patch tolerates a duplicate Emscripten FS file-create error only when it is an FS.ErrnoError; other exceptions are rethrown.
- websocket_hook.patch exists in the repository but is **not applied** by the current game/build script. Do not treat it as active build behavior without evidence.

The Makefile uses Emscripten emcc, C++03, -O1, legacy LLVM pass manager, SDL2/SDL_image/SDL_mixer ports, zlib, ENet, USE_WEBGL2=1 and FULL_ES3=1. It sets a 32,768,000-byte initial memory value with ALLOW_MEMORY_GROWTH, uses -Oz, NO_EXIT_RUNTIME, FORCE_FILESYSTEM and an explicit exported-function list. Comments mention observed issues with higher optimization/LLVM pass settings and map loading. These are project-era engineering notes, not a general guarantee about modern Emscripten.

## 6. Rendering, input, audio and device adaptations

The C++ client owns rendering and game behavior. The browser host supplies the Emscripten/SDL/WebGL environment, sizing, input routing and resource filesystem.

MobileControls.tsx uses nipplejs for a touch joystick, tracks touch IDs/movement deltas and provides buttons for saw, shotgun, chaingun, rocket launcher, rifle, grenade launcher and pistol. Browser detection includes Firefox, Safari/iOS and Android/iOS cases. The main app adjusts canvas size and game screen resolution on resize/fullscreen.

assets/hook.ts deliberately skips WAV and OGG mounting on mobile; its source comment reports slow iOS behavior. This is a known functional compromise in the current client path.

The Emscripten bridge exposes named sound and particle effects. This inventory does not establish full browser audio parity, autoplay policy handling, device-loss recovery or all mobile input edge cases.

## 7. Asset loader and Emscripten filesystem

The asset worker retrieves content off the render/UI thread. The React hook requests mods/maps/models/textures; the worker fetches indexes and bundle/asset data; the UI receives progress and errors.

The host mounts bytes into the Emscripten filesystem with FS_createPath and FS_createPreloadedFile. It tracks ordered layers for mod/model/texture/map requests. When a higher-priority layer replaces a path, lower layer files may be removed; removal restores earlier content.

Important host requirements:

- virtual paths must match Cube 2 conventions;
- mount calls wait for WASM/FS readiness;
- layer precedence/rollback must be deterministic;
- loading status must be visible;
- browser cache and Emscripten's in-memory filesystem are separate;
- failed downloads and missing IDs must remain observable.

## 8. Other browser features

- FileDropper.tsx accepts a single .dmo demo or .ogz map, mounts it and runs the matching engine command.
- Demo URLs are fetched, mounted under /demo/ and played with CubeScript.
- The player HUD is fed by engine callbacks and displays health, weapon and ammo.
- Loading overlay represents initialization, downloading, map changes, engine startup and generic errors.
- URL state includes server/map/demo navigation and optional mods.

## 9. Authentication scaffold

discord.ts declares auth states, stores a successful auth code and mounts an avatar. However, several exposed methods (login, copyKey and regenKey) are empty, and initialize sends an empty code in the inspected source. Treat this as scaffold/incomplete integration, not proof of a functioning Discord login. Trace the whole provider flow and test it against a configured deployment before depending on it.

## 10. Rust host migration lessons

A Rust-first reconstruction should preserve capabilities while formalizing them:

- Lifecycle: Created → module ready → resources ready → running → stopped/failed.
- Host ABI: versioned input, viewport, time, resource, filesystem, audio, logging and shutdown methods.
- Engine output: renderer-neutral snapshots or draw commands if one game core must serve native and browser.
- Asset API: content IDs, metadata, layered mounts and progress/cancellation.
- Browser I/O: DOM, WebSocket, IndexedDB, user gestures and audio policy live in a browser adapter.
- Native I/O: native window/controller/audio/filesystem types stay out of the shared domain.

Sour's architecture compiles C++ to WASM and hosts it. BananaBreadRust's stated ambition is one Rust codebase for native and WASM. The shared goal of browser delivery should not hide that fundamental difference.

## Primary source files

- [Browser HTML bootstrap](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/src/index.html)
- [React application](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/src/index.tsx)
- [Emscripten startup bridge](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/src/unsafe-startup.js)
- [C++/JS export bridge](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/js/api.js)
- [Emscripten build script](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/build)
- [Emscripten Makefile](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/Makefile)
- [WASM readiness patch](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/resolve_wasm.patch)
- [Socket URL patch](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/arbitrary_ws.patch)
- [FS duplicate-file patch](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/file_create.patch)
