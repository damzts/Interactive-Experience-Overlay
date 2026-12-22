# Pulse: design

This is the contract. If code and this file disagree, one of them is a bug: fix the design first, then
the code. Nodes and topics carry a status, `(built)` or `(later)`, which `design_drift.rs` checks
together with what each node publishes and subscribes to.

## 1. What it is

Pulse is one streamer's crew: small, optional programs that sense the audience, think, and answer through
one on-screen character, the **persona**. Everything it says and shows is public. The feel to aim for is
*the Wired* of *Serial Experiments Lain*, a living network and not a dashboard.

All parts talk over one bus, the **hub**. A **signal** is an immutable event `{n, at, topic, from, re?,
body}`: `n` is its global number, `from` is stamped by the hub, and `re` points at its cause. A **node**
is anything that joins, hears topics and says topics. It names signals, never other nodes. A **sense**
reports facts, a **mind** decides, an **agent** is a mind that calls a model, and a **face** only shows.

**Out of scope:** video, screen or camera capture, WebRTC, scene switching and transitions (OBS has them),
accounts, OAuth and cloud sync, an admin page, an installer, a database.

### Lessons that shape the design

Evidence is from the project before Pulse (tag `legacy-final`) and from the review of Pulse's first draft.

| Old mistake | Design rule |
|---|---|
| Media plane (werift/mediasoup) inside the kernel: ~66 commits, 3 architectures | The hub carries no media. Audio and video are files or URLs the face fetches, or OBS sources |
| Overlay was a controller (24 upward events); "single overlay" invariant | Faces are read-only subscribers. N faces are safe by construction |
| State had two owners (overlay desktop slice vs server runtime store) | One owner per fact, listed below |
| Trust by self-declaration (`clientType`), CORS `*`, bound to `0.0.0.0` | Closed by default, bind loopback, check `Origin`, hub-stamped `from` |
| About 90 transitions / 47 renderers / 21 widgets, 4 overlay tests | Prop kinds are added only when a stream needs them. Face is capped at 1,000 LOC |
| Docs described replaced systems; "code wins" was never enforced | Status tags plus a drift test that fails CI |
| Tests written after the bugs | Fault-injection and property tests land with the feature |
| Native-module/Electron/dual-ABI pain | One static binary, one port, no native build steps (rustls, no OpenSSL, no sqlite) |
| Infrastructure first, valued features last, then rewrite (C++ kernel) | Ship what a viewer sees first. No new architecture before the current one is used live |
| Prompt injection by construction (raw chat in system prompt) | Chat is data; any chat-derived public line is filtered in its source node |

Kept from the old design: public-signal allowlist as the only contract (now passes),
snapshot-before-incremental on reconnect (now `stage`), contract tests that boot the
real handlers, hot path never touches disk, validate-ignore-continue on bad input,
pure decision code with unit tests, status-honest docs.
Later lessons, about configuration and layout, are in `REFACTOR.md`.

### Who owns what

| Fact | Owner | Survives restart |
|---|---|---|
| Ordered log of signals | hub (in-memory ring, `LOG_CAP`) | no; the optional `recorder` node writes NDJSON |
| What is on screen (props, z, expiry) | hub stage, a pure projection of `stage.*` | no; nodes re-publish on join |
| What a node may say and hear | the node's code; `[[pass]]` in `pulse.toml` for outside programs | yes |
| What the persona is saying / queued | persona mouth | no |
| Which features run, settings, keys, host identity | `pulse.toml`, read once at start | yes (file) |
| Her idle lines | `phrasebook.toml` | yes (file) |
| Where things are on screen, and their look | `face/face.css` | yes (file) |
| The errand under way | errand-runner, in `cache/errand.json` | yes (file) |
| Twitch connection and dedupe window | twitch node | no |
| Nothing else | | |

The hub never interprets anything except `stage.*`, and it owns hub epoch, sequence
number `n`, rate budgets and TTL expiry. The face owns nothing.

## 2. Code layout

