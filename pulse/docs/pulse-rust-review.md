# Pulse review: how close the migration got

Reviewed on 2026-12-21 at `0fd521a`. Pulse is a persona-driven interaction loop between a host, a live audience, and
background AI. This part scores the code against the review that was written before the migration. That review follows
unchanged except for its title, and the ids below (P1, T5, W4) are its ids.

## Verdict

**The engine is close to done. The loop is not proven.** Of the 32 findings about the first draft, 25 are solved, 6 are
partly solved, and 1 was not followed. The one that was not followed matters most: every milestone was to be used on a
real stream before the next one started. M1 to M8 were all built on 2026-12-21, and the two-hour stream check was never ticked.

Evidence: 144 Rust tests and 10 face tests pass on Windows. The code was read for each row below. The Pulse
workflow has never passed on GitHub: 23 runs, 23 failures. The old handoff notes put that down to a billing lock.

## The loop, edge by edge

| Edge | State | What is missing |
|---|---|---|
| Host to persona | Works in tests, typed and spoken | Real speech during a game |
| Audience to persona | Works in tests. She reads chat, and answers whoever names her | She answers one message with no memory of the last, so nobody can hold a conversation (`responder.rs`) |
| Persona to audience | Works in tests: one line at a time, with caption, picture, and voice | Replies and recaps always use the default mood, so her picture never reacts to what was said (`responder.rs:175`, `chat_digest.rs:118`) |
| Audience to host, through AI | Half built. The recap is spoken | The model also lists the questions that chat still has open. They are published in `digest.ready`, and no node hears that topic |
| Host to background AI | Built, with a code, a cost limit, and a card | It has never run against the real service |

**The persona is the weakest part of a persona-driven design.** Her name and character have no owner. They are in
`[responder] name`, in `[mic] names`, and in two prompts compiled into `responder.rs`. Changing who she is needs a
rebuild. This is the old mistake W4, a fact with several owners.

## Findings about the first draft

| Id | Result | Evidence |
|---|---|---|
| P1 resume after a restart | Solved | `epoch` check in `bus.rs:222`, test `resume_from_the_future_or_the_maximum_resets` |
| P2 gaps are not signalled | Partly | The hub sends `reset`, but `node::run` ignores it and `pulse-link` never resumes |
| P3 `re` is not checked | Solved | `log.rs:77` refuses an unknown cause |
| P4 no limits | Solved | Frame, join, ping, idle, and write limits in `bus.rs:58`, tested in `faults.rs` |
| P5 two sessions with one name | Solved | `bus.rs:210` |
| T1 open by default | Solved | No config and no flag is refused, test in `startup.rs` |
| T2 no `Origin` check | Solved | `gate.rs:32`, plus a `Host` check against DNS rebinding |
| T3 provenance is implicit | Solved | `lint.rs` allows one sayer for each of 7 reserved topics |
| T4 built-in nodes skip passes | Solved | `host.rs` joins them through the same session |
| T5 the mic is a command path | Partly | See "Decisions that changed" |
| T6 keys in the address | Solved | A single-use face pass, and a constant-time compare |
| T7 remote images | Solved | `hub_path` in `stage.rs:55` |
| H1, H2, H3 hop limit | Solved | Depth, 64 descendants in 10 s, and a rate for each node. Sources react from a timer, so they start a new cause |
| B1 one shared ring | Solved | A queue for each connection, filtered first |
| B2 a slow socket blocks reads | Partly | Still one loop in `session.rs:67`. A stuck write now ends the session after 5 s |
| B3 lag differs by path | Partly | The rule is now the same, but a built-in node never comes back. See "What to fix" |
| B4 a raid floods the faces | Solved | 8 lines, 256 props, and a fresh snapshot for a slow face. Not tried with a real raid |
| S1, S2, S3 stage ownership | Solved | Owner, deadline, and `null` in `stage.rs` |
| M1 when a line ends | Solved | The mouth paces on the length in the WAV header |
| M2 doubled audio | Partly | The page decides, not the hub. Two OBS sources that both show `persona` both play |
| M3 sources choose priority | Solved | The kind is in the topic, and the `Grant` limits it |
| M4 no last guard | Solved | `clean` in the source and `deny` in the mouth. `deny` is empty until the owner fills it |
| M5 no route for audio | Solved | `/cue/` in `gate.rs:101` |
| Design and code disagree | Partly | `design_drift.rs` checks the two tables. The prose had drifted again and is now cut to what the code cannot say |
| Twitch never reconnects | Solved | `reconnect.rs` drops either side |
| Twitch ignores refusals | Solved | `twitch/src/lib.rs:206` logs them |
| The page's `resume` is dead code | Solved | Removed. A face always takes a snapshot |
| Scope before the first stream | Not followed | Everything on the list was built first |

## Old mistakes

| Rule from the old project | Kept? |
|---|---|
| No video, capture, or scenes (W1) | Yes |
| The face publishes nothing and stays small (W2, W3) | Yes. It has 326 lines, and a test stops it at 1,000 |
| One owner for each fact (W4) | Except for the persona's name and character |
| No self-declared identity (W5) | Yes |
| Every invariant has a check that fails (W6) | Partly. The tests run only when someone runs them. "The hub has no product logic" had no test and was false: `chat-wall` lives there |
| Chat never goes in a system prompt (W7) | Yes. It is a JSON string in the user message, without names |
| No native modules (W8) | Yes. Speech engines are separate programs |
| One topic for each commit (W9) | Yes, since the first two commits |
| No rewrite before real streams (W10) | Open. This is the rule to protect now |

