# Bevy renderer spike

This crate is a disposable presentation experiment for P4. It does not move gameplay into Bevy.

- `bananabread-core` owns the simulation world and fixed tick.
- Bevy 0.20.1 owns the application loop, input collection, camera, light, mesh and presentation.
- The adapter copies the core snapshot into one visual transform.
- The test scene is generated from primitives; it does not imply that OGZ assets or BananaBread maps are supported yet.

## Native

```bash
cargo run --package bananabread-render-spike
```

Use **WASD** or the arrow keys to move the player. The scene is intentionally simple: a ground plane, one player-shaped cuboid, a point light and a camera.

## WebAssembly: WebGL2 baseline

```bash
rustup target add wasm32-unknown-unknown
cargo build --release --package bananabread-render-spike --target wasm32-unknown-unknown
```

The Bevy `3d` feature profile includes its WebGL2 compatibility path. To create the browser bindings, install a `wasm-bindgen-cli` version matching the `wasm-bindgen` crate resolved by Cargo, then run:

```bash
cargo tree --package bananabread-render-spike --target wasm32-unknown-unknown --invert wasm-bindgen
wasm-bindgen target/wasm32-unknown-unknown/release/bananabread_render_spike.wasm --out-dir web-dist --target web
cp web/index.html web-dist/index.html
python3 -m http.server --directory web-dist 8080
```

Open `http://127.0.0.1:8080`. A local loopback address is a secure context for browser WebGPU APIs.

## WebAssembly: WebGPU profile

This is a separate build, not an automatic runtime fallback:

```bash
cargo build --release --package bananabread-render-spike --target wasm32-unknown-unknown --features webgpu
```

Run the same `wasm-bindgen` and static-server steps against the newly built WASM artifact. This profile requires a browser with WebGPU support.

The default build is the WebGL2 baseline. Enabling the `webgpu` feature causes Bevy to select WebGPU instead of WebGL2.

## Scope limits

This spike validates the boundary between a platform-independent simulation and a Bevy renderer. It is not yet a browser runtime certification, performance benchmark, map loader, asset conversion pipeline, custom render pass, or physics-parity test.