```
pulse/
  pulse.toml       what the owner decides
  phrasebook.toml  host-written lines, tagged by mood
  face/            index.html, face.css, face.js, reduce.js, kinds/*.js
  crates/
    wire/      frames, topics, bodies, stage types. serde only
    core/      every rule the hub enforces, the configuration. No I/O, no async
    link/      client SDK: join, say, hear, the `Node` trait and its `Grant`
    hub/       binary `pulse`: sockets, sessions, the face, start-up
    twitch/    sense: IRC parser and loop. Also runs as its own program
    persona/   host-gate, mouth, presenter, chat-reader, idle, voice, host-mic, host-caption
    world/     ambiance, lens
    agents/    chat-digest, responder, errand-runner. The only code that calls a model
```

1. `wire` and `core` have no async runtime and no network.
2. Built-in nodes use the same `Session` and the same `Pass` check as remote ones. There is no second path.
3. `hub` contains no product logic.

## 3. Nodes

Every node is optional. Saying something nobody hears is valid.

| Node | Role | Publishes | Subscribes | If absent | Status |
|---|---|---|---|---|---|
| `twitch` | Sense | `twitch.**` | none | no chat | (built) |
| `host-gate` | Mind | `host.cmd` | `twitch.chat`, `host.heard` | no commands | (built) |
| `chat-digest` | Agent | `digest.ready`, `digest.unavailable`, `persona.offer.digest` | `twitch.chat`, `host.cmd` | no summaries | (built) |
| `responder` | Agent | `persona.offer.reply`, `responder.unavailable` | `twitch.chat`, `host.cmd` | persona doesn't answer chat | (built) |
| `chat-reader` | Mind | `persona.offer.read` | `twitch.chat`, `host.cmd`, `persona.speak`, `persona.done` | persona doesn't read chat | (built) |
| `idle` | Mind | `persona.offer.thought` | `persona.speak`, `persona.done` | silent when quiet | (built) |
| `recorder` | Sense | none | `**` | no replay | (built) |
| `mouth` | Mind | `persona.speak`, `persona.done` | `persona.offer.*`, `host.cmd`, `persona.speak`, `cue.audio` | persona is mute | (built) |
| `presenter` | Mind | `stage.put`, `stage.remove` | `persona.speak`, `persona.done`, `cue.audio` | audio only | (built) |
| `voice` | Mind | `cue.audio`, `cue.stop` | `persona.speak`, `persona.done` | captions only | (built) |
| `ambiance` | Mind | `stage.put` | `persona.speak`, `persona.done`, `twitch.chat` (peek) | still world | (built) |
| `lens` | Mind | `stage.put` | `twitch.chat` (peek) | static world | (built) |
| `errand-runner` | Agent | `persona.offer.attention`, `errand.*`, `stage.put` | `host.cmd` | no errands | (built) |
| `doorman` | Mind | `attention.*`, `persona.offer.attention` | `errand.need`, `host.cmd` | one errand at a time | (later) |
| `chat-wall` | Mind | `stage.put`, `stage.remove`, `stage.clear` | `twitch.chat`, `host.cmd` | no wall | (built) |
| `overlay` | Face | none | `stage.**`, `cue.**` | nothing visible | (built) |
| `host-mic` | Sense | `host.heard`, `host.hearing` | none | host types instead | (built) |
| `host-caption` | Mind | `stage.put` | `host.heard`, `host.hearing` | viewers only hear the host | (built) |

### Topics

| Topic | Published by | Consumed by | Status |
|---|---|---|---|
| `twitch.chat` | twitch | host-gate, chat-digest, responder, chat-reader, chat-wall, ambiance and lens (metadata) | (built) |
| `stage.put/remove/clear` | minds | overlay | (built) |
| `host.cmd` | host-gate | chat-digest, chat-reader, errand-runner, doorman | (built) |
| `host.heard` | host-mic | host-gate, host-caption | (built) |
| `host.hearing` | host-mic | host-caption | (built) |
| `digest.ready/unavailable` | chat-digest | anyone | (built) |
| `responder.unavailable` | responder | anyone | (built) |
| `persona.offer.attention/digest/reply/read/thought` | sources | mouth | (built) |
| `persona.speak/done` | mouth only | presenter, voice, ambiance, sources | (built) |
| `cue.audio/stop` | voice | overlay, mouth, presenter | (built) |
| `errand.start/need/done/failed` | errand-runner | anyone | (built) |
| `attention.request/resolve` | doorman | anyone | (later) |
| `hub.join/leave` | hub | anyone | (later) |

Topics are `<origin>.<noun>[.<verb>]`. Node names are short kebab-case.

