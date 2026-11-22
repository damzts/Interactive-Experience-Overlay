# Rewrite Phases

Tracks progress on replacing the Node `@ieom/server` with this C++ kernel.
Full context and the original plan: see the approved plan doc referenced in
project memory, and [`../README.md`](../README.md) for build/run instructions.

Scope decisions (locked in): whole kernel → C++; overlay/admin stay as web
clients. **Dropped**: WebRTC online rooms/POV/screen-share, OBS bridge, Google
OAuth/cloud. **Kept**: Twitch (IRC+EventSub), Persona (TTS+LLM). Fresh WS+JSON
protocol (not Socket.IO-compatible). Pragmatic C++ stack: CMake + vcpkg +
Boost.Beast, not hand-rolled.

---

## ✅ Phase 0 — Scaffold & build

CMake + vcpkg manifest, `build.ps1` (auto-discovers VS Build Tools, imports
MSVC env, drives cmake/ninja/vcpkg/ctest), `Settings` env-var loader, spdlog.
Clean build + run verified.

## ✅ Phase 1 — Domain core (pure, test-first)

Everything in `src/core/`, zero I/O, 65 Catch2 tests:
- `bus` — JSON-payload event bus + `BusFrame` envelope + `on_any` observer.
- `kernel` + `ports/integration` — topological boot (Kahn's algorithm), deps
  declared at registration (not baked into the integration), reverse-order
  shutdown.
- `scene` — the state machine, unified onto the bus (TS had a dual
  bus+EventEmitter split; collapsed to one seam here).
- `scheduler` — pure `SchedulerPolicy`: interval jitter, chance, cooldown,
  scene whitelist, idle re-arming, `TRANSITIONING` suppression. The real timer
  is deferred to a future adapter (not needed until something drives it live).
- `automation` — `AutomationEngine` + stateful `AutomationGate`
  (cooldown/everyN/window, widget-signal matching, single-hop synthetic
  guard).
- `chat_reactions` — keyword/command/regex matcher + `{{user}}/{{text}}/{{channel}}`
  interpolation.
- `runtime_state` — in-memory session store (ambiance-leader field dropped;
  moot with a single overlay slot).
- `ambiance` — `should_trigger` + `pick_weighted_action` (injected RNG) +
  fixed-size history ring.
- `persona` — `render_event_template`, `select_chat_text` (trigger modes),
  `select_event_line`; the LLM/TTS "brain" itself is Phase 5 adapter work.
- `config` — JSON `Config` holder (`apply_patch`) + section parsers
  (`parse_scheduled_events`, `parse_automation_rules`,
  `parse_chat_reaction_rules`, `parse_persona_config`).

## ✅ Phase 2 — SQLite persistence adapter

`ports/config_store.h` (`ConfigStore` interface + header-only
`seed_if_empty`), `adapters/sqlite/sqlite_config_store` — one
`config_store(key, value)` table, value = JSON text per top-level `AppConfig`
section. Collapses the TS kernel's ~30 dedicated tables into one simple,
sufficient store. WAL mode, upsert, round-trip-to-disk verified (71 tests
total). `ieom_adapters` is a separate CMake static lib from `ieom_core` so the
pure core stays free of SQLite (or any) external dependency.

## ✅ Phase 3 — Transport adapter + protocol

`src/protocol/` (pure, tested): `envelope` (`{t,id,d}` message parse/build),
`public_signals` (the `ev:*` allowlist — the one seam the old TS kernel had
exactly right, ported faithfully).

`src/adapters/transport/ws_http_server.{h,cpp}` — a Boost.Beast WS+HTTP
server, entirely hidden behind the `WsHttpServer` pimpl facade (nothing else
in the kernel ever names a Beast type). Serves overlay/admin static builds,
`/api/health`, and the `/ws` protocol endpoint. Enforces the single-overlay
slot. Forwards allowlisted bus events to clients generically via
`bus.on_any(...)` — zero per-event transport code.

`src/main.cpp` is now a real composition root, not a stub: boots
`SqliteConfigStore` + `Kernel` + `SceneManager` + `RuntimeStateStore`, starts
`WsHttpServer`, and wires:
- Commands: `cmd:scene.change`, `cmd:panic`, `cmd:widget.toggle`,
  `cmd:overlay.trigger`, `cmd:config.patch`.
- Query: `q:sync`.
- Bus → `sig:*` translation (scene/transition/overlay-trigger) — kept in
  `main.cpp`, not in the transport adapter, so the adapter stays generic.

**Verified end-to-end** with a real Node `ws` client (not just unit tests):
full round trip of query hydration, scene transitions, widget toggling, config
patches, and error replies for unknown queries, against the actual running
binary.

**Per explicit decision: the transport layer itself has no unit tests.** It's
almost entirely Boost.Beast async plumbing (callbacks, session lifecycle) with
little pure logic to isolate — manual/E2E smoke testing is the right tool
here. Only `src/core/` is unit-tested (79 tests total, all passing).

---

## ⬜ Phase 4 — Client rework (overlay/admin transport)

**Goal / milestone:** the real overlay renders driven entirely by this C++
kernel, with scene change / widget toggle / ambiance / config save verified
through the actual built UI (not just a smoke-test script).

Work:
- Design and build a `KernelClient` transport module in both `overlay/src/` and
  `admin/src/` (scoped to each app's existing `socket/` layer) that speaks the
  fresh `{t,id,d}` protocol over a plain `WebSocket`, replacing
  `socket.io-client`. Needs: connect with `?role=`, send `cmd:*`/`q:*`,
  correlate `q:*` replies by `id`, dispatch `sig:*` and `ev:*` messages to
  per-type listeners (mirroring the old `onKernelSignal` ergonomics).
- Remove dropped-feature UI that now has no kernel behind it: WebRTC/RTC code
  (`overlay/src/rtc/*`, screen-share, POV stream renderers), and the admin
  panels for OBS, Online Rooms/POV, capture-sources, cloud auth/licensing.
  This is the "massive cleanup" half of the original ask — it happens here,
  paired with the client rework, not as a separate pass.
- Hook up whatever minimal set of commands/signals the real overlay needs
  beyond today's Phase-3 subset (check `docs/protocol.md`'s "not yet
  implemented" list against what the trimmed overlay actually calls).
- E2E verification: build the overlay, point it at the running kernel, drive
  it from a (possibly also-reworked, possibly still-stubbed) admin UI, and
  confirm scene switches, widget open/close, and config round-trip to SQLite
  across a kernel restart.

## ⬜ Phase 5 — Integrations behind ports (Twitch, Persona)

- Add `ixwebsocket` + `libcurl` to the vcpkg manifest.
- `TwitchAdapter`: IRC chat (`ixwebsocket`, `wss://irc-ws.chat.twitch.tv`) +
  EventSub (`ixwebsocket` WS + `libcurl` for Helix REST), emitting onto the
  bus (`chat:message`, `twitch:*`) — these are already on the `ev:*`
  allowlist from Phase 3, so they reach clients with zero new transport code.
  Feeds `core/chat_reactions`.
- Persona: `SapiTtsAdapter` (Windows SAPI via COM, behind a new `TtsPort`) +
  an `LlmAdapter` (Anthropic via `libcurl`, Ollama local) behind a new
  `LlmPort`, wired to `core/persona`'s pure selection logic, emitting
  `persona:speak`.
- Each registered as an `Integration` via the existing Phase-1 plug-in seam
  (`Kernel::register_integration`) — this is also where we prove the "clean
  seam for future integrations" goal from the original ask: a third
  integration should be obviously drop-in by this point.

## ⬜ Phase 6 — Polish & cutover

- Re-add show sequencer / effect ambiance / theme drift if still wanted —
  these ride the scheduler + an action-dispatch registry (not yet built in
  C++; the TS `kernel/actions/` catalog has no C++ equivalent yet and isn't
  required for Phases 3–5 as scoped).
- Optional: bus-trace diagnostics (ring buffer + a `bus:trace` subscription),
  mirroring the TS `BusHistoryRecorder` if useful for debugging in practice.
- Retire `@ieom/server` (remove from the pnpm workspace / build scripts).
- Update the root `ARCHITECTURE.md` and `docs/` index to describe the C++
  kernel as the real system, not the TS one.

---

## Known gaps / deliberately deferred

- **No action-dispatch registry in C++ yet.** The TS kernel's
  `kernel/actions/{registry,builtinActions}.ts` (the catalog that lets any
  `EventAction` — widget actions, desktop-config patches, etc. — fire from an
  event, automation rule, or chat reaction) has no C++ port. Automation rules
  and chat reactions currently produce the *data* for an action
  (`AutomationRule.action` / the interpolated event JSON) but nothing
  executes it yet. This needs to land before automation/chat-reactions are
  functionally complete, likely early in Phase 5 or as a Phase 4.5.
- **No HTTP keep-alive** in the transport adapter — every HTTP response
  closes the connection. Acceptable for a handful of static assets per page
  load; revisit if it matters once the real overlay/admin builds are served.
- **Malformed WebSocket upgrade requests have crashed the server once** during
  manual testing (a broken PowerShell `ClientWebSocket` client sent a partial
  handshake). Root cause not confirmed — possibly an unhandled exception path
  in `HttpSession`/`WsSession`. Worth hardening with broader try/catch around
  the read/dispatch loop before Phase 4's real-browser testing, since browsers
  are better-behaved than that test but it's a correctness gap regardless.
