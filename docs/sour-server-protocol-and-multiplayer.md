# Sour server, protocol and multiplayer inventory

**Source snapshot:** cfoust/sour commit 2ed2b492d5491dfaf41fb883e6646c666e0f6035.

This document separates the browser control protocol, Sauerbraten game protocol, ENet transport and standalone WebSocket proxy. They are related, but they are not interchangeable.

## 1. Go server topology

The primary executable is cmd/sour. The serve command composes:

- AssetFetcher for content sources and map bundles;
- ServerManager for in-process Go game-server instances;
- Cluster for users, commands, matchmaking, sessions and spaces;
- WebSocket ingress for browser clients;
- ENet/UDP ingress for desktop clients;
- optional Sauerbraten server-info/master services;
- embedded static browser site and local asset roots.

Published defaults document browser HTTP on port 1337 and desktop ENet on UDP port 28785.

## 2. Shared connection contract

pkg/server/ingress/module.go defines a Connection interface implemented by WSClient and ENetClient. It includes session/network state, remote host/device type, logical connect/disconnect, packet send/receive channels, out-of-band command channels, disconnect notification and destruction.

This allows cluster/user orchestration to operate across both transports without putting transport-specific types into the user model.

### Browser control ingress: /ws/

pkg/server/ingress/ws.go uses nhooyr.io/websocket and CBOR. Its operation-numbered envelope is:

| Direction | Operation | Role |
|---|---|---|
| Server → client | Info | Master server records and cluster server list |
| Server → client | ServerConnected | Notify selected/created server |
| Server → client | ServerDisconnected | Disconnect reason/message |
| Server → client | ServerResponse | Correlated response to command |
| Server → client | AuthSucceeded / AuthFailed | Authentication outcome |
| Server → client | Chat | Global chat |
| Client → server | Connect | Join a cluster-managed server target |
| Client → server | Disconnect | Leave selected server |
| Client → server | Command | Submit cluster command with request ID |
| Client → server | DiscordCode | Submit provider-auth code |
| Both ways | Packet | Raw Sauerbraten bytes plus channel |

The structures carry integer operation tags, server host/port/info, target, command/request ID, response status/text, server ownership/internal flags, or packet channel/data/length.

The WebSocket ingress uses binary CBOR messages. Its source comments that WebSocket sends do not receive ENet-style packet acknowledgements. It has bounded queues; slow clients are closed rather than allowing unbounded buffering. Server/master information is broadcast periodically.

### Desktop ingress: ENet/UDP

pkg/server/ingress/enet.go wraps the repository's Go ENet host/peer API. It accepts desktop UDP connections, receives raw game packets, forwards them into common connection channels and sends outgoing packets through ENet. Unlike the browser adapter, desktop sends wait for ENet acknowledgements with a timeout.

The ingress can issue an initial command, normally to a configured lobby. Optional server-info services can expose Sauerbraten-compatible information and master registration.

### Game packet layer

The cluster CBOR Packet carries a channel and raw Sauerbraten packet data. pkg/game/protocol, pkg/game/io and pkg/gameserver/protocol define Go message types and binary serializers.

The browser client/game.ts has a large Cube message enumeration and integer/string codec. This is game-protocol vocabulary, not the CBOR envelope. Keep those two layers distinct.

## 3. Emscripten socket versus cluster ingress

The C++ browser engine's network socket URL is rewritten through Emscripten patches and JavaScript callbacks. The browser target is constructed below /service/proxy/, with an alternate URL form /service/proxy/u/<host>:<port>.

This is **not** /ws/. The Go HTTP mux registers /ws/ but does not register /service/proxy/. The repository contains proxy/wsproxy, a C WebSocket-to-TCP/UDP proxy. The complete deployed route/port mapping is not present in the inspected tree; treat it as an external deployment dependency and open question.

A Rust client that needs interoperability cannot assume the game socket can be sent to the cluster's CBOR control socket. It must implement/consume the relevant transport and game protocol bridge, or deliberately use a different network design.

## 4. Cluster and user orchestration

pkg/server/service/module.go defines Cluster state including the user orchestrator, server manager, matchmaking coordinator, space manager, asset fetcher, command registry, per-host create cooldown/state and session contexts.

pkg/server/service/users.go models each user with connection/session, status, name, server session, current game server/client, ELO state, command/message queues, protocol proxies and raw packet topics. Connection lifetime is distinct from the user's current game-server session lifetime.

commands.go exposes actions around joining, private game creation, duels/queues, stopping duels and help. Server creation has a cooldown and tracks one server per host to limit repeated creation.

## 5. Game-server manager and match lifecycle

pkg/server/servers/module.go manages GameServer objects. A server is created from a preset and includes a Go gameserver.Server, mode/map state, alias/description, map entities, packet proxies, kick/packet channels, timestamps and context lifecycle.

