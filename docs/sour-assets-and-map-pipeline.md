# Sour asset, index, bundle and map pipeline

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

Sour's content pipeline is a core part of the browser experience. Sauerbraten expects a large filesystem tree to exist locally; the web client instead discovers the smallest required resource set and retrieves it by content identity.

## 1. Sources and roots

pkg/assets/roots.go defines Root and two major source families:

- Filesystem roots: direct directories for loose files.
- Packaged roots: an index plus content blobs, read from either a filesystem package reader or a remote HTTP reader.

Remote roots load their index, use the index URL hash as a cache key, and retrieve content blobs by ID. A leading ! disables caching for that source. A skip: prefix marks the one root that other roots should omit from some bundle/index resolution paths. A trailing @<base path> scopes the virtual filesystem path prefix.

The packaged index is decoded as **CBOR** in NewPackagedRoot. The browser worker also decodes its source index using cbor-js. This differs from prose in the repository README/asset guide that describes the index as JSON. At the inspected source revision, code is the stronger evidence: document the active index as CBOR and retain the README mismatch as documentation drift.

The root index carries asset IDs, references, textures, sounds, bundles, maps, models and mods. The server uses these records to create fast path-to-ID maps and discover available maps.

## 2. Content addressing and cache

assets/package.py defines a content hash for a file or a group of files. For multiple files it creates a deterministic tar stream with sorted entries and fixed mtime/owner/group metadata before hashing it. This is intended to make an identical asset set produce a stable ID.

Observed platform detail: the source selects sha256sum on non-macOS and sha3-256sum on macOS. These are different digest algorithms. That may make IDs differ across build platforms; do not assume cross-platform hash identity until tested. This is a high-priority reproducibility check, not a proven accidental bug.

The Go cache layer exposes a Store interface with filesystem and Redis-related implementations. AssetFetcher keeps separate request channels for individual assets and bundles so one kind of fetch does not block the other. A bundle miss is rebuilt by reading each referenced asset blob, writing it into a ZIP at its virtual game path, and caching the ZIP.

The browser uses IndexedDB independently from the Go cache. client/src/assets/storage.ts creates database sour-blobs, version 1, object store blobs. The worker caches downloaded blobs by content ID and can cache the index by source URL. The leading ! source marker disables persistent caching for the index/source. Browser and server caches have different lifetimes and trust boundaries.

## 3. Sour index and browser worker

client/src/assets/worker.ts:

- retrieves sources from injected CONFIG.assets;
- loads the source index as an ArrayBuffer and CBOR-decodes it;
- builds lookup maps for asset IDs, bundle IDs and source indices;
- uses XHR with arraybuffer response for remote content;
- reports download progress where Content-Length is available;
- reuses IndexedDB blobs when cached;
- fetches a missing asset by ID from its source;
- loads a bundle from an ID.sour object;
- unpacks the bundle into virtual file entries and returns the buffer/files to the host.

The mobile path modifies the loaded index to reduce memory pressure: it skips/removes selected mod/bundle metadata rather than loading the entire desktop catalog.

The index is a catalog, not the bundle data itself. The worker resolves the catalog's asset and bundle references and uses separate downloads.

## 4. .sour custom bundle format

The Python package builder calls Emscripten's file_packager.py with preload files, captures its generated metadata and binary data, and combines them into one Sour-specific .sour file.

The custom format is:

1. 4-byte big-endian integer: byte length of a JSON array describing directories to create.
2. UTF-8 JSON directory list.
3. 4-byte big-endian integer: byte length of the Emscripten file metadata JSON.
4. UTF-8 JSON metadata, including remote package size and file records with filename/start/end offsets.
5. Raw packed asset bytes.

The browser's unpackBundle reads the two length prefixes with DataView (whose default integer byte order is big-endian), parses both JSON sections and creates Uint8Array views into the packed payload. The source code verifies that this is a custom wrapper around Emscripten file_packager output, not simply a ZIP or an unmodified .data file.

The desktop builder writes a .desktop ZIP containing each file at its game-root-relative path. Web and desktop formats are different delivery artifacts.

## 5. Asset discovery: sourdump

cmd/sourdump is a Go CLI used by Python packaging. Its commands include list, query, dump and download, with one or more roots and target references.

Map resolution includes:

- reading a .ogz file and parsing the map structure;
- inspecting map entities and cube-face texture references;
- resolving vslots/child textures actually used by the map;
- loading the default map settings CFG;
- processing the map-specific CFG if present;
- discovering skybox, cloudlayer and cloudbox textures;
- discovering referenced materials, models, sounds and files;
- including mapshots when available;
- resolving model config/data dependencies;
- mapping an input filesystem path to the virtual game path, e.g. packages/base/<map>.ogz.