## 4. Hub

### 4.1 Wire protocol v1

One WebSocket at `/ws`, JSON text frames tagged `t`. Frames and bodies are additive:
unknown fields are ignored, `v` bumps only on a breaking change.

- Node to hub: `join {v, who, key?, hear[], resume?: {epoch, n}, stage?}`, `say {topic, body, re?, ref?}`.
- Hub to node: `ready {who, n, epoch, oldest, hear[], denied[]}`, `stage {n, props}`, `signal {n, at, topic, from, re?, root, depth, body}`, `ack {ref, n}`, `nope {ref?, code, why}`, `reset {n}`.

Rules that each fix a defect found in the first draft:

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

### 4.2 Causality

`re` stays pure correlation: it points to the cause. The hub validates it: unknown
or evicted `re` is `nope bad_ref`, never silently depth 0. The hub stamps `root` (the
`n` of the first cause) and `depth`. Loop control is two independent guards:

1. depth above 8 is refused (`loop`);
2. more than 64 descendants of one `root` within 10 s is refused.

A chain ends at `persona.done`. A source reacting to `done` starts a new root, so the
mouth's per-source rate limit, not the hop limit, bounds ambiance-style behaviour.
Timer-driven emits start a fresh root.

### 4.3 Stage

`Prop {id, kind, area, props, z, owner, expires_at?}`. A prop names its area and the face places it (section 9).

- `owner` is `from`, stamped by the hub. Only the owner, or a pass with `stage_admin`, may change or remove a prop. `stage.clear` clears only the sender's props unless `stage_admin`.
- `ttl_ms` in a `put` becomes `expires_at` on a monotonic clock. The hub expires props on one timer and emits `stage.remove` with `from: "hub"`. The snapshot carries `expires_at` so faces can animate exits.
- `put` merges; a `null` value unsets a key. An absent `ttl_ms` keeps the deadline and `null` clears it.
- The snapshot is an array ordered by `z`, then first-put `n`, so z-order after reconnect equals live order. A JSON object could not carry that order.
- The hub publishes `stage.clear` with `{ids}`, the props it actually removed, so a face need not know who owns what.
- Caps: 256 props, 16 KiB per prop body. Over the cap is `nope bad_body`.
- `area` is `world` (the default), `chat`, `persona`, `caption` or `board`; any other is `nope bad_body`. Only `world` props choose their place: `x`, `y`, `w`, `h` in percent. `image.src` must be a hub-relative path (`/media/...`, `/cue/...`).
- Prop vocabulary is a closed list: `text`, `caption`, `image` (built), `avatar` (built), `mote` (built, ambient decoration), `card` (built, news such as an errand), with JSON Schemas in `fixtures/schema.json` (built). Unknown `kind` is stored, shown by no face, and logged once.

### 4.4 Security

- Default is closed. A built-in node brings its pass (section 5); a program outside the hub needs a `[[pass]]` with a key. `--dev-open` exists, requires a loopback bind and prints a banner.
- The hub binds `127.0.0.1` by default. LAN access is an explicit setting.
- `/ws` upgrade rejects an `Origin` that is not the hub's own origin: a loopback `Host` whose `http://` form equals `Origin`, or an entry of `origins` in `pulse.toml`. Native nodes send no `Origin` and are allowed (they still need a key).
- Keys are compared in constant time (`subtle`). The face page fetches a `face` pass from `/face/pass` before each join: single use, 60 s, able to hear `stage.**` and `cue.**` and to say nothing. No key sits in the OBS URL, and a restarted hub needs no page reload, which a key injected into the page could not offer. Page and pass are refused to a `Host` that is not this hub.
- Lint over all passes at start-up: reserved topics (`twitch.chat`, `host.heard`, `host.hearing`, `host.cmd`, `persona.speak`, `persona.done`, `cue.audio`) may have at most one sayer, otherwise the hub refuses to start.
- Keys never reach the hub's window, which may be on stream. They are of type `Secret`, which prints as `***`, and an error in `pulse.toml` gives the line number and the reason, not the text.
- Content-Security-Policy on the face page: `default-src 'self'; connect-src 'self' ws:`.

### 4.5 Observability

