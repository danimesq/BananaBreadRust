# Bevy gameplay vertical slice

This crate is the native/WebAssembly presentation adapter for P5. A headless
core-owned player is rendered by Bevy and can be controlled from the keyboard.

- `bananabread-core::physics::PhysicsWorld` owns the player state, movement,
  velocity, falling velocity, jump and fixed-step accumulator.
- Bevy samples logical input from each presentation frame and gives elapsed
  time to the core. The core executes zero or more complete 5 ms physics steps
  and retains any fractional remainder.
- The 5 ms simulation quantum is independent of render cadence. Core tests
  compare the same one-second input trace at 30, 60 and 144 presentation FPS.
- Bevy consumes immutable core snapshots. It does not own movement or physics.
- The floor is loaded as an external glTF scene asset. It is a small,
  self-authored test scene, not a BananaBread/Sour map or redistributed asset.
- The same core and adapter compile for native and `wasm32-unknown-unknown`.

## Native

```bash
cargo run --package bananabread-render-spike
```

Use **WASD** or the arrow keys to move, **Q/E** to turn and **Space** to jump.
The player accelerates toward the source-shaped target velocity instead of
teleporting directly to a new position. The imported glTF ground scene is read
from this crate's `assets/` directory.

## WebAssembly: WebGL2

```bash
rustup target add wasm32-unknown-unknown
cargo build --package bananabread-render-spike --target wasm32-unknown-unknown
```

To package a browser build, install a `wasm-bindgen-cli` version matching the
crate version selected by Cargo, then run:

```bash
cargo tree --package bananabread-render-spike --target wasm32-unknown-unknown --invert wasm-bindgen --depth 0 --prefix none
wasm-bindgen target/wasm32-unknown-unknown/debug/bananabread_render_spike.wasm --out-dir web-dist --target web
cp crates/bananabread-render-spike/web/index.html web-dist/index.html
cp -R crates/bananabread-render-spike/assets web-dist/assets
python3 -m http.server --directory web-dist 8080
```

Open `http://127.0.0.1:8080`. The web build uses the static `assets/` URL
root; the native build resolves the same files relative to this crate.

### Automated browser smoke test

CI builds the WASM app with the opt-in `browser-smoke` feature, packages it
with the matching `wasm-bindgen-cli`, serves the generated files and runs
Chromium with software WebGL2. The Playwright test verifies:

1. Bevy creates a non-empty WebGL2 canvas.
2. The glTF ground scene is fetched and its asset dependencies finish loading.
3. Pressing **W** in the canvas changes the player position reported by the
   core snapshot.

The `browser-smoke` feature exposes read-only DOM data attributes from the
Bevy adapter for the test only. The core remains DOM-free. The default browser
build does not include this diagnostic feature.

CI run [#137](https://github.com/danimesq/BananaBreadRust/actions/runs/47669659972)
passed the complete flow: native Bevy, WebAssembly/WebGL2 packaging, Chromium
smoke, and the separate WebAssembly/WebGPU compile check. The browser smoke
confirmed canvas creation, glTF loading/instantiation, and player movement
from W input. Bevy probes an optional `p5_ground.gltf.meta` sidecar; the test
allows only that exact 404 fallback after the main glTF asset has returned 200
and the scene has instantiated. Other missing resources and console errors
remain failures.

For a local run after packaging the WASM app:

```bash
cd crates/bananabread-render-spike/web
npm install --no-package-lock
npx playwright install chromium
npm run smoke
```

The static server must be running at `http://127.0.0.1:8080` before the test.

## WebAssembly: WebGPU profile

This is a separate build, not an automatic runtime fallback:

```bash
cargo check --package bananabread-render-spike --target wasm32-unknown-unknown --features webgpu
```

The default build uses the WebGL2-compatible path. Enabling `webgpu` selects
WebGPU instead and requires a browser with WebGPU support. CI validates the
WebGPU compilation profile; the automated browser interaction test currently
targets the WebGL2 baseline.

## Current physics boundary

The core reproduces the pinned source's default player dimensions, 5 ms
nominal step, velocity interpolation, longitudinal movement speed multipliers,
gravity, jump impulse and ten spatial movement subdivisions on an infinite
flat collision floor. This is a real core-controlled player in a Bevy scene,
but it is not full BananaBread/Sour physics.

Not implemented in this slice: OGZ/map loading, static octree collision,
walls, slopes, stairs, water/materials, dynamic-player collision, clip planes,
MPR/ellipse paths, game callbacks, audio, animation, or source/C++ trajectory
parity. The source physics scheduler's time scaling and interpolation behavior
remain follow-up work. The imported glTF is a test floor only; it does not
provide collision geometry. See `docs/movement-reference.md` and
`docs/gameplay-contract.md` for the pinned source contract and explicit limits.