The manager fetches and parses map entities, starts packet/asset polling goroutines and removes a server when its context exits. Idle non-aliased servers can be pruned after ten minutes.

A comment in FindIdentity explicitly notes that the short generated server identifier can collide. Retain this as a correctness/security concern.

## 6. Go game-server feature scope

pkg/gameserver/README.md identifies this package as forked from sauerbraten/waiter. Its documented support includes:

- FFA, insta, team insta, effic, team effic, tactics and team tactics;
- CTF, insta CTF and effic CTF;
- chat and team chat;
- weapon change, shooting, killing, suicide and spawning;
- global/local auth commands and auth-on-connect;
- sharing master and setting mastermode;
- forcing mode/map, pausing/resuming with countdown;
- team locking, map queueing, name changes and extinfo.

The same README lists as not implemented at that snapshot:

- modes requiring bases or tokens;
- in-game server demo recording;
- /checkmaps comparison against server hash/majority;
- overtime/golden goal;
- bots, map voting and coop edit commands such as /sendmap and /getmap;
- claiming master with /setmaster 1 (relinquishing/sharing is described separately).

Its TODO includes capture/regen capture, intermission stats, a stats command and keeping frags/deaths across reconnects.

**Nuance:** the outer Sour service has separate packet/session recording in pkg/server/service/sessions.go. That is not the same as game-server demo recording described as missing by the Waiter README.

## 7. Modes and shared mechanics

The Go mode layer includes:

- game/mode.go: Mode, timer and packet-handler interfaces;
- deathmatch.go: teamless deathmatch and FFA/Effic/Insta/Tactics/team variants;
- ctf.go: CTF, Effic CTF and Insta CTF;
- coop.go: cooperative edit mode;
- flags.go: flag initialization, touch, carrier, drop and reset;
- pickups.go: weapons, health, armor, boost and quad pickups with timers;
- clock.go: timed/endless clocks, pause/resume and cleanup;
- additional player, team, geometry, entity, relay and packet files.

This is a separate server-authority implementation, not a wrapper around the C++ client simulation.

## 8. Matchmaking, ratings and spaces

pkg/server/service/matchmaking.go implements duel phases (warmup, battle, overtime and done), with ELO/MMR state. Configurable behavior includes warmup/game duration, win threshold, overtime, respawn policy and pause-on-death. Read pkg/mmr and runtime config before attempting rating compatibility.

pkg/server/verse manages named spaces/lobbies, aliases, descriptions and links. This is a service-level concept, not a map format or game-world ECS.

## 9. Map transfer, consent and session recordings

The map-transfer path can send a raw OGZ in a limited coop case. Otherwise it checks whether the user has authorized server-side CubeScript/asset delivery, temporarily moves the client to a purgatory map, builds and transfers a map bundle, asks the client to mount it, then restores the target mode/map and refreshes time/server welcome state.

pkg/server/service/cs.go generates an authorization script/key, records consent with a 30-day expiration and sets up CubeScript. pkg/server/service/maps.go handles consent, raw map transfer, demo bundle transfer, client acknowledgements and timeouts.

pkg/server/service/sessions.go records raw packets in both directions with timestamps, encodes Sauerbraten demo and session formats, gzip-compresses them and stores Redis keys with 48-hour TTL. pkg/server/service/api.go serves a demo retrieval endpoint under /api/demo/<id>.

## 10. Server-info and master behavior

pkg/server/servers/serverinfo.go contains a UDP server-info service and master registration. This is separate from the browser CBOR control channel.

## 11. Security, correctness and interoperability questions

Resolve before implementing compatibility:

- Exact route/port mapping for /service/proxy/ and whether/how wsproxy is deployed.
- Whether cluster /ws/ and engine proxy sockets are used simultaneously in the actual published deployment.
- Which Sauerbraten protocol version/messages are supported by the Go server.
- Whether short generated server ID collision risk was addressed.
- Whether auth/Discord flow works in a real deployment.
- Whether map bundle transfer has tests for malicious/invalid archives, paths, names and disconnect races.
- Whether Redis/database services are initialized and connected in deployment; fields alone do not prove that.
- Which Waiter README limitations remain true in the current fork.

## Primary source files

- [Server composition](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/cmd/sour/serve.go)
- [WebSocket ingress](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/ingress/ws.go)
- [ENet ingress](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/ingress/enet.go)
- [Shared ingress contract](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/ingress/module.go)
- [Cluster state](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/module.go)
- [User/session model](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/users.go)
- [Server manager](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/servers/module.go)
- [Waiter feature scope](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/gameserver/README.md)
- [Duel matchmaking](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/matchmaking.go)
- [Consent and asset authorization](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/cs.go)
- [Map transfer](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/maps.go)
- [Session/demo recording](https://github.com/cfoust/sour/blob/2ed2b492d5491dfaf41fb883e6646c666e0f6035/pkg/server/service/sessions.go)
