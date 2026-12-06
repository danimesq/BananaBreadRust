# Sour build, CI, toolchain and dependency inventory

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

## 1. Build is a multi-artifact pipeline

Sour is not built with one compiler invocation. The release workflow builds independent artifacts and combines them:

1. C++ game client → Emscripten JavaScript/WASM.
2. React/TypeScript browser app → Parcel static files.
3. Maps/models/textures/audio → Sour index and asset blobs.
4. Go executable → server binary with embedded frontend.
5. C ENet dependency → built native library.
6. Linux/macOS packages → GoReleaser archive/Homebrew formula.

The release workflow triggers on version-like tags matching *.*.*.

## 2. Go server

The root go.mod declares module github.com/cfoust/sour and Go 1.22.0. Dependencies include CUE, Kong CLI, ENet binding, CBOR, Redis, GORM/SQLite, WebSocket, YAML, compression, logging and utility libraries.

The repository documentation lists:

~~~sh
go build ./cmd/sour
go test ./...
~~~

GoReleaser configurations set CGO_ENABLED=1. The release workflow builds the nested pkg/enet/enet C library before GoReleaser packaging. The map/CubeScript packages also include cgo/SWIG boundaries, so a Rust rewrite of the server does not remove all native build requirements unless those are replaced or isolated.

## 3. Browser client

client/package.json pins Parcel 2.7.0, React 17.0.2, TypeScript 4.3.5 and the UI, input, IndexedDB and CBOR dependencies.

Commands documented in the repository:

~~~sh
cd client
yarn install
yarn serve
yarn build
~~~

The package has two Parcel targets: default output under client/dist and a package target under pkg/server/static/site. The Go static package embeds the built site with go:embed. The release workflow uses Node 14.17.5 and Yarn to build the browser client.

## 4. Emscripten game

The CI workflow installs Emscripten SDK 3.1.8, activates it, then runs game/build. The script invokes emmake make client, applies the generated-loader patches and stages sauerbraten outputs under game/dist/game.

The game Makefile requires the EMSCRIPTEN environment. It configures:

- C++03;
- -O1 and legacy LLVM pass manager;
- SDL2, SDL_image and SDL_mixer Emscripten ports;
- zlib and ENet;
- WebGL2 and FULL_ES3;
- initial memory 32,768,000 bytes with memory growth enabled;
- -Oz, no automatic runtime exit and forced filesystem;
- explicit exported C/C++ function names and cwrap support.

The source's CLIENT_OBJS list covers shared, engine and fpsgame subsystems. The build script compiles client only, although the Makefile retains server/master targets.

## 5. Asset generation prerequisites

The CI asset job installs build tools including build-essential, CMake, ImageMagick, inotify utilities, unrar and zlib development headers. It installs the Emscripten SDK, runs assets/setup to build sourdump, then assets/ci to generate the release asset set.

The Python package requirements pin cbor2. The packager invokes Emscripten's file_packager.py and ImageMagick to create compact content bundles.

Common developer workflow documented in the asset scripts:

~~~sh
cd assets
./setup
python3 base.py
python3 base.py complex dust2 turbine
~~~

The second command is an example subset build, not a statement that all assets are downloaded automatically by setup.

## 6. Release workflow steps

The inspected .github/workflows/ci.yml runs only on version tags and has jobs:

- build-game: Ubuntu, Emscripten 3.1.8, builds game client and uploads generated game files.
- build-client: Ubuntu, checkout with LFS, Node 14.17.5, Yarn build, copies HTML/favicon/background and uploads client.
- build-assets: Ubuntu, install native/Emscripten/ImageMagick/rar tooling, build sourdump, generate asset output and upload it.
- build-linux-binary: waits for the three artifacts, places client/game under pkg/server/static/site, assets under assets/dist, installs Go 1.23, builds ENet and runs GoReleaser with the Linux config.
- build-darwin-binary: same composition on macOS, installs automake and builds SWIG 4.1.1 from source, builds ENet, then GoReleaser with the Darwin config.
- draft-release: gathers Linux/macOS binaries and prepares the release/Homebrew tap update.

The workflow checks out Git LFS for the web client/assets jobs. GoReleaser is invoked at v1.23.0. The build environment pins differ by component; do not assume one shared toolchain version.

## 7. Native dependency boundaries

The repository contains these notable non-Go runtime/build boundaries:

| Component | Language/technology | Why it matters |
|---|---|---|
| Cube 2 client | C++ | Browser game behavior/rendering source |
| Emscripten | C++→WASM compiler/toolchain | Generates browser engine |
| SDL2 ports | C | Window/input/audio compatibility layer for Emscripten |
| ENet | C | Reliable UDP transport |
| pkg/maps/worldio | C++/SWIG/cgo | Cube world/OGZ low-level operations |
| pkg/cs | C++/SWIG | CubeScript VM binding |
| proxy/wsproxy | C | WebSocket-to-TCP/UDP forwarding |
| Asset builder | Python | Packages and hashes content, invokes Emscripten tools/ImageMagick |
| Frontend | TypeScript/JavaScript | React browser shell and asset worker |

The Go game-server package has Go code, but the overall product build includes CGO, C/C++ libraries and external build tools.

## 8. Reproducibility and maintenance flags

- Emscripten is pinned to 3.1.8 in CI; this is a historical pin, not an up-to-date recommendation.
- Node 14.17.5 is pinned in the client build job; assess compatibility/security before reusing that exact toolchain.
- Go module declares Go 1.22.0, while release jobs use Go 1.23.
- macOS build explicitly bootstraps SWIG 4.1.1 from source.
- Asset hashing selects SHA-256 on non-macOS and SHA3-256 on macOS in the inspected Python code. Verify whether cross-platform bundle IDs are intended to be identical.
- game/build applies three patches to generated loader code. A generated output change can invalidate patch hunks; test patch application and output behavior.
- The release pipeline's source inputs include remote asset sources and external tools. Pin/download checksums if reproducible supply-chain behavior is required.

## Primary source files

- [CI workflow](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/.github/workflows/ci.yml)
- [Linux GoReleaser config](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/.github/goreleaser-for-linux.yaml)
- [macOS GoReleaser config](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/.github/goreleaser-for-darwin.yaml)
- [Root Go module](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/go.mod)
- [Browser package manifest](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/package.json)
- [Game Makefile](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/game/src/Makefile)
- [Asset build scripts](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets)
- [Proxy Makefile](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/proxy/Makefile)