`tracing` with one span per session. `pulse-link --example tail` stays a first-class
tool. A `/healthz` route returns epoch, `n`, node list and queue depths. The optional
`recorder` node writes NDJSON; `pulse --replay` feeds a file's `stage.*` into a fresh hub,
which gives deterministic reproduction of a bad stream in CI.

## 5. Configuration

1. A table in `pulse.toml` turns its feature on. There is no other switch, and defaults live in the Rust
   struct of the table.
2. A node declares its `Grant`, what it says, hears and peeks at, beside its code. The hub makes its pass
   from it, so a pass cannot fall behind the node and silence it.
3. `[[pass]]` is only for programs outside the hub and needs a key. One for a node that also runs inside
   is refused.
4. A feature that lacks something it needs stops the hub and names it.
5. The file is read once, at start. There is no live reload and no second copy of a setting.

## 6. Adding a feature

1. Add topic constants and bodies to `wire`, with a schema and a golden frame.
2. Write a `Node` with its `Grant`. Put its decisions in a pure struct and test that.
3. Add its table to `Config`, what it needs to `Config::check`, and its start to `main.rs`.
4. Add its row to section 3 and its table to `pulse.example.toml` and `README.md`.
5. A new prop `kind` is one file in `face/kinds/` and its schema.
6. To speak, send an `offer` to the mouth. Never talk to the face or to another node by name.

## 7. Persona

A persona is configuration plus five small nodes in one crate. Identity: one persona,
its id is a body field (`persona`), not part of topic names, until a second persona exists.

| Node | Says | Hears | Notes |
|---|---|---|---|
| `host-gate` | `host.cmd {cmd, args}` | `twitch.chat` | The only `host.cmd` sayer. Matches host `user_id` (or broadcaster badge) and the `!` prefix. Everyone else's chat is data |
| `chat-reader` | `persona.offer` kind `read` | `twitch.chat`, `host.cmd`, `persona.speak/done` | Reads by itself when the persona is free, newest fit line first; `!read` forces it. Filters in the source (section 7.2) |
| `mouth` | `persona.speak`, `persona.done` | `persona.offer`, `host.cmd` | Pure priority scheduler, section 7.1 |
| `idle` | `persona.offer` kind `thought` | `persona.speak`, `persona.done` | Picks a phrasebook line after a quiet gap. Seeded, and a line rests after use |
| `presenter` | `stage.put/remove` | `persona.speak` | Caption and avatar props, styled by kind and mood |

### 7.1 Mouth contract

- `persona.offer.<kind> {line_id, text, mood?}`. Sources choose a kind, never a priority. Kind is part of the topic (`persona.offer.<kind>`) so a pass can allow `attention` to one node only.
- Kinds, highest priority first: `attention`, `digest`, `reply`, `read`, `thought`.
- `persona.speak {line_id, text, kind, mood, est_ms}` is the commit. `persona.done {line_id, outcome: spoken|dropped, why?}` follows, with `re` set to the speak.
- Without `voice`, speech is captions. `done` fires after `est_ms`, computed from text length. `voice` (built) answers `speak` with `cue.audio {line_id, url, duration_ms}` read from the WAV header; the mouth paces on that real duration and the presenter keeps the caption up as long. The program is `[voice] command`, fed on stdin, with clips cached by (command, server, text). `server` is a program kept running for `command` to ask, so a neural voice does not load
  its model for each line. A dropped line sends `cue.stop`. Only the face inside OBS, or one opened with `?audio`, hears `cue.**`. The face still publishes nothing and no render-ack is needed.
- Policy, all in one pure struct: one line at a time, never cut mid-line, per-kind max age, per-kind and per-source rate limits, de-duplication, a drop filter (deny-list and max length: it drops, never rewrites), `thought` plays only in silence.
- `!say <text>` (host only) is an `attention` line from the source `host`, which skips rate limits. The avatar shows only while a line is up.
- `!shush` (host only) flushes the queue and clears the caption. `!clear` wipes the chat wall.
- The mic is `host-mic` running two programs from `[mic]`. `record` prints the path of a WAV file for each
  thing said: `listen.ps1` cuts an open mic at pauses, and has a key that closes the mic and one to hold. `record.ps1` has
  only a key to hold. `held ` before the path means a key was held to say it to her, which needs no name. `part ` means it is not finished: it becomes `host.hearing {text}`, which is only
  ever shown, and one is skipped when a newer recording waits. `server` is a program kept running for
  `transcribe` to ask: `whisper-server.ps1` keeps the model loaded, which makes captions live. `transcribe` (by default `transcribe.ps1`,
  Windows speech recognition) gets that path as its last argument and prints what was said, so another
  recognizer is a config change. `setup-whisper.ps1` installs whisper.cpp for that, pinned by hash. The
  recording is deleted once read. It publishes `host.heard {text, held}`. `host-caption` shows it to viewers above
  her caption, unless `captions = false` or it has a phrase from `deny`. `host-gate` alone acts on it.