sourdump also supports model and CFG dependency extraction. It can resolve targets from an existing filesystem path, a root-relative path or a root-index:path form.

The implementation uses pkg/maps for OGZ parsing and pkg/min for CubeScript/config resource processing. The latter constructs a CubeScript VM and tracks materials, model files, sounds, textures and referenced files. The inventory does not prove full CubeScript language compatibility for arbitrary community CFG files; that must be tested with a corpus of real maps/mods.

## 6. OGZ map parser and map-data boundary

pkg/maps contains Go structs for map headers, entities, cube trees, surfaces, textures, materials, vslots and variables. decode.go reads the gzip-compressed OGZ stream, handles old/new file footer versions and extracts map variables/entities/world data. encode.go writes the header, variables, entities, world data and gzip-compressed OGZ.

Important implementation limits visible in source:

- world cube serialization/deserialization crosses pkg/maps/worldio, a SWIG/Cgo wrapper around Cube 2 C++ world I/O, rather than a fully independent Go parser;
- VSlot conversion has TODOs for Params, Offset, Scroll, ColorScale and GlowColor;
- Encode sets NumPVs and LightMaps to zero with TODO comments;
- the Go map representation and C++ world representation must remain synchronized;
- a Rust parser/encoder cannot claim full OGZ round-trip parity from the Go types alone.

This makes maps/worldio a particularly important language boundary if BananaBreadRust wants a Rust-only map toolchain.

## 7. Python asset builder

assets/base.py builds base game packages. Important arguments include:

- --outdir;
- --textures and --models;
- --download;
- --mobile;
- --prefix;
- --root;
- --player-models;
- optional map-name arguments.

It searches base game map files, appends xmwhub.ogz, allows a none sentinel to suppress maps, builds base and FPS mods, expands player/HUD model dependencies and calls the packager for maps. Model types enumerated include MD2, MD3, MD5, OBJ, SMD and IQM. HUD weapon models include chainsaw/fist/grenade/pistol/rifle/rocket/shotgun families.

assets/package.py contains the Packager, source mappings, asset/bundle/mod/map/model records, hash helpers, sourdump calls, Emscripten bundle creation, desktop ZIP creation and index dump.

assets/quadropolis.py ingests an archived Quadropolis dataset, parses map/mod archive contents, classifies jobs, and filters suffixes the web loader cannot safely or correctly handle. The observed banned endings include native_server, sauerbraten_unix, .exe, .bat, .py and .cgz. Do not treat this filter as a complete archive sandbox or security proof.

## 8. Setup and build scripts

- assets/setup installs cbor2 if absent, creates a cache directory and builds sourdump if missing. The historical base-game archive download/extraction commands are commented out.
- assets/setup-quad downloads the archived Quadropolis nodes dataset if not present.
- assets/build builds desktop and mobile asset outputs from the remote r6481 index source; the desktop output includes models and textures and maps complex/dust2/turbine; the mobile pass is configured for a reduced/none map set.
- assets/build-base generates a prefixed base index and contains an AWS CLI sync to the project's blob storage.
- assets/ci builds a constrained desktop asset set for CI/release.
- assets/requirements.txt pins cbor2==5.4.6.

The asset guide's historical prose mentions approximately one gigabyte of desktop assets, ~1,800 Quadropolis maps, ~1,400 generated maps and roughly 12 GB on disk. Those are dated documentation estimates, not verified current totals.

## 9. Runtime layer precedence

client/src/assets/hook.ts maintains ordered layers for request classes (mod, model, texture and map). It mounts files into the Emscripten filesystem while resolving collisions according to layer priority. Removing a later layer can restore a file from an earlier layer. The loader increments a loading counter so rendering can be paused/blocked during filesystem changes.

This behavior matters for mod support. A simpler “extract ZIP over game directory” implementation may silently change precedence, override restoration, or map-specific files.

## 10. Observed documentation mismatch

The asset guide and root README describe source index files as JSON, whereas current Go and browser code CBOR-decode them. The .sour bundle format itself contains JSON length-prefixed metadata, so the two facts can be confused:

- source/index catalog: CBOR in current code;
- bundle internal metadata: JSON sections around binary payload.

Keep those formats explicit in Rust types and tests.

## Primary source files

- [Asset guide](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets/README.md)
- [Source roots and CBOR index](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/assets/roots.go)
- [Asset fetcher/cache](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/assets/module.go)
- [Asset package builder](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets/package.py)
- [Base source builder](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets/base.py)
- [Quadropolis importer](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/assets/quadropolis.py)
- [Resource extraction CLI](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/cmd/sourdump/main.go)
- [Map decoder](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/maps/decode.go)
- [Map encoder](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/maps/encode.go)
- [Browser worker](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/src/assets/worker.ts)
- [Browser asset hook](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/client/src/assets/hook.ts)