## Decisions that changed

- **The mic can do more than the review allowed.** Amendment 12 limited speech to `!hush` and `!digest`. The owner wanted
  the mic to be an input like chat, so it can now do everything typed chat can, errands and their code included. An open
  mic needs her name, and an errand needs a code that is only in the hub's window. What remains is that any voice the mic
  picks up, such as a donation read aloud, can say "Ene, say ..." and she will.
- **Prop ids have no prefix.** The hub stamps an owner on each prop, which needs no convention.
- **`stage.clear` is open to all nodes.** It removes only the sender's props.
- **There is no `crew.toml`.** A table in `pulse.toml` turns a feature on, and each node carries its own pass.
- **Errands were built.** The review dropped them from the first version, because chat could have led to running code. They
  run in Anthropic's cloud and wait for the host's code.

The owner's open questions are settled by the code. The old project is frozen at `legacy-final`. The face plays the audio.
The hub owns expiry. No node needs Python. The mouth has a filter. Errands are part of Pulse.

## What to fix, in order

1. **Run one two-hour stream with only `[twitch]` and `[chat]`, then with `[persona]`.** Everything else rests on this.
2. **Bring built-in nodes back.** A test with one slow node and one that panics showed both leave the hub and neither
   return in 28 s. If it happens to the mouth, Ene is silent until the hub restarts, and nothing on screen says why. The
   queue holds 1,024 signals, so lag is unlikely. A panic needs only one bug.
3. **Give the persona one home.** Put her name and character under `[persona]`, and let the responder and the mic read it.
4. **Let her remember the last few turns,** and let a reply choose its mood. Both are needed for a loop rather than single
   answers.
5. **Show the open questions to the host, or stop asking the model for them.**
6. **Make the spend cap survive a restart.** `[digest]` and `[responder]` count from the start of the hub. Errands already
   keep a 24-hour count that could be shared.
7. **Get CI running,** or run the same checks from a Git hook. Linux has never been tested.

## Only a stream or OBS can check

- The overlay recovers from a hub restart and from an OBS refresh, without a stuck prop.
- Audio plays in the Browser Source, once, and reaches the recording.
- The game runs as smoothly with the natural voice and live captions on.
- F9 and F10 work while the game has the focus, and game noise makes no captions.
- Motes and pulses do not get in the way.
- A recap, a reply, and an errand work with the real key.

---

# The review before the migration

Evidence base: `pulse/DESIGN.md` (working copy, 235 lines, **uncommitted**; the committed
`db9c1ba` version is 422 lines), `pulse/crates/{wire,hub,link,twitch}` (≈1.3k LOC),
`packages/*`, `ARCHITECTURE.md`, `docs/*`, `git log` (374 commits). The scaffold was built and
tested with `cargo test --locked --offline` (separate target dir): 13 tests, all pass
(wire 3, hub unit 2, `hub/tests/loop.rs` 5, twitch 3).

---

## 1. Review of `pulse/DESIGN.md` and the Rust scaffold

### 1.1 What it gets right (keep)

| # | Decision | Evidence |
|---|---|---|
| R1 | One bus, global order `n`, hub-stamped `from`, causal `re` | `hub.rs:58-79` is the only write path; `gate.rs:98` uses the joined `who`, never a frame field |
| R2 | Stage = projection of `stage.put/remove/clear`, snapshot on join | `stage.rs:23-40`; `attach()` subscribes **while holding the lock** (`hub.rs:84-85`), so there is no gap or duplicate between snapshot/replay and the live feed. Tested in `late_face_gets_stage_without_replaying_removed_props` |
| R3 | Capability passes, hear = request ∩ pass | `gate.rs:60`, `topic::covers` (`topic.rs:30`) with tests |
| R4 | Facts vs intents vs faces | Directly fixes old overlay acting as a controller (§2.2 W3) |
| R5 | One mouth = priority scheduler in front of one output | Replaces old `persona.ts` global cooldown + `llmBusy` flag (`persona.ts:112,120`), which had no arbitration between kinds |
| R6 | "Absence is normal" / every node optional | Same good instinct as old invariant 11, now enforced by process boundaries instead of convention |
| R7 | Lens is metadata-only; ambiance randomness seeded and logged | Privacy by construction; replayable moments |
| R8 | Explicit out-of-scope list (committed version §3: no stream-software control, video rooms, desktop skin, admin dashboard, cloud) | Cuts exactly the areas that produced most old churn (§2.2) |
| R9 | Small crates, pure parsers with tests | `twitch/src/irc.rs` is I/O-free with 3 tests; `wire` has no tokio dependency |

### 1.2 What is wrong, risky or underspecified

**Protocol / resume**

- P1 **Resume across hub restart silently returns nothing.** Log and `n` live in memory
  (`hub.rs:31-35`). After a restart `n=0`, log empty, so `oldest = n+1 = 1`; a node sending
  `resume: 500` gets `replayable = 501 >= 1 = true`, **no stage** and **empty replay**
  (`hub.rs:86-95`). Same for any `resume > n`. The node believes it is caught up and then
  sees `n` values reused. There is no hub epoch/instance id in `ready`.