- An open mic hears everything, so `names` lists what the host calls her, spelled as the recognizer hears it.
  Only a line that starts or ends with a name is hers, and only that reaches a model. Without `names` every
  line is hers, for a mic behind a key. A known phrase (`shush`, `clear chat`, `read chat`, `chat recap`, `say ...`) becomes that
  command; anything else becomes `host.cmd {cmd: "talk"}`, which `responder` answers without the
  name, the gap or the per-viewer wait. Her own voice in the mic is captioned as the host's, so an open mic needs headphones.
- The mouth restarts empty. It never reads state back from the stage.

### 7.2 Public-line safety

Anything derived from chat that the persona says is bounded in its source node before
the offer: length cap, URL and @-mention stripping, blocklist, per-user cooldown. The
mouth applies a final max length. Phrasebook lines are host-written and need no filter.

### 7.3 World and agents

`ambiance` and `lens` are built in `crates/world`. Both only `peek` at `twitch.chat`. `ambiance` draws
motes at a seeded pace set by a calm, busy or glitch weather, and `lens` pulses once per message.

`chat-digest` and `responder` are built in `crates/agents`, the only code that calls a model. They use
the official `anthropic` crate with the key from `[claude]`, and with no key nothing is sent. Chat is filtered on
the way in, sent without names as a JSON array inside `<chat>` tags, and the answer passes the same
filter before it is published or offered. A call is made only if its worst case fits under
`max_usd`, counted from the start of the hub, and there are no retries.

`responder` calls only for a message naming the persona, at most one per `gap_seconds` and one per
viewer per `viewer_gap_seconds`. It has its own `max_usd`, publishes `responder.unavailable` when a
call fails or the cap is reached, and is off in the example file.

### 7.4 Errands

An errand is a job for one of the host's own agents, which run in Anthropic's cloud (Managed Agents). It
works on a clone of one GitHub repository and opens a pull request or an issue. It sees nothing of the
host's computer. **Ene is not an agent here.** She is the go-between: she passes on the job, the agent's
questions and the result.

**Agents** are tables, `[errand.agents.<name>]`. The name is what the host says. `description` decides which
errands it gets, `instructions` say how it works, and `skills` are folders with a `SKILL.md`, uploaded when
they are first needed and again when they change, or Anthropic's own `pdf`, `docx`, `xlsx` and `pptx`. `opens`
is what it may open on GitHub. `model`, `effort` and `max_usd` override those of `[errand]`.

1. `!errand <goal>` or saying "errand ..." produces `host.cmd`; only the host can. "errand coder, ..." names
   the agent. Otherwise Haiku chooses one by its description, which sends it the goal and costs well under a cent.
   If none fits, Ene asks who should do it.
2. `errand-runner` prints the goal, the agent, its limit and a four-digit code in its log, which is not on
   stream. No errand starts until the host repeats the code (`!confirm`), within five minutes and three tries.
3. It publishes `errand.start {id}`. When the agent needs a decision it publishes `errand.need {id}`, and Ene
   says the question. The full question is in the log. `!answer <text>` replies.
4. It ends with `errand.done {id}` or `errand.failed {id}`, and Ene says the result. `!cancel` stops it.

**On stream.** A `card` in the `board` area shows the agent, the goal, then the question or the result, and which
pull request it opened. The result stays for `show_seconds`. The agent writes a separate sentence for viewers with
each question and report. Only that sentence reaches the stage, without links, cut to length, and not at all if
it has a phrase from `deny`. The rest stays in the log. `on_stream = false` keeps goal, questions and results off
the stream.

**Cost.** The platform stops a session at the agent's `max_usd`, a request at most past it. An errand gets
less if less is left of `max_usd_per_day`, which counts the last 24 hours and survives a restart. A cost that
cannot be read counts as the whole limit.

