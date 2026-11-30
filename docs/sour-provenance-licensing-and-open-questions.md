# Sour provenance, licenses and unresolved audit questions

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

## 1. License policy stated by Sour

The root README states that projects forked into Sour retain their original licenses and that Sour's glue code and subsequent modifications are licensed under the MIT license in the root LICENSE.

The root LICENSE is MIT, copyright Caleb Foust (2024). It permits commercial use, modification, redistribution and sublicensing subject to preserving the notice and license text. This is not a blanket MIT relicensing of vendored source or bundled game assets.

## 2. Licenses explicitly found in the current tree

| Path/component | License evidence | Treatment |
|---|---|---|
| Root glue/new code | Root LICENSE, MIT | MIT notice/terms apply to the covered Sour-authored portions |
| pkg/gameserver | BSD 2-Clause, copyright Alexander Willing 2014–2019 | Preserve BSD notice and disclaimer |
| pkg/enet | BSD 2-Clause file, copyright Alexander Willing 2014–2019 | Preserve component license |
| pkg/enet/enet | ENet license text, copyright Lee Salzman 2002–2024 | Preserve ENet license |
| game/src/enet | ENet license text, copyright Lee Salzman 2002–2020 | Preserve the version actually shipped with this subtree |
| pkg/chanlock | Apache License 2.0 | Preserve license, modified-file notices and NOTICE attribution when applicable |
| proxy/websockify.c | Source header says LGPL version 3 and refers to docs/LICENSE.LGPL-3 | This referenced license file was not found in the inspected tree; resolve before copying or redistributing the proxy |
| game/src/include/SDL_copying.h | SDL copying/license text present | Audit the actual included SDL header set and upstream version |
| assets and map packages | Many per-file/per-directory readmes and license markers | Asset-level provenance audit required; no global asset license inferred |

The tree also contains pkg/gameserver/timer/LICENSE and individual asset license files. Their precise obligations should be transcribed from the actual files before reuse; this document intentionally does not infer them from the directory name.

## 3. Code and content are different license domains

The following must be tracked separately:

- C++ engine source and upstream Cube 2 files;
- ENet C source used by browser/native builds;
- Go game-server fork;
- SWIG/cgo bindings and generated wrapper code;
- proxy C code based on websockify-c;
- browser-side TypeScript/React code;
- build scripts and their dependencies;
- base game maps, models, textures, fonts, sound effects and music;
- Quadropolis community maps/mods and any extracted derivatives;
- generated compressed textures and .sour/.desktop bundles.

A source file's root MIT context does not prove that the original artist or upstream author licensed a texture, sound or model under MIT. Likewise, an asset's attribution license does not automatically license the code that loads it.

## 4. Reuse rules for BananaBreadRust

Before copying code or data:

1. Record exact Sour path and blob/commit.
2. Identify whether it is Sour-authored glue or a forked/vendored upstream file.
3. Read the nearest license/readme/header and retain copyright/attribution notices.
4. For generated files, record the source inputs and generator, not just the generated output.
5. For assets, track author/source/asset hash/license separately.
6. Do not assume that a package archive or content hash removes attribution or share-alike obligations.
7. Do not copy websockify-derived proxy code until the missing LGPLv3 license reference and exact source lineage are reconciled.

This is an engineering provenance checklist, not legal advice.

## 5. Issues and discrepancies observed

### A. /service/proxy route is not in Sour's Go mux

client/src/unsafe-startup.js and the main React app construct a proxy URL under /service/proxy/. cmd/sour/serve.go visibly registers /, /ws/, /api/ and /assets/<n>/. proxy/wsproxy exists as a separate C executable, but the repository snapshot does not document the deployment route that connects these pieces. Record a deployment diagram and test before claiming the proxy is integrated.

### B. README calls the source index JSON; code uses CBOR

Root/asset prose describes JSON asset index files. pkg/assets/roots.go calls cbor.Unmarshal and client/src/assets/worker.ts decodes the index with cbor-js. The .sour bundle carries JSON sections, which is separate. Document the two formats independently.

### C. Asset guide link is stale

Root README links to services/assets, but the current directory is assets/ and its guide is assets/README.md.

### D. WebSocket patch not in active build script

game/websocket_hook.patch exists, but game/build applies file_create.patch, arbitrary_ws.patch and resolve_wasm.patch only. Treat websocket_hook.patch as dormant until a build trace demonstrates otherwise.

### E. Discord auth is visibly incomplete in the client

discord.ts has empty login/copyKey/regenKey handlers and sends an empty code in initialize in the inspected version. Do not depend on Discord auth without a full end-to-end test.

### F. Map model is not complete round-trip evidence

pkg/maps/decode.go TODOs VSlot Params/Offset/Scroll/ColorScale/GlowColor. encode.go writes NumPVs and LightMaps as zero with TODO markers. The worldio C++/SWIG dependency remains in the parse/write path.

### G. Cross-platform asset hash behavior needs validation

assets/package.py chooses sha256sum off macOS and sha3-256sum on macOS. Verify whether asset IDs are expected to be identical across build hosts. Do not claim cross-platform deterministic IDs until a fixture is built on both environments.

### H. Game-server identifiers can collide

Server manager source includes a TODO comment warning that generated short server identifiers can collide. Test collision probability and fix before relying on identity as a security boundary.

### I. Persistence wiring needs runtime confirmation

Session code imports Redis and cluster structs carry Redis/DB fields, but declarations alone do not prove the production process initializes/configures those services correctly. Trace the complete constructor/configuration path.

## 6. Open questions by priority

### P0: resolve before a compatible multiplayer/browser implementation

- What exact service owns /service/proxy/ in the published deployment?
- Is there a single WS proxy per Sour instance, and how are host/port targets authorized?
- Which socket path carries the actual game packets in the live browser build?
- What are the protocol version, supported message sets and channel/ACK semantics?
- Are the Go cluster and C++ client expected to connect through two separate WebSocket sessions?

### P1: resolve before porting assets/maps

- Is CBOR the only active index format, or is JSON supported elsewhere?
- Are bundle hashes stable across OSes and tool versions?
- Which CubeScript commands/files can pkg/min resolve, and what is unsupported?
- Which map versions, vslot fields and entity types round-trip correctly?
- What is the full asset licensing inventory, especially for community content and audio?

### P2: resolve before production polish

- Is Discord auth operational end-to-end?
- Are there browser tests or only the explicit Go unit tests listed in the inventory?
- What is the current status of WebGL2/browser compatibility and mobile audio?
- Which CI toolchain pins are still necessary?
- What test fixtures exist for maps, bundles, protocol packets and demo/session files?

## 7. Evidence and change discipline

For every future port decision, label it:

- **Observed:** directly visible in pinned code or a reproducible test.
- **Documented:** stated by the upstream README/maintainer notes but not independently reproduced.
- **Inferred:** architectural conclusion drawn from source relationships.
- **Unknown:** requires more source inspection, external deployment evidence or runtime reproduction.

Keep the source commit, path and function next to each claim. Do not turn a comment, TODO, README claim or mere presence of a dependency into evidence that a feature works.

## Primary links

- [Root MIT license](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/LICENSE)
- [Sour license policy](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/README.md)
- [Proxy README](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/proxy/README.md)
- [Websockify-derived C source header](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/proxy/websockify.c)
- [Package license files](https://github.com/cfoust/sour/tree/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg)