- P2 **Gaps are not signalled.** When `resume` is too old, the hub substitutes a stage snapshot
  (`hub.rs:88`). That is fine for faces, but a mind (mouth, doorman) that did not ask for the
  stage cannot distinguish "nothing happened" from "you missed N offers".
- P3 `re` is not validated: a dangling or future `re` is accepted with `hops = 0` (`hub.rs:63-66`).
- P4 No ping/keepalive, no explicit max message size (tungstenite defaults apply, 64 MiB),
  no per-node rate limit, no body-size limit. Binary frames are silently ignored (`gate.rs:111`).
- P5 Two sessions may hold the same `who` concurrently: `Passes::check` (`pass.rs:34-40`) does
  not track live sessions. Two `mouth` processes = two "single owners".

**Trust model**

- T1 **Open mode is the default.** If `PULSE_PASSES` is unset the hub warns and grants
  `say:["**"], hear:["**"]` to anyone (`main.rs:10-16`, `pass.rs:35-37`). Combined with
  T2 this means any web page the streamer visits can publish `twitch.chat` with
  `user = <host>` → `host-gate` → `host.cmd` → errand (a Claude session). DESIGN says "trust is
  granted at one place only"; the code grants it to everyone by default.
- T2 **No `Origin` check on `/ws`** (`gate.rs:18-27`). Binding to `127.0.0.1` does not stop
  browser-originated cross-site WebSocket connections.
- T3 Provenance is transitive and implicit: `host-gate` must trust that only `twitch` can say
  `twitch.chat` and only `host-mic` can say `host.heard`. DESIGN says "a node names signals,
  never other nodes", but this security property *is* a statement about which node says what,
  and nothing validates the pass file for it.
- T4 In-process minds bypass passes: they self-declare `says()` (`mind.rs:16,68`) and are
  never checked against the pass file, and their `who` can collide with a remote pass entry.
