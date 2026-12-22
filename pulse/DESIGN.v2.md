# Pulse v2: foundation design

Status: proposal. Nothing here is built unless tagged `(built)`. Every section that
describes behaviour carries a status tag: `(built)`, `(planned M#)`, or `(later)`.
The scaffold in `pulse/crates` is the starting point; `DESIGN.md` is the long-range
vision and stays untouched. This file is the contract for the first build.

## 1. Scope

**Foundation (this document):** four deliverables that must be solid before anything else.

| Deliverable | What it is | Where |
|---|---|---|
| **hub** | the bus: ordered log, passes, stage, rate/lag policy, static face hosting | `crates/hub` + `crates/core` |
| **twitch** | the only sense: chat in, normalized facts out | `crates/twitch` |
| **persona** | the only mind in v1: host gate, mouth, presenter, phrasebook | `crates/persona` |
| **overlay** | the only face: a dumb projection of the stage in OBS | `face/` |

**Out (decided, do not reopen before M4 is used live):** video/screen/camera/WebRTC,
accounts/OAuth/cloud, admin SPA, auto-updater/installer, database, TTS, STT,
LLM calls, lens/ambiance. Each of these is a *feature*, hooked in later through the
seam in section 6. None may require a hub or wire change except by adding a topic constant.

## 2. Lessons that shape the design

Evidence is from the project before Pulse (tag `legacy-final`) and from the review of the first Pulse scaffold.

| Old mistake | Design rule |
|---|---|
| Media plane (werift/mediasoup) inside the kernel: ~66 commits, 3 architectures | The hub carries no media. Audio and video are files or URLs the face fetches, or OBS sources |
| Overlay was a controller (24 upward events); "single overlay" invariant | Faces are read-only subscribers. N faces are safe by construction |
| State had two owners (overlay desktop slice vs server runtime store) | One owner per fact, listed in section 3. A test asserts the list |
| Trust by self-declaration (`clientType`), CORS `*`, bound to `0.0.0.0` | Closed by default, bind loopback, check `Origin`, hub-stamped `from` |
| 90 transitions / 47 renderers / 21 widgets, 4 overlay tests | Prop kinds are added only when a stream needs them. Face is capped at 1,000 LOC |
| Docs described replaced systems; "code wins" was never enforced | Status tags plus a drift test that fails CI |
| Tests written after the bugs | Fault-injection and property tests land with the feature |
| Native-module/Electron/dual-ABI pain | One static binary, one port, no native build steps (rustls, no OpenSSL, no sqlite) |
| Infrastructure first, valued features last, then rewrite (C++ kernel) | M1 puts chat on a real stream. No new architecture before M3 is used live |
| Prompt injection by construction (raw chat in system prompt) | Chat is data; any chat-derived public line is filtered in its source node |

Kept from the old design: public-signal allowlist as the only contract (now passes),
snapshot-before-incremental on reconnect (now `stage`), contract tests that boot the
real handlers, hot path never touches disk, validate-ignore-continue on bad input,
pure decision code with unit tests, status-honest docs.

## 3. State ownership

| Fact | Owner | Survives restart |
|---|---|---|
| Ordered log of signals | hub (in-memory ring, `LOG_CAP`) | no; the optional `recorder` node writes NDJSON |
| What is on screen (props, z, expiry) | hub stage, a pure projection of `stage.*` | no; nodes re-publish on join |
| Who may say/hear what | `pulse.toml` passes, loaded once | yes (file) |
| What the persona is saying / queued | persona mouth | no |
| Phrasebook, persona prompt, host identity | `pulse.toml` + `phrasebook.toml` | yes (file) |
| Twitch connection and dedupe window | twitch node | no |
| Nothing else | | |

The hub never interprets anything except `stage.*`, and it owns hub epoch, sequence
number `n`, rate budgets and TTL expiry. The face owns nothing.

## 4. Process and crate layout