**Limits.** One errand runs at a time, so no doorman is needed to queue requests. No web access, only package
registries and GitHub, and on GitHub only pushing and what `opens` allows. It is not given the tools that read
issues, which strangers can write. Keeping it off the main branches is the job of branch protection on GitHub;
the instructions alone do not enforce it, and the same goes for an agent told only to report. Skills in the
repository's own `.claude/skills` are loaded by the platform too, so whoever can commit there can instruct agents.

## 8. Twitch

- Sense only. Publishes `twitch.chat {id, login, user_id, display, badges[], text, at}`. Never publishes a command.
- Pure IRC line parser with property tests; a thin loop on top. `rustls`, not `native-tls`.
- Reconnects the Twitch side and the hub side independently, with backoff. It reads downstream frames (acks, `nope`, pings) so the socket stays healthy.
- Confirms `JOIN`, handles `RECONNECT`, dedupes by message `id`, caps text length, drops control characters.
- Identity is `user_id` and the `broadcaster` badge, never the login alone.
- Anonymous read-only connection first; an OAuth token only when sending is needed (later).

## 9. Overlay

A static page served by the hub and loaded in OBS as a Browser Source. It draws the stage and publishes
nothing, so any number may run.

- **The face alone owns places.** A prop names an area, and `face.css` says where it is: `world` (all of the
  stage, at the back), `chat` (a column, newest last), `persona`, `caption`, `board` (errands, top right).
- Sizes are in `--u`, one hundredth of the canvas height, so every canvas shows the same picture.
- `/?area=chat` shows one area over the whole page, so OBS can place each as its own source. At 1080p the
  areas are 1075x713 (`chat`), 461x626 (`persona`), 1267x194 (`caption`) and 614x389 (`board`).
- Only a page in OBS that shows `persona`, or one opened with `?audio`, plays sound.
- ES modules, no bundler, no framework, at most 1,000 lines (tested). `reduce(state, frame)` is pure.
- One file per prop kind. A painter that throws loses its own prop, not the others.
- On `reset` or a new epoch it rebuilds from the snapshot, keyed by id, with no flicker.
- Read from disk in debug builds and embedded in release. A page reloads itself when the hub serves new code.
- In OBS on Windows, transparency works. Refresh, DevTools and audio autoplay are not yet checked.

## 10. Quality rules

- Every protocol rule has a fault-injection test: flood, oversize frame, stale and overflowing resume, slow reader, duplicate `who`, join timeout, bad `re`.
- Property tests (`proptest`) for topic matching (`matches` implies `covers`), stage invariants, mouth scheduling.
- Golden frames in `fixtures/frames.json`; the Rust wire tests and the face's reducer consume the same file.
- A drift test parses the node/topic tables and fails when a `(built)` item has no code or a topic constant has no doc.
- CI from day one: `cargo fmt --check`, `clippy -D warnings`, `cargo test`, `node --test`, face LOC cap.
- Small commits, one behaviour each, no mass regex edits, no `slop`/`savepoint` messages on main. Docs and code land in the same commit.

## 11. Risks

| Risk | Design answer |
|---|---|
| Prompt injection through chat | Chat is data. Only `host-gate` makes commands, from the host's verified identity. Chat-derived public lines are filtered in their source node |
| Persona says something unsafe on stream | Source-side filter plus a mouth drop filter |
| Errand detail leaks on stream | The spoken line is generic; details stay in the session |
| Host account impersonation | Identity is the Twitch `user_id` or broadcaster badge, never the login alone |
| Cost runaway | Per-node spend caps and a throttled signal |
| Speech overlap and backlog | The mouth is the single owner: one line at a time, priority by kind, max age, cooldowns |
| Latency (chat to speech) | Captions appear before audio; the digest is bounded by its window |

## 12. Decided

1. One shared view: no private audio, no host console.
2. One persona. Its id is in the body, not the topic.
3. The hub carries no media, never calls a model, and owns stage expiry.
4. The host is known by Twitch `user_id` or broadcaster badge, never by login.
5. Viewers act only through chat. Everything the persona says passes through the mouth.
6. Speech runs on the owner's PC. Errands run only in Anthropic's cloud, behind a code the host repeats.
7. Nothing is kept except recordings the owner turns on, voice clips, and the errand under way.