- T5 `host.heard` (speech-to-text) is treated as host chat. Any audio reaching the host mic
  (a viewer's TTS donation, a video) becomes a command path. Underspecified.
- T6 Keys travel in the overlay URL query string (`overlay.html:12`) and are compared with `==`
  (`pass.rs:39`). Acceptable on localhost; document it, and give faces hear-only passes.
- T7 Face renders `url(${p.src})` from any `stage.put` (`overlay.html:26`): any node with
  stage rights can make OBS fetch arbitrary remote URLs (tracking pixel, unmoderated image).

**Hop limit**

- H1 **It conflates causality with loop detection.** `Out` auto-sets `re` for every reply made
  in `on_signal` (`mind.rs:24-38`). Legit reactive cycles therefore die: ambiance offers on
  `done` → `offer`→`speak`→`done`→`offer`… adds ≈3 hops per line and is refused with `Loop`
  after ~3 lines; mind refusals are only logged (`mind.rs:72-74`). A chain like
  chat→`host.cmd`→`errand.start`→`need`→`attention.request`→offer→speak→`stage.put` is already
  7–8 hops; chained `errand.progress` exceeds 8.
- H2 **It does not stop real loops.** A node that omits `re` loops forever; fan-out
  amplification (1 signal → k replies, each `hops=1`) is unbounded; and `hops` is computed only
  if the parent is still in the 4096-entry log (`hub.rs:11,63`), otherwise it resets to 0.
- H3 The real guard (rate limits) is delegated to nodes ("model-calling nodes carry their own
  rate and spend limits", DESIGN §7), i.e. self-policing.

**Backpressure**

- B1 One `broadcast::channel(1024)` for everyone (`hub.rs:53`); each session receives **every**
  signal and filters after `recv` (`gate.rs:79-81`). A face that hears only `stage.**` still
  lags on chat floods it never sees.
- B2 `ws.send().await` runs inside the same `select!` as `ws.recv()` (`gate.rs:77-113`): a slow
  socket also stops the hub from reading that node's frames.
- B3 Asymmetric lag semantics: remote nodes are disconnected with `lagged`; in-process minds log
  and **continue** (`mind.rs:56-58`). Reaper missing a `stage.put` means that prop never
  expires; ChatWall silently drops chat.
- B4 Raid scenario: 1 chat msg → 1 `stage.put` (`chat_wall.rs:26-43`), no coalescing, no stage
  size cap. A raid fills the broadcast ring, faces lag, reconnect, receive a full snapshot,
  lag again (thrash).

**State ownership**

- S1 "Stage is owned by the stage" is not enforced. Any node with `stage.**` can `put/remove`
  any id or `stage.clear` the whole screen; passes cannot express "only ids `amb-*`" because the
  id is in the body. The `amb-*`/`lens-*` prefixes are convention only.
- S2 TTL is not part of the projection: `Prop` stores `kind, props` only (`stage.rs:11-14`);
  deadlines exist only in Reaper memory (`reaper.rs:9-12`). A reaper restart or lag turns every
  TTL prop into a permanent one, and a late face cannot know when a prop will expire.
- S3 Prop merge has no key deletion (`stage.rs:30`); `kind` can be changed by any writer.

**Persona / mouth (all designed, none built)**

- M1 The mouth cannot know when a line finishes. Playback happens in the face (a pure
  subscriber that publishes nothing). Without a duration from `voice`, "one line at a time,
  never cut mid-word" is a guess. Captions-before-audio widens the gap (synthesis latency).
- M2 Multiple faces are now allowed (that is a goal), but each face that hears `cue.audio`
  plays it: OBS + a preview tab = doubled audio.
- M3 Sources choose `kind` and kind decides priority. A `responder` can offer `attention` to
  jump the queue; passes cannot restrict body fields. The mouth must map verified `from` → allowed kinds.
- M4 "Prompt-level safety only" + "mouth never rewrites" + public TTS means there is no last-line
  guard. The old code shows why this matters: it put the last 15 raw chat lines into the
  **system prompt** (`persona.ts:146-149`) and could post replies back to chat (`persona.ts:126`).
- M5 `cue.audio` = "hub-served file URL", but the hub serves only `/` and `/ws` (`gate.rs:18-23`).

**Doc-vs-code drift** (the working-copy rewrite *increased* drift)

| DESIGN claims | Code |
|---|---|
| metadata-only subscription (§2, §4) | not implemented (`grep meta` in crates: nothing) |
| hub emits `hub.join/leave` | not implemented |
| `cue.*` live-only | not implemented; cues are logged and replayed |
| "stage snapshot on join instead of replay" | replay exists (`hub.rs:90-95`, test `resume_replays_missed_signals`) |
| Face "publishes nothing" | `overlay.html:21` says `viewer.click`; test pass grants `viewer.**`; `viewer.*` is not in the topic map |
| Signal `{n, at, topic, from, re?, body}` | also has `hops` (`signal.rs:21`) |
| "Hub launches and restarts nodes from a crew file" (committed §12 default) | dropped from working copy; nothing supervises; see twitch bug below |
| — | `pass.rs:3-4` "no special roles" vs DESIGN's privileged `host-gate` |

The committed DESIGN had 35 `(built)/(designed)` markers, a Risks table, Decided/Open lists and
an Out-of-scope list; the working copy has 0 markers and none of those sections, so it now reads
as if 15 nodes exist. **3 of 15** nodes exist (`twitch`, `chat-wall`, `reaper`), plus the hub.

**Scaffold bugs found while reading**

- `pulse-twitch` never reconnects to the hub and never exits: when `hub.say` fails,
  `chat_session` returns `Err`, `run()` logs, sleeps and reconnects **Twitch** with the dead hub
  link, forever (`twitch/src/lib.rs:35-42,62`). The doc comment says "Runs until the hub goes away".
- `pulse-twitch` never reads the hub socket, so `nope` frames (e.g. a pass missing
  `twitch.chat`) are invisible.
- `overlay.html` sets `last` only on `signal`, never on `stage` (`overlay.html:41-43`), and
  always sends `stage:true`, so its `resume` is dead code.

**Scope**

DESIGN v1 includes 9 items, including LLM digest, responder, TTS, ambiance, lens, doorman and
errands (a detached Claude session). That is larger than what the old project shipped well.
Only the hub and chat wall are needed for a first stream.

---

## 2. The old project

Sizes (TS/TSX LOC, test files): server 16.7k/15, overlay 22.4k/4, admin 25.1k/3,
shared 7.4k/2, desktop 6.5k/15. Commits by month: 2026-06 = 207, 2026-07 = 78.

### 2.1 Did right (keep as principles)

1. **Kernel decides, face renders; server wins on disagreement.** (ARCHITECTURE.md invariants 5, 10).
   Pulse's stage projection is the strict version of this.
2. **Explicit public allowlist of internal events.** `publicSignals.ts` + `isPublicKernelSignal`
   (`shared/src/contracts/signals.ts:351`): private bus ≠ wire. Pulse passes generalize this.
3. **Bus frames with `seq` + `source` and a history recorder** (`kernel/bus.ts:31-42`,
   `BusHistoryRecorder.ts`, `admin/bus-trace.html`). Keep `pulse-link --example tail` as a first-class tool.
4. **Loop guard on rule-produced signals** (`automation.ts:98-101`, single-hop synthetic guard).
   It was narrow and explicit; pulse's general hop limit is a regression in precision (H1).
5. **Hot path never reads disk** (invariant 4); **validate, ignore, continue** (invariant 9).
6. **Pure, extracted decision code is testable**: `ambiance/candidateSelection.ts`; the C++
   attempt took this furthest (79 Catch2 tests on a pure core, `02699ce`).
7. **Config vs runtime split** (`docs/state-management.md`): "does it survive restart?" is the right first question.

### 2.2 Did wrong (do not repeat)

- W1 **Rebuilt OBS inside the overlay.** Screen-share, camera, POV switching and online rooms
  over WebRTC: `transport/webrtc` 2,406 LOC/43 commits, `room` 955/19, `online` 213/23,
  `pov` 561/8, `overlay/src/rtc` 233/6 ≈ **4.4k LOC, 66 distinct commits touching these paths**, with **two** SFU
  stacks (`werift` and `mediasoup` in `server/package.json`). 31 commit subjects mention
  screen-share/WebRTC/werift/mediasoup (49 including POV/online-room/ICE); on 2026-07-14 alone: `4e5a192`, `9a85f31`, `bdf56f8`, `93b9d32`,
  `7a03bbb`, `737be5f` (re-offer, ICE restart, PC rebuild, "screen share lento"). OBS already
  has Display/Window/Video Capture. The C++ plan (`PHASES.md` in `02699ce`) dropped all of it.
- W2 **Feature sprawl in the face.** 50 renderer entries in `overlay/src/renderers`, ~25 desktop
  widgets (Winamp, CD ripper, LCD dolphins, a MapLibre weather map), 82 files importing GSAP,
  `Desktop.tsx` at 1,394 LOC. 22.4k LOC overlay with 4 test files; 25.1k admin with 3.
  `three` is a declared admin dependency imported nowhere.
- W3 **The face was a controller.** The overlay emits 24 distinct upward events
  (`overlay:runtime:status`, `presentation:state`, `ambiance:simulate:started/accepted/done`,
  `widget:simulate:action`, … in `Desktop.tsx:378-667`) and is the ambiance "simulation leader"
  (`handlers/index.ts:79`). Invariant 6 "single overlay instance" exists **because** of this:
  a second overlay is rejected (`handlers/index.ts:99-104`).
- W4 **Mirrored state.** Open widgets are "owned by the overlay" (desktop slice) *and*
  reconstructed from the server's `RuntimeStateStore` (`docs/state-management.md`). Two owners.
- W5 **Trust by self-declaration.** Client role from `socket.handshake.auth.clientType`
  (`handlers/index.ts:87-92`); CORS `origin: true` with `credentials: true`
  (`desktop-entry.ts:128-143,253`); listens on `0.0.0.0` (`desktop-entry.ts:562`).
- W6 **Invariants stated but not held.** "Managers are independent": `ambiance`, `automation`,
  `config`, `obs` import the Socket.IO `Server`; `automation/obs/scheduler/showSequencer` take
  `SceneManager` (e.g. `automation.ts:39-44`). "Shared has zero runtime": 45 exported functions,
  plus a global mutable registry (`shared/src/contracts/widget.ts:109-111`).
- W7 **Prompt injection by construction**: raw chat in the system prompt (`persona.ts:146-149`).
- W8 **Native-module and packaging pain**: better-sqlite3 dual-ABI rebuilds (`d2fd11c`,
  `desktop/package.json` `predev`), electron-updater ESM crash (`8737910`), 33 `CREATE TABLE`s
  and "drop DB migrations, fresh DB required" (`3c26429`).
- W9 **Churn as a process.** 99 `fix` commits (26%), 82 refactor/rework/redesign/split/rename/move,
  18 `savepoint`/`wip`/`slop` commits; every doc carries "if this contradicts the code, the
  code wins", which admits drift. Protocol surface: 46 server `socket.on` handlers + 78 signal-map entries.
- W10 **Serial rewrites without cutover.** C++ kernel `02699ce` (53 files, 4,568 LOC, 79 tests,
  "phases 0-3") is now deleted in the working tree, uncommitted, about one month later. Pulse arrived
  in `db9c1ba "slop"` (32 files, 3,068 lines, mixed with `.vscode/settings.json` and `Cargo.lock`).
  This is the third architecture in ~5 weeks.

---

## 3. Can the overlay be non-JS?

The face's whole job is to keep `Map<id, {kind, props}>` in sync with `stage` and `signal`
frames, draw each `kind`, and play `cue.audio`. `overlay.html` already does the core in 52 lines.
The question is only **how pixels with alpha reach OBS**.

| Option | Alpha into OBS | Platform / install | Dev loop | Verdict |
|---|---|---|---|---|
| **Browser Source + hub-served HTML + small vanilla JS (ES modules, no build)** | native | any OS, nothing to install | edit + refresh; DevTools via OBS `--remote-debugging-port` | **Choose** |
| Browser Source + Rust→WASM DOM (Leptos/Yew/Dioxus) | native | needs trunk/wasm-bindgen toolchain; 100s of KB of wasm | slower builds, worse debugging in CEF | Reject now: the face has almost no logic to share. Only shared code would be ~6 JSON frame shapes |
| Browser Source + Bevy→WASM (WebGL2) | via transparent canvas | multi-MB wasm, GPU load in CEF | slow | Reject: an engine for a prop list |
| Native wgpu/egui/Slint window + Window Capture | usually lost → chroma key | per-OS quirks | good | Reject: chroma key destroys the "translucent layered windows / glitch" look |
| Native + Game Capture "Allow Transparency" | yes (Windows, hooked swapchain) | Windows only, hook fragility | good | Reject for v1 |
| Native + Spout2 (Win) / Syphon (mac) plugin | yes, GPU texture | per-OS OBS plugin | good | **Later**, only if a heavy 3D face is ever needed |
| NDI (DistroAV) | yes | NDI runtime + plugin, extra latency, license | ok | Reject |
| Virtual camera | no alpha | — | — | Reject |
| Rust OBS plugin (`obs-wrapper`) | yes | tied to OBS ABI; a crash takes OBS down | poor | Reject |
| Godot | web export (tens of MB) or native (same capture issues) | — | ok | Reject |
| Tauri | it is a webview **window** → needs capture | — | ok | Reject (worse than a browser source) |

**Decision for pulse:** the face is a **static HTML + vanilla JS module served by the hub**
(`rust-embed`/`include_str!`), loaded as an OBS Browser Source. Rules:

1. It **publishes nothing** (delete `viewer.click`; OBS browser sources are not interactive outside "Interact").
2. One file per `kind` in a renderer registry (`text`, `caption`, `avatar`, `image`, `glitch`, `pulse`).
   Unknown kinds render nothing and log once.
3. CSS + Web Animations API for motion. One optional `<canvas>` (WebGL2) layer for lens/glitch.
   No React, no GSAP, no state library, no bundler. Budget: **≤ 1,000 LOC** total, enforced in CI.
4. Wire types: generate JSON Schema from `pulse-wire` (`schemars`) and type-check the JS with
   `// @ts-check` + JSDoc against it. Do not use WASM just to share types.
5. Media: `src` must be a hub-relative path (`/media/...`, `/cue/...`). Reject anything else in the face.
6. Audio: exactly one face role (`face-audio` pass) hears `cue.audio`; preview/debug faces hear `stage.**` only.

The protocol already allows a native face later. It is just another subscriber, so a
wgpu+Spout face can be added without changing the hub. That is the escape hatch. It is not v1.

---

## 4. Checklists, amendments, layout, milestones

### 4.1 "Do not repeat" checklist

- [ ] No WebRTC, screen/camera capture, POV switching, scene control. OBS does these (W1).
- [ ] The face publishes nothing and keeps no state that is not a stage projection (W3, W4).
- [ ] No "single instance" invariants that exist only to hide a controller in the view (W3).
- [ ] Every state has one owner. If two places can reconstruct it, delete one (W4).
- [ ] No self-declared identity or roles. Keys/passes + `Origin` check + loopback bind (W5).
- [ ] Every stated invariant has a test or a CI check that fails when it breaks (W6).
- [ ] Chat is never placed in a system prompt. It goes into a delimited data block with a length cap (W7).
- [ ] No native Node/Electron modules; Rust deps with `bundled` features only (W8).
- [ ] No `savepoint`/`slop` commits on main; one topic per commit; doc status markers updated in the same commit (W9).
- [ ] No new rewrite until the current one has run on **real streams** (W10).
- [ ] Renderer/widget count and face LOC are budgeted. New kinds replace old ones (W2).

### 4.2 Pre-mortem: why the Rust rewrite fails

1. **Rewrite #3 stalls like #2.** Parity-chasing the old feature list. *Mitigation:* freeze
   `packages/*` (tag `legacy-final`); pulse has **no parity goal**; M1 runs on a real stream within 2 weeks.
2. **Fifteen nodes before one stream.** The mouth, voice, digest, responder, ambiance, lens,
   doorman and errands are all designed now. *Mitigation:* milestone gate below; each milestone must be used on stream once before the next starts.
3. **Protocol perfectionism.** Metadata-only subscriptions, hop budgets and replay semantics get
   built before any consumer needs them. *Mitigation:* implement each guarantee in the milestone of its first consumer; mark the rest `(designed)`.
4. **The face regrows into a framework** (22k LOC precedent). *Mitigation:* LOC budget, no bundler.
5. **WebRTC/OBS creep returns** ("just a small camera widget"). *Mitigation:* Out-of-scope list restored in DESIGN and treated as a contract.
6. **Async-Rust complexity**: `Arc<Mutex>` everywhere, `select!` loops with hidden coupling
   (B2), lag semantics that differ per path (B3). *Mitigation:* one session = reader task +
   writer task + bounded queue. The pure core (`Hub`, `Stage`, `Mouth` policy) is synchronous and tested without tokio.
7. **On-stream incident.** An LLM reply or TTS line violates Twitch rules. *Mitigation:* the mouth's drop filter (A9), spend caps, `!hush` host command in M2.
8. **Native TTS dependency pain on Windows** (Piper/onnxruntime) repeats the better-sqlite3 story.
   *Mitigation:* `voice` spawns the Piper **binary** as a subprocess; no FFI in pulse crates.
9. **Process sprawl without supervision.** N binaries, and the twitch node already livelocks (§1.2).
   *Mitigation:* a single `pulse` binary runs built-in nodes in-process through the **same** link API, with a crew file for external ones.
10. **Doc drift again.** The working-copy DESIGN already dropped all status markers. *Mitigation:* A11.
11. **Stringly-typed bodies** (`serde_json::Value` everywhere) drift between nodes. *Mitigation:* typed bodies in `pulse-wire`, and the hub validates reserved topics.
12. **Twitch IRC deprecation or limits.** *Mitigation:* keep `twitch.chat` body stable, so an EventSub-based sense can replace IRC behind the same topic.

### 4.3 Amendments to DESIGN.md

1. **Hub epoch.** `ready {who, n, epoch}` and `join.resume {epoch, n}`. On epoch mismatch or
   `n > hub.n`, the hub sends a stage snapshot plus `gap: true`. *Why:* P1; resume after restart is silently wrong today.
2. **Explicit gaps.** Whenever replay is incomplete, `ready.gap = true` (minds must resync or
   reset). *Why:* P2; the mouth and doorman need to know they missed offers.
3. **Split correlation from loop control.** `re` stays pure correlation, documented as "points
   to the *cause*, not the previous message" (progress lines use `re = errand.start`). Hops count
   only automatic reactions and the parent must exist (`re` unknown → `nope bad_ref`). The **real**
   loop breaker is a hub-side token bucket per `(from, topic)` from the pass (`rate: "20/s"`).
   *Why:* H1–H3; the current limit kills legit cycles and misses real loops.
4. **Per-session bounded queues, filtered before enqueue.** Replace the shared broadcast ring.
   Policy by pass: `on_lag = "resnapshot"` (faces: drop queue, send stage) or `"drop"` (minds:
   `nope lagged`, rejoin with resume). In-process minds get identical semantics. *Why:* B1–B4.
5. **Stage ownership.** `stage.put/remove` ids must start with `<from>/` unless the pass has
   `stage_admin`. `stage.clear` is reserved for `host-gate`. Caps: ≤ 256 props, ≤ 16 KiB per
   body, ≤ 64 KiB per frame. *Why:* S1, B4.
6. **TTL lives in the projection.** `Prop {kind, props, expires_at?}`; the hub expires props on
   a timer and emits `stage.remove` with `from: "hub"`; snapshots carry `expires_at`.
   Delete the reaper. *Why:* S2; a lagging or restarted reaper leaks props, and faces need the deadline to animate exits.
7. **Secure by default.** No implicit open mode (`--dev-open` flag only, with a loud banner);
   reject `/ws` upgrades whose `Origin` is not the hub's own origin (OBS sends the page origin);
   constant-time key compare; pass-file lint at start-up: reserved topics (`twitch.chat`,
   `host.*`, `persona.*.speak/done`, `stage.clear`) must have exactly one sayer, or the hub refuses to start. *Why:* T1–T3.
8. **One identity, one session.** Passes declare `exclusive: true` (default for minds). A second
   join is refused or replaces the first. In-process minds load passes from the same file. *Why:* P5, T4.
9. **Mouth contract.** (a) `from → allowed kinds` table in mouth config; (b) `voice` publishes
   `persona.<id>.voiced {line, dur_ms, url}`, and the mouth's "busy" window = synthesis + `dur_ms`;
   (c) a drop filter (deny-list + max chars) is allowed because it drops and never rewrites;
   (d) one audio face. *Why:* M1–M4.
10. **Faces are read-only.** Remove `viewer.*` from code and tests. The audience acts only through chat. *Why:* drift + committed Decided #10.
11. **Status discipline.** Every node, topic and guarantee carries `(built)` or `(designed)`. Restore
    Scope/Out-of-scope, Risks, Decided and Open. The DESIGN commit and the code commit land together. *Why:* §1.2 drift; W9.
12. **`host.heard` is advisory.** Voice commands are limited to a non-destructive allowlist
    (`!hush`, `!digest`). Errands and approvals require typed chat. *Why:* T5.
13. **Hub serves media.** `/cue/<hash>.wav` (voice cache dir) and `/media/*` (read-only dir),
    and faces accept only these paths. *Why:* M5, T7.

### 4.4 Recommended crate layout

```
pulse/
  crates/
    wire/      types + topic match + JSON Schema export (serde, schemars). No tokio.
    core/      pure sync state machines: Log, Stage(+TTL), Passes, RateLimit. No I/O; proptest.
    hub/       axum gate, sessions (reader/writer tasks, bounded queues), media routes, binary `pulse`.
    link/      client SDK: join, auto-reconnect with epoch/resume, `Node` trait runner.
               The in-process transport (tokio mpsc) implements the same trait as WebSocket.
    twitch/    sense (keep irc.rs; reconnect both sides).
    mouth/     pure scheduler core (+ node wrapper).
    voice/     Piper subprocess, clip cache, `voiced` events.
    agents/    digest, responder (reqwest LLM client, spend caps).   [M6+]
  face/        index.html, face.js, kinds/*.js, face.css  (embedded with rust-embed)
  crew.toml    which nodes run in-process / as subprocesses, their passes
```

Key choices: `tokio`, `axum 0.8` (ws) + `tower-http` (static files, limits), `tokio-tungstenite`
(link), `serde/serde_json`, `schemars`, `tracing`, `thiserror` (libs) / `anyhow` (bins),
`rust-embed`, `reqwest` (rustls), `proptest` (topic/stage invariants), `insta` (frame snapshots).
Avoid: game engines, actor frameworks (the hub *is* the actor system), DB until a feature needs
persistence (then `rusqlite` with `bundled`). Move `Mind` from `hub` into `link`, so built-in minds
are ordinary nodes and the hub crate holds no product logic.

### 4.5 Milestones (each ends with one real stream)

- **M1 "Chat on screen" (small, shippable, ~1–2 weeks):** hub + twitch + chat-wall + face, single
  `pulse` binary. Includes amendments 1, 2, 4, 5, 6, 7, 8, 10 (the minimal safe core), the twitch
  reconnect fix and a CI face-LOC check. Done = an OBS Browser Source shows chat during a real
  stream, and a hub restart recovers without manual steps.
- **M2 Host gate:** `host-gate` + `!clear`, `!say <text>` (caption prop), `!hush`. Proves the trust path end to end.
- **M3 Mouth + presenter, captions only:** phrasebook `thought` lines plus `!say` routed through the mouth. Implements amendment 9a/c.
- **M4 Voice:** Piper subprocess, `/cue` route, `voiced` durations, one audio face (9b/d, 13).
- **M5 Ambiance + lens:** implement metadata-only subscriptions **here** (first consumer).
- **M6 Chat digest (LLM)** with spend caps and data-block prompting. **M7 Responder.**
- **M8 Doorman + errand stub**, then real errands only if M8 was used on stream.

---

## 5. Open questions the owner must decide

1. Freeze the old project now (tag + no more commits), or keep it streaming until pulse M3?
2. Audio path: face plays `cue.audio` (cross-platform; mouth timing from `dur_ms`), or `voice` plays
   to an OS device captured by OBS Application Audio Capture (Windows-only, exact timing)?
3. Is the hub-owned TTL (amendment 6) acceptable, given DESIGN's "stage has no clock" purity?
4. Do any AI nodes need to be non-Rust (Python)? If yes, the JSON Schema export becomes M1 scope.
5. Is "prompt-level safety only" still the policy once TTS replies are live, or does the mouth drop filter ship in M3?
6. Are errands (a Claude session driven from Twitch chat) in pulse at all, or a separate tool?
7. Should the uncommitted deletion of the C++ kernel and the DESIGN rewrite be committed as two
   separate, explained commits before any new pulse code lands?

---

### Reasoning summary (alternatives considered and rejected)

1. Rust→WASM face (Leptos/Dioxus) was rejected: the face has almost no logic, and only about 6 JSON shapes would be shared, so the toolchain costs more than it saves.
2. A native wgpu/Bevy/Godot face plus capture was rejected for v1: alpha loss or per-OS plugins conflict with the translucent aesthetic. Spout stays as a later escape hatch.
3. Keeping the hop limit as the loop guard was rejected because it is both too strict (legit cycles) and too weak (omitted `re`, fan-out). Hub-side rate limits replace it.
4. Keeping TTL in a reaper mind was rejected because lag or restart leaks props. Moving it into the projection costs a clock in the hub, which is flagged as an open question.
5. A big-bang parity port (the C++ approach) was rejected in favor of milestones that each ship to a real stream, starting with chat on screen.

---

## 6. Arena grafts (from the other two candidates, judge-verified)

Amendments 14-21 extend section 4.3.

14. **Checked resume and no lock poisoning** (cand. 1). `resume = u64::MAX` makes `r + 1` (`hub.rs:87`) panic in
    debug builds while the `std::sync::Mutex` is held, poisoning it. Use `checked_add`, reject `resume > n`, and use `parking_lot`.
15. **`stage:true` must respect the pass** (cand. 1). The snapshot is sent even if the pass hears nothing (`gate.rs:66`).
    Require the pass to hear `stage.**`.
16. **Deterministic snapshot order** (cand. 1). `BTreeMap` snapshots sort by id, so z-order after reconnect differs from
    live order. Add an explicit `z` and order by `z`, then first-put `n`. `put` merge also needs a way to unset (`null`).
17. **Drift test and recorder** (cand. 1). `design_drift.rs` parses the topic table and fails CI when a `built` item has no code.
    Add a `recorder` node (NDJSON) and a `replay` tool, so a bad stream can be reproduced in CI. Drop "append-only log" wording until it exists.
18. **Face serving** (cand. 1). Serve `face/` from disk in dev (`include_str!` forces a rebuild per tweak), `rust-embed` in release.
    Add a CSP, unit-test the pure `reduce(state, frame)` with `node --test`, and use `rustls` (not `native-tls`) in `pulse-twitch`.
19. **Mouth to voice handoff** (cand. 3). `speak` carries a `line_id`. `voice` answers with `audio_url` plus the exact WAV-header
    `duration_ms`. The mouth paces on that duration, so the face stays read-only and no render-ack is needed.
    (cand. 1 prefers a face `cue.ended` ack; the owner picks one. Default: duration-paced, fewer moving parts.)
20. **Monotonic clock for TTL, and replay stays with a snapshot** (cand. 3). Hub-owned expiry uses `Instant`, not `SystemTime`.
    Non-stage topics may still be replayed when `stage:true` and `resume` are both given; only `stage.*` replay is suppressed.
21. **Multi-face identity** (cand. 3). Allow `who#instance` (for example `face#preview`), still one pass per `who`.

Dropped on purpose: actor frameworks, SQLite event store, WASM face (kept as a later second face), errands in v1 (RCE-by-chat risk;
if built, need confirmation and isolation per cand. 1 A11).

## 7. Synthesis note

- **Base:** candidate 2 (opus-5.5). Highest verified accuracy (it ran the 13 tests), strongest legacy forensics with file/line evidence, stream-gated milestones.
- **Cross-judge** (gemini-4-neon): C2 25, C1 23, C3 19. I read C1 and C2 fully and agree on C2 as base. C1 is nearly as strong and wins on protocol edge cases.
- **Convergence:** all three chose a hub-served plain HTML face as an OBS Browser Source, a no-media hub, closed-by-default passes with an Origin check,
  hub epoch for resume, hub-owned TTL, restored status/scope sections, and a small "chat on OBS" first milestone. Treat these as settled.
- **Corrections applied:** C2 marker counts (35 and 0). Judge-found false claims in C1 (twitch line number, 71 vs 79 tests, `overlay.html` line, 5 vs 4 overlay tests)
  and C3 (shifted line numbers, "blind until n>450") were not carried over.
- **Dropout:** none. Gemini was both runner and judge (no other non-Claude pool entry), so cross-vendor independence is partial.
- **Verification:** judge spot-checked claims against code and git; C2 ran `cargo test` (13 pass). No product code was written and the repo is unchanged.