```
pulse/
  pulse.toml                 passes, host identity, paths, limits (one file)
  phrasebook.toml            host-written persona lines, tagged by mood
  face/                      index.html, face.js, reduce.js, kinds/*.js, face.test.mjs
  crates/
    wire/      frames, Signal, topic grammar, stage prop types, error codes,
               JSON Schema export (schemars). serde only. No tokio, no I/O.
    core/      I/O-free, sync: Log, Stage, Passes, Session, CausalBudget, RateLimit.
               Everything with a rule lives here and is property-tested.
    hub/       binary `pulse`: axum 0.8 gate, per-session queues, /ws, static face,
               /media. Thin shell over core. Runs in-process nodes.
    link/      client SDK: join, reconnect+backoff, epoch-checked resume, typed
               say/hear, `Node` trait runner. WebSocket and in-process (mpsc)
               transports are one `Link` type, and the hub serves both with one frame loop.
    twitch/    sense: pure IRC parser + loop, built on link.
    persona/   host-gate, mouth (pure scheduler), presenter, chat-reader, phrasebook.
```

Rules:

1. `wire` and `core` have no async runtime and no network. This is where bugs are caught cheaply.
2. In-process nodes use the same `Session` and the same `Pass` check as WebSocket nodes. There is no second enforcement path (the scaffold's `Mind::says()` goes away).
3. `hub` contains no product logic. Persona logic never lives in `hub`.
4. At most six workspace members until M4. A new crate needs a milestone that uses it.
5. Default run: `pulse` starts the hub and the nodes named in `pulse.toml` in-process. Any node can instead run as its own process over WebSocket; the code is the same.

## 5. Hub (built)

### 5.1 Wire protocol v1

One WebSocket at `/ws`, JSON text frames tagged `t`. Frames and bodies are additive:
unknown fields are ignored, `v` bumps only on a breaking change.

- Node to hub: `join {v, who, key?, hear[], resume?: {epoch, n}, stage?}`, `say {topic, body, re?, ref?}`.
- Hub to node: `ready {who, n, epoch, oldest, hear[], denied[]}`, `stage {n, props}`, `signal {n, at, topic, from, re?, root, depth, body}`, `ack {ref, n}`, `nope {ref?, code, why}`, `reset {n}`.

Changes from the scaffold, each fixing a verified defect:

| Rule | Fixes |
|---|---|
| `epoch` is a random id per hub boot. Resume with a different epoch or `n > hub.n` returns `reset` plus a stage snapshot, never silent empty replay | resume after hub restart was silently wrong |
| Resume arithmetic uses `checked_add`; no `unwrap()` on a lock (`parking_lot`) | `u64::MAX` panicked while holding a poisoned mutex |
| A pass may `peek` at topics: the node gets `from`, `topic`, `n` and `at`, and `body` is `null`, live and on resume. It grants no snapshot | a lens that could read chat could leak it |
| `ready` reports effective `hear` and `denied` patterns | denied subscriptions were dropped silently |
| `stage:true` requires the pass to hear `stage.**` | snapshot bypassed the pass |
| Replay is filtered by pass and never includes `cue.*`; if a snapshot is sent, only `stage.*` replay is suppressed | replay over a snapshot resurrected props; `cue.*` live-only was prose only |
| Limits: max frame 64 KiB, max prop body 16 KiB, join timeout 5 s, ping/pong with write timeout, one live connection per `who` (`who#instance` allowed for extra faces) | 64 MiB default frame, hung joins, duplicate identities |
| Per-connection bounded queue of pre-serialised `Arc<str>`; the hub filters by pass and subscription before enqueue. No shared broadcast ring | a node was dropped for unrelated chat bursts; each receiver cloned and re-serialised |
| Lag policy by role in the pass: `face` conflates (drop queue, send fresh snapshot), `node` gets `nope lagged` and rejoins with `resume`. In-process nodes obey the same policy | in-process lag only warned |
| Per-node publish token bucket from the pass (`rate = "20/s"`); the publisher is throttled, not the victim | noisy publisher was never limited |

### 5.2 Causality

`re` stays pure correlation: it points to the cause. The hub validates it: unknown
or evicted `re` is `nope bad_ref`, never silently depth 0. The hub stamps `root` (the
`n` of the first cause) and `depth`. Loop control is two independent guards:

1. depth above 8 is refused (`loop`);
2. more than 64 descendants of one `root` within 10 s is refused.

A chain ends at `persona.done`. A source reacting to `done` starts a new root, so the
mouth's per-source rate limit, not the hop limit, bounds ambiance-style behaviour.
Timer-driven emits start a fresh root.

### 5.3 Stage

`Prop {id, kind, props, z, owner, expires_at?}`.

- `owner` is `from`, stamped by the hub. Only the owner, or a pass with `stage_admin`, may change or remove a prop. `stage.clear` clears only the sender's props unless `stage_admin`.
- `ttl_ms` in a `put` becomes `expires_at` on a monotonic clock. The hub expires props on one timer and emits `stage.remove` with `from: "hub"`. There is no reaper node. The snapshot carries `expires_at` so faces can animate exits.
- `put` merges; a `null` value unsets a key. An absent `ttl_ms` keeps the deadline and `null` clears it.
- The snapshot is an array ordered by `z`, then first-put `n`, so z-order after reconnect equals live order. A JSON object could not carry that order.
- The hub publishes `stage.clear` with `{ids}`, the props it actually removed, so a face need not know who owns what.
- Caps: 256 props, 16 KiB per prop body. Over the cap is `nope bad_body`.
- Units are fixed: `x`, `y`, `w`, `h` are percent of the stage in both axes. `image.src` must be a hub-relative path (`/media/...`, `/cue/...`).
- Prop vocabulary is a closed list: `text`, `caption`, `image` (built), `avatar` (built), `mote` (built, ambient decoration on layer -1), with JSON Schemas in `fixtures/schema.json` (built). Unknown `kind` is stored, shown by no face, and logged once.

### 5.4 Security

- Default is closed. `pulse.toml` must define passes. `--dev-open` exists, requires a loopback bind and prints a banner.
- The hub binds `127.0.0.1` by default. LAN access is an explicit setting.
- `/ws` upgrade rejects an `Origin` that is not the hub's own origin: a loopback `Host` whose `http://` form equals `Origin`, or an entry of `origins` in `pulse.toml`. Native nodes send no `Origin` and are allowed (they still need a key).
- Keys are compared in constant time (`subtle`). The face page fetches a `face` pass from `/face/pass` before each join: single use, 60 s, able to hear `stage.**` and `cue.**` and to say nothing. No key sits in the OBS URL, and a restarted hub needs no page reload, which a key injected into the page could not offer. Page and pass are refused to a `Host` that is not this hub.
- Pass-file lint at start-up: reserved topics (`twitch.chat`, `host.heard`, `host.cmd`, `persona.speak`, `persona.done`) may have at most one sayer, otherwise the hub refuses to start.
- Content-Security-Policy on the face page: `default-src 'self'; connect-src 'self' ws:`.

### 5.5 Observability

`tracing` with one span per session. `pulse-link --example tail` stays a first-class
tool. A `/healthz` route returns epoch, `n`, node list and queue depths. The optional
`recorder` node writes NDJSON; `pulse --replay` feeds a file's `stage.*` into a fresh hub,
which gives deterministic reproduction of a bad stream in CI.

## 6. Extension seam: how features hook in

A feature is a **node**: a program that joins with a pass, hears topics and says topics.
Adding one never touches `hub`, `core`, or an existing node.

Recipe (this is the review checklist for every future feature):

1. Add topic constants and body types to `wire`, with a JSON Schema and a golden frame test.
2. Add a node under `crates/<name>` (or a module in `persona`) built on `link::Node`.
   Put its decision logic in a pure struct with no I/O; unit-test that.
3. Add its pass to `pulse.toml` (and the pass lint passes).
4. Add a status-tagged row to the node table in `DESIGN.md`; the drift test checks it.
5. If it needs a new prop `kind`, add one file in `face/kinds/` and its schema. Nothing else on the face changes.
6. A feature that wants to say something aloud does so by sending an `offer` to the mouth. It never talks to the face or to other nodes by name.

Planned hooks, none built in the foundation: `voice` (local TTS as a subprocess, returns a
clip URL and its exact duration), `digest` and `responder` (model calls with spend caps and
source-side filters), `ambiance`, `lens` (metadata-only subscription, first consumer),
`recorder`, `host-mic`, `errand-runner` (built, `DESIGN.md` section 5: confirmation code in the hub's log, cloud sandbox).

`ambiance` and `lens` are built in `crates/world`. Both only `peek` at `twitch.chat`. `ambiance` draws
motes at a seeded pace set by a calm, busy or glitch weather, and `lens` pulses once per message.

`chat-digest` and `responder` are built in `crates/agents`, the only code that calls a model. They use
the official `anthropic` crate with the key from `[claude]`, and with no key nothing is sent. Chat is filtered on
the way in, sent without names as a JSON array inside `<chat>` tags, and the answer passes the same
filter before it is published or offered. A call is made only if its worst case fits under
`max_usd`, counted from the start of the hub, and there are no retries.

`responder` calls only for a message naming the persona, at most one per `gap_seconds` and one per
viewer per `viewer_gap_seconds`. It has its own `max_usd`, publishes `responder.unavailable` when a
call fails or the cap is reached, and is not in the example `nodes`.

## 7. Twitch node (built)

- Sense only. Publishes `twitch.chat {id, login, user_id, display, badges[], text, at}`. Never publishes a command.
- Pure IRC line parser with property tests; a thin loop on top. `rustls`, not `native-tls`.
- Reconnects the Twitch side and the hub side independently, with backoff. It reads downstream frames (acks, `nope`, pings) so the socket stays healthy.
- Confirms `JOIN`, handles `RECONNECT`, dedupes by message `id`, caps text length, drops control characters.
- Identity is `user_id` and the `broadcaster` badge, never the login alone.
- Anonymous read-only connection first; an OAuth token only when sending is needed (later).

## 8. Persona (built)

A persona is configuration plus five small nodes in one crate. Identity: one persona,
its id is a body field (`persona`), not part of topic names, until a second persona exists.

| Node | Says | Hears | Notes |
|---|---|---|---|
| `host-gate` | `host.cmd {cmd, args}` | `twitch.chat` | The only `host.cmd` sayer. Matches host `user_id` (or broadcaster badge) and the `!` prefix. Everyone else's chat is data |
| `chat-reader` | `persona.offer` kind `read` | `twitch.chat`, `host.cmd`, `persona.speak/done` | Reads by itself when the persona is free, newest fit line first; `!read` forces it. Filters in the source (section 8.2) |
| `mouth` | `persona.speak`, `persona.done` | `persona.offer`, `host.cmd` | Pure priority scheduler, section 8.1 |
| `idle` | `persona.offer` kind `thought` | `persona.speak`, `persona.done` | Picks a phrasebook line after a quiet gap. Seeded, and a line rests after use |
| `presenter` | `stage.put/remove` | `persona.speak` | Caption and avatar props, styled by kind and mood |

### 8.1 Mouth contract

- `persona.offer.<kind> {line_id, text, mood?}`. Sources choose a kind, never a priority. Kind is part of the topic (`persona.offer.<kind>`) so a pass can allow `attention` to one node only.
- Kinds, highest priority first: `attention`, `digest`, `reply`, `read`, `thought`.
- `persona.speak {line_id, text, kind, mood, est_ms}` is the commit. `persona.done {line_id, outcome: spoken|dropped, why?}` follows, with `re` set to the speak.
- Without `voice`, speech is captions. `done` fires after `est_ms`, computed from text length. `voice` (built) answers `speak` with `cue.audio {line_id, url, duration_ms}` read from the WAV header; the mouth paces on that real duration and the presenter keeps the caption up as long. The program is `[voice] command`, fed on stdin, with clips cached by (command, text). A dropped line sends `cue.stop`. Only the face inside OBS, or one opened with `?audio`, hears `cue.**`. The face still publishes nothing and no render-ack is needed.
- Policy, all in one pure struct: one line at a time, never cut mid-line, per-kind max age, per-kind and per-source rate limits, de-duplication, a drop filter (deny-list and max length: it drops, never rewrites), `thought` plays only in silence.
- `!say <text>` (host only) is an `attention` line from the source `host`, which skips rate limits. The avatar shows only while a line is up.
- `!shush` (host only) flushes the queue and clears the caption. `!clear` wipes the chat wall.
- The mic is `host-mic` running two programs from `[mic]`. `record` (by default `record.ps1`) records
  while a key is held and prints the path of a WAV file. `transcribe` (by default `transcribe.ps1`,
  Windows speech recognition) gets that path as its last argument and prints what was said, so another
  recognizer is a config change. `setup-whisper.ps1` installs whisper.cpp for that, pinned by hash. The
  recording is deleted once read. It publishes `host.heard {text}`, and `host-gate` alone reads
  it. A known phrase (`shush`, `clear chat`, `read chat`, `chat recap`, `say ...`) becomes that
  command; anything else becomes `host.cmd {cmd: "talk"}`, which `responder` answers without the
  name, the gap or the per-viewer wait. The key is the only guard against her own voice.
- The mouth restarts empty. It never reads state back from the stage.

### 8.2 Public-line safety

Anything derived from chat that the persona says is bounded in its source node before
the offer: length cap, URL and @-mention stripping, blocklist, per-user cooldown. The
mouth applies a final max length. Phrasebook lines are host-written and need no filter.

## 9. Overlay (built, OBS spike pending, see `docs/CHECKS.md`)

A static page served by the hub and loaded as an OBS Browser Source. It is a projection:
`stage` snapshot plus `stage.put/remove/clear` become DOM; later `cue.audio` becomes
an `<audio>` element. It owns no state worth keeping and publishes nothing (no
`viewer.click`). It may later send `face.hello` for diagnostics only.

- Zero toolchain: ES modules, no bundler, no framework. Budget 1,000 LOC, checked in CI.
- `reduce(state, frame) -> state` is pure and tested with `node --test`. DOM code only renders `state`.
- One file per prop kind in `kinds/`; adding a kind never edits the reducer.
- Reconnect: on `reset` or epoch change, rebuild from the snapshot with a keyed diff (no wipe and redraw, so no flicker).
- Motion with CSS and the Web Animations API. A canvas layer is allowed only when a feature needs it.
- Types: JSON Schema generated from `wire`, checked with `// @ts-check` and JSDoc. Not WASM.
- Served from disk in dev (edit, refresh); embedded with `rust-embed` in release.
- Rejected for now: Rust to WASM, native window capture, NDI/Spout, Godot, Tauri. A native face remains possible later as another subscriber behind the same contract.
- Verify OBS alpha, audio, and autoplay behaviour on the target OS in a one-hour spike during M1 before relying on them.
  Result so far (Windows): alpha works, confirmed by the owner. Refresh, DevTools and audio autoplay are not yet checked.

## 10. Quality rules (apply to every milestone)

- Every protocol rule has a fault-injection test: flood, oversize frame, stale and overflowing resume, slow reader, duplicate `who`, join timeout, bad `re`.
- Property tests (`proptest`) for topic matching (`matches` implies `covers`), stage invariants, mouth scheduling.
- Golden frames in `fixtures/frames.json`; the Rust wire tests and the face's reducer consume the same file.
- A drift test parses the node/topic tables and fails when a `(built)` item has no code or a topic constant has no doc.
- CI from day one: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `node --test`, face LOC cap.
- Small commits, one behaviour each, no mass regex edits, no `slop`/`savepoint` messages on main. Docs and code land in the same commit.

## 11. Open decisions (defaults are used unless the owner changes them)

1. Target OS for the streaming PC. Default: Windows streamer, Linux dev; rustls and no native deps.
2. Voice commands from a mic: default is allow-list `!shush`, `!clear` only.
3. Errands: decided. They run in Anthropic's cloud, behind a code the host repeats (M9).
4. Persistence: default is none; the NDJSON recorder is the only durable artifact.
5. Node supervision: default is none in the hub; `pulse.toml` lists in-process nodes, `xtask up` starts external ones.
