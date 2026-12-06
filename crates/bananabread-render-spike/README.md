# Bevy gameplay vertical slice

This crate is the native/WebAssembly presentation adapter for P5. It now
presents a core-owned physical player rather than the earlier 2D P1/P2
position-only placeholder.

- `bananabread-core::physics::PhysicsWorld` owns the player state, input
  response, velocity, falling velocity, jump and fixed-step accumulator.
- Bevy samples keyboard state during presentation updates and gives elapsed
  time to the core. The core executes zero or more complete 5 ms physics steps
  and retains any fractional remainder.
- The 5 ms simulation quantum is independent of render cadence. The core test
  suite checks the same one-second input trace at 30, 60 and 144 presentation
  FPS.
- Bevy only converts the immutable player snapshot into a transform. It does
  not own gameplay movement or physics authority.
- The input contract is platform-independent, so the same adapter path is
  compiled for native and `wasm32-unknown-unknown`.

## Native

```bash
cargo run --package bananabread-render-spike
```

Use **WASD** or the arrow keys to move, **Q/E** to turn and **Space** to jump.
The player accelerates toward the source-shaped target velocity instead of
teleporting directly to a new position.

## WebAssembly: WebGL2 baseline

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --package bananabread-render-spike --target wasm32-unknown-unknown
```

The Bevy `3d` feature profile includes its WebGL2 compatibility path. To
create the browser bindings, install a `wasm-bindgen-cli` version matching the
`wasm-bindgen` crate resolved by Cargo, then run:

```bash
cargo tree --package bananabread-render-spike --target wasm32-unknown-unknown --invert wasm-bindgen
wasm-bindgen target/wasm32-unknown-unknown/release/bananabread_render_spike.wasm --out-dir web-dist --target web
cp web/index.html web-dist/index.html
python3 -m http.server --directory web-dist 8080
```

Open `http://127.0.0.1:8080`. A local loopback address is a secure context for
browser WebGPU APIs.

## WebAssembly: WebGPU profile

This is a separate build, not an automatic runtime fallback:

```bash
cargo build --release --package bananabread-render-spike --target wasm32-unknown-unknown --features webgpu
```

Run the same `wasm-bindgen` and static-server steps against the newly built
WASM artifact. This profile requires a browser with WebGPU support.

The default build is the WebGL2 baseline. Enabling the `webgpu` feature causes
Bevy to select WebGPU instead of WebGL2.

## Current physics boundary

The core reproduces the pinned source's default player dimensions, 5 ms
nominal step, velocity interpolation, longitudinal movement speed multipliers, gravity,
jump impulse and ten spatial movement subdivisions on an infinite flat floor.
This is a genuine moving, turning and jumping core-owned entity, but it is not
yet full BananaBread/Sour physics.

Not implemented in this slice: static octree/map collision, walls, slopes,
stairs, water/materials, dynamic-player collision, clip planes, MPR paths,
game callbacks, audio, animation, map loading or source/C++ trajectory parity.
The source physics scheduler's time scaling and interpolation behavior also
remain separate follow-up work. See `docs/movement-reference.md` and
`docs/gameplay-contract.md` for the pinned source contract and explicit limits.
