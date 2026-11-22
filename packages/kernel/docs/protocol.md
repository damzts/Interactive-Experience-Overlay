# IEOM Kernel Wire Protocol

> Ground truth: `src/protocol/envelope.{h,cpp}` (message format) and
> `src/protocol/public_signals.{h,cpp}` (the `ev:*` allowlist). The C++ kernel
> and the overlay/admin `KernelClient` (Phase 4) both implement this spec. It
> replaces the old Socket.IO contract (`@ieomlabs/shared/contracts/*`).

## Transport

- One endpoint: `GET /ws` (WebSocket, Boost.Beast). Plus a small REST surface
  for bulk/static content (`/api/health`, static overlay/admin builds under
  `/`, `/admin`, `/assets/*`, `/media/*`).
- Text frames only, UTF-8 JSON. No Socket.IO / Engine.IO framing.
- Client declares its **role** on connect via query string: `/ws?role=overlay`
  or `/ws?role=admin` (anything else defaults to `admin`).
- When `IEOM_ADMIN_TOKEN` is set, the connecting client must pass
  `&token=<admin_token>` on the `/ws` query string or the upgrade is rejected
  with HTTP 403 before the handshake completes.
- **Single overlay slot:** at most one `role=overlay` connection is
  authoritative at a time; a second is sent `sig:overlay.rejected` and closed.
  `sig:overlay.owner` broadcasts `{ connId }` (or `null`) whenever the slot
  changes.

## Envelope

Every message, both directions, is one JSON object:

```jsonc
{ "t": "<type>", "id": 42, "d": { /* payload */ } }
```

- `t` — message type (namespaced, see below). Required.
- `id` — correlation id. Present on queries (`q:*`) and their replies
  (`res`/`err`). Omitted for fire-and-forget commands and signals.
- `d` — payload object; omitted (and treated as `{}`) when empty.

## Type namespaces

| Prefix | Direction | Semantics |
|---|---|---|
| `cmd:*` | client → kernel | Fire-and-forget command. No reply. Exceptions are logged kernel-side, never surfaced to the client. |
| `q:*`   | client → kernel | Query; kernel replies with `res`/`err` carrying the same `id`. |
| `res`   | kernel → client | Successful query reply. `{ "t":"res", "id", "d" }`. |
| `err`   | kernel → client | Failed query (unknown type or handler threw). `{ "t":"err", "id?", "d":{ "message" } }`. |
| `sig:*` | kernel → client | Protocol/lifecycle signal (state/config/ownership), pushed via `WsHttpServer::send_signal`. |
| `ev:<event>` | kernel → client | Domain bus event, forwarded automatically when allowlisted. Carries a `BusFrame`. |

### BusFrame (domain signals)

`ev:*` messages carry the kernel bus envelope, preserving the TS design:

```jsonc
{ "t": "ev:chat:message", "d": { "event": "chat:message", "payload": { ... }, "seq": 123, "ts": 1731200000000, "source": "twitch" } }
```

Only events allowlisted by `protocol::is_public_signal` are forwarded —
everything else stays internal to the kernel. This is wired once, generically,
in `WsHttpServer::run()` via `bus.on_any(...)`; adding a new public event costs
zero transport code (mirrors the TS `isPublicKernelSignal` seam).

## Implemented today (Phase 3)

### Query

| Type | Reply `d` | Notes |
|---|---|---|
| `q:sync` | `{ state, config, desktop }` | Atomic hydration snapshot: current scene id, the full `AppConfig` JSON, and `RuntimeStateStore::snapshot()`. |

### Commands

| Type | `d` | Effect |
|---|---|---|
| `cmd:scene.change` | `{ state }` | `SceneManager::transition(state)`. Rejections are logged, not surfaced. |
| `cmd:panic` | — | `SceneManager::force_state("DESKTOP")`. |
| `cmd:widget.toggle` | `{ widgetId }` | Toggles open/closed in `RuntimeStateStore`; broadcasts `sig:widget.toggle`. |
| `cmd:overlay.trigger` | `{ ...payload }` | `SceneManager::trigger_overlay(payload)` → `sig:overlay.trigger`. |
| `cmd:config.patch` | `Partial<AppConfig>` | Applies the patch in memory, persists each changed section via `ConfigStore`, broadcasts `sig:config.patch`. |

### Lifecycle signals (kernel → client)

| Type | `d` | When |
|---|---|---|
| `sig:state` | `{ state, previousState }` | Translated from the core `scene:changed` bus event (composition root, `main.cpp`). |
| `sig:transition` | `{ from, to, exit, intro }` | Translated from `transition:start`. |
| `sig:overlay.trigger` | `{ ...payload }` | Translated from `overlay:trigger`. |
| `sig:widget.toggle` | `{ widgetId }` | Sent directly by the `cmd:widget.toggle` handler. |
| `sig:config.patch` | `Partial<AppConfig>` | Sent directly by the `cmd:config.patch` handler. |
| `sig:overlay.owner` | `{ connId }` | Overlay slot owner changed (transport-layer, not core). |
| `sig:overlay.rejected` | `{ reason }` | A second overlay connection was rejected. |

### Public domain events (`ev:*`)

Allowlist (`protocol::is_public_signal`): `chat:message`, `chat:connected`,
`show:step`, `persona:speak`, plus everything prefixed `twitch:` or `audio:`.
No integration emits these yet (Phase 5 — Twitch, Persona) but the forwarding
plumbing is live: the moment a manager emits one of these onto the bus, it
reaches clients with zero additional transport code.

## Not yet implemented (tracked for later phases)

- `q:` queries beyond `sync` (e.g. TTS voice listing).
- Remaining commands from the old TS catalog that still apply post-trim:
  `widget:layout:apply*`, `keybind:execute`, `persona:console`,
  `persona:summarize`, `runtime:config:reset`, `desktop:*` drag/resize/notify,
  `bus:trace:*`. Add as the corresponding core/integration exists — see
  "Adding a command" below.
- `sig:resync` (client-requested full resync after reconnect).
- HTTP keep-alive (every response currently closes the connection — fine for
  a handful of static assets per load; `/ws` carries steady-state traffic).

## Adding a signal

1. If it's a **domain event** another manager already emits on the bus: add it
   to `protocol::is_public_signal` (`public_signals.cpp`). Done — no other
   files change.
2. If it's a **bespoke lifecycle signal** (not a 1:1 bus event, or needs
   payload reshaping): subscribe in the composition root (`main.cpp`) and call
   `server.send_signal("sig:your.type", payload)`.

## Adding a command

1. Register a handler: `server.on_command("cmd:your.type", [&](const json& d) { ... });`
   in the composition root, calling into the appropriate core type.
2. If the overlay/admin sends it, add the corresponding `send()` call in the
   TS `KernelClient` (Phase 4).

No other files need to change — `WsHttpServer` dispatches by the registered
map, independent of what the handler does.
