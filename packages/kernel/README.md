# @ieom/kernel (C++)

The IEOM stream-overlay **kernel**, rewritten in modern C++ on a ports-and-adapters
(hexagonal) architecture. Replaces the Node `@ieom/server`. The React `overlay` and
`admin` remain the clients, talking to this kernel over a fresh WebSocket + JSON
protocol (see [`docs/protocol.md`](docs/protocol.md)).

> Status: **Phases 0–3 complete** (scaffold, domain core, SQLite persistence,
> transport + protocol). See [`docs/PHASES.md`](docs/PHASES.md) for what's done
> and what's left.

## Architecture

```
driving adapter (WS/HTTP)  ->  DOMAIN CORE (pure)  ->  driven ports  ->  driven adapters
  Boost.Beast                  scene / scheduler /       interfaces       SQLite (done) /
                               automation / ambiance /   (abstract)       SAPI TTS / LLM /
                               config / bus / persona                    Twitch (Phase 5)
```

- `src/core/`     — pure domain, no I/O, unit-tested.
- `src/ports/`    — abstract interfaces (the seams): `Integration`, `ConfigStore`.
- `src/adapters/` — concrete implementations: `sqlite/` (persistence), `transport/` (Boost.Beast WS+HTTP).
- `src/protocol/` — wire-message envelope + the public-signal allowlist.
- `src/main.cpp`  — composition root: wires ports→adapters, registers integrations, boots the kernel, starts the server.

## Prerequisites

Everything needed — MSVC, CMake, Ninja, and vcpkg — ships inside the Visual
Studio Build Tools install; `scripts/build.ps1` finds them via `vswhere` and
imports the MSVC developer environment automatically. You need:

- **Visual Studio Build Tools** (2022 or later) with the "Desktop development
  with C++" workload, so `VC.Tools.x86.x64` is installed.
- **PowerShell** (`pwsh` or Windows PowerShell) to run the build script.

Nothing else needs to be installed or on `PATH` — no separate CMake, Ninja, or
vcpkg install.

## Build

```powershell
# from packages/kernel
pwsh ./scripts/build.ps1                     # Debug build
pwsh ./scripts/build.ps1 -Tests              # Debug build + run unit tests (ctest)
pwsh ./scripts/build.ps1 -Config Release     # Release build
pwsh ./scripts/build.ps1 -Clean              # wipe build/ first, then build
```

The first build is slow (vcpkg compiles `spdlog`, `nlohmann-json`, `sqlite3`,
and `boost-beast`/`boost-asio` from source — Boost alone takes several
minutes). Subsequent builds reuse vcpkg's binary cache and are fast.

Output: `build/ieom_kernel.exe` (and `build/tests/ieom_tests.exe` when built
with `-Tests`).

### Dependencies

Managed by the vcpkg manifest ([`vcpkg.json`](vcpkg.json)): `spdlog`,
`nlohmann-json`, `sqlite3`, `boost-beast`, `boost-asio`, `catch2` (tests only).
Added as later phases land: `libcurl` + `ixwebsocket` (Phase 5, Twitch/LLM).

## Run

```powershell
# from packages/kernel — creates ./data/ieom.db on first run
./build/ieom_kernel.exe
```

The kernel binds `0.0.0.0:3000` by default and logs its config on startup. It
serves:

- `GET /api/health` — liveness check (`{"ok":true}`).
- `GET /ws?role=overlay|admin[&token=...]` — the live protocol endpoint (see
  [`docs/protocol.md`](docs/protocol.md)).
- Static files for the overlay/admin builds (`IEOM_OVERLAY_DIR` /
  `IEOM_ADMIN_DIR`), if those directories exist — they don't need to for the
  kernel itself to run.

Stop with `Ctrl+C` (SIGINT) — the kernel shuts down integrations in reverse
boot order and exits cleanly. There is currently no `pnpm dev` integration;
run the executable directly during development.

### Quick manual smoke test

The kernel has no browser client yet (that's Phase 4), so the fastest way to
exercise the protocol by hand is a raw WebSocket client. Node + the `ws`
package (already a dependency of `@ieom/server`) works well for this — connect
to `ws://127.0.0.1:3000/ws?role=admin`, send `{"t":"q:sync","id":1}`, and you
should get back a `res` with `{ state, config, desktop }`.

## Configuration

All settings resolve once at startup from environment variables (see
`src/core/settings.h`). Nothing else in the codebase reads the environment —
this is deliberate, to avoid the "env vars read everywhere" pattern the old TS
kernel had.

| Var | Default | Meaning |
|---|---|---|
| `IEOM_PORT` | `3000` | HTTP + WS bind port |
| `IEOM_HOST` | `0.0.0.0` | Bind address |
| `IEOM_DB_PATH` | `data/ieom.db` | SQLite file (parent dir created automatically) |
| `IEOM_ASSETS_DIR` | `assets` | Media root, served under `/media/*` |
| `IEOM_OVERLAY_DIR` / `IEOM_ADMIN_DIR` | `packages/*/dist` | Static client roots |
| `IEOM_ADMIN_TOKEN` | *(empty)* | Bearer token required on `/ws` connections; empty = permissive local mode |
| `IEOM_LOG_LEVEL` | `info` | `trace\|debug\|info\|warn\|error` |

## Testing

```powershell
pwsh ./scripts/build.ps1 -Tests
```

Runs the full Catch2 suite via `ctest`. **Only `src/core/` (the pure domain)
is unit-tested** — the transport adapter (`src/adapters/transport/`) is
verified manually/end-to-end instead (see `docs/PHASES.md` Phase 3 notes),
since it's almost entirely Boost.Beast async plumbing with little pure logic
of its own to unit-test in isolation.

## Further reading

- [`docs/protocol.md`](docs/protocol.md) — the full wire protocol spec (what's implemented vs. planned).
- [`docs/PHASES.md`](docs/PHASES.md) — phase-by-phase status and what's left before this replaces `@ieom/server`.
