# Pulse v2: implementation plan

Start with `HANDOFF.md` if you have no prior context. Companion to `DESIGN.v2.md`. Each milestone ends on a real stream or a real replay. Do
not start milestone N+1 before N is done and its exit check passed. Section numbers
refer to `DESIGN.v2.md`.

**Status, 2026-12-21.** M0 to M8 are built. M9 is cut: it lets a command start programs on the
streamer's PC, and the confirmation and sandbox it requires are not built. The exit checks that need a
real stream are listed in `docs/CHECKS.md`. CI has not run, because the GitHub account is locked for
billing, so nothing is verified on Linux.

## Ground rules

1. Order of value: hub, twitch, overlay, persona, then features. Foundation is M0-M3; features are M4+.
2. Write the failing test first for every protocol rule (section 10). A rule without a test is not done.
3. One behaviour per commit. Docs and tests in the same commit as the code.
4. No new crate, node, topic or prop kind without a milestone that needs it.
5. If a step reveals a design error, fix `DESIGN.v2.md` first, then the code.

## M0: Hygiene and shape (about 1 day)

| # | Step | Done when |
|---|---|---|
| 0.1 | Restore status tags, Out-of-scope, Risks, Decided/Open in `DESIGN.md`; mark each node `(built)`/`(planned)`/`(later)` | every node has a tag |
| 0.2 | CI: `fmt`, `clippy -D warnings`, `cargo test`, `node --test`, face LOC check | green on main |
| 0.3 | Create `crates/core`; move `Log`, `Stage`, `Passes` out of `hub` unchanged, keep tests passing | `cargo test` still 13/13 |
| 0.4 | Move `Mind` into `link`; in-process nodes join through the same `Session` | `Mind::says()` deleted |
| 0.5 | Add `pulse.toml` loading (passes, host id, limits); drop `PULSE_PASSES` env | hub starts only with a config or `--dev-open` |
| 0.6 | Drift test skeleton (`tests/design_drift.rs`) | fails on a deliberately wrong tag |

Exit: refactor only, behaviour identical, CI green.

## M1: Hardened hub, Twitch, chat on OBS (about 1-2 weeks, shippable)

Hub:

| # | Step | Test |
|---|---|---|
| 1.1 | Hub `epoch`; `ready {epoch, oldest, hear, denied}`; `reset` frame; checked resume | stale epoch and `n > hub.n` return `reset`+snapshot; `u64::MAX` does not panic |
| 1.2 | Pass-checked `stage:true`; replay excludes `cue.*` | node with no `stage.**` gets `nope` |
| 1.3 | Frame and body limits, join timeout, ping/pong write timeout, one live connection per `who` | oversize, silent, duplicate cases |
| 1.4 | Per-session bounded queues, pre-serialised frames, filter before enqueue, lag policy by role | slow reader is dropped; unrelated burst does not lag a quiet node |
| 1.5 | Publish token bucket per node | flood is throttled, victim unaffected |
| 1.6 | `root`/`depth`, validated `re`, fan-out guard | echo-loop test trips `loop`; unknown `re` is `bad_ref` |
| 1.7 | Stage v2: owner, `z`, `expires_at` with hub timer on a monotonic clock, `null` unset, caps; delete `reaper` | TTL survives a lagged node; z-order equals live order after resnapshot |
| 1.8 | Closed by default, loopback bind, `Origin` check, constant-time keys, pass lint, CSP, face pass injected at serve time | cross-origin upgrade refused; open-mode banner |
| 1.9 | `/healthz`, tracing spans | manual check |

Twitch:

| # | Step | Test |
|---|---|---|
| 1.10 | Pure IRC parser with `user_id`, badges, message `id`; proptest no-panic | fuzz and golden lines |
| 1.11 | Independent reconnect of Twitch and hub links with backoff; read downstream frames; `rustls`; confirm `JOIN`; handle `RECONNECT`; dedupe | kill each side; chat resumes without restart |

Overlay:

| # | Step | Test |
|---|---|---|
| 1.12 | Move face to `face/`; `reduce.js` pure; `kinds/text.js`, `kinds/caption.js`; keyed diff on reconnect; remove `viewer.click` | `node --test` on shared golden frames |
| 1.13 | `chat-wall` node: recent chat as props with TTL (uses stage v2, no reaper) | integration test |
| 1.14 | One-hour OBS spike on the target OS: alpha, refresh, DevTools, later audio autoplay | written result in `DESIGN.v2.md` section 9 |

Exit check: a two-hour real stream. Kill the hub, kill the twitch node, refresh OBS: no
stuck prop, no flicker, no manual restart. Fault-injection tests are in `cargo test`.

## M2: Host gate and the mouth, text only (about 1 week)

| # | Step | Test |
|---|---|---|
| 2.1 | Wire: `host.cmd`, `persona.offer.<kind>`, `persona.speak`, `persona.done` constants, schemas, golden frames | schema and golden tests |
| 2.2 | `host-gate`: host by `user_id`/broadcaster badge, `!` prefix, args parsing | non-host and renamed-login cases refused |
| 2.3 | `mouth` pure scheduler: priority, max age, rate limits, dedupe, drop filter, `est_ms` completion, `!shush` | proptest: never two lines at once; never cut mid-line |
| 2.4 | `presenter`: caption and avatar props, mood to avatar state | golden props |
| 2.5 | `kinds/avatar.js`; `!say <text>` and `!shush` end to end | integration test |
| 2.6 | Pass-file lint covers `host.cmd` and `persona.speak/done` single-sayer rule | start-up refusal test |

Exit check: on stream the host types `!say hello`, a caption appears and clears;
`!shush` works; a viewer typing `!say` does nothing.

## M3: Persona has a voice of its own, still no audio (about 1 week)

| # | Step | Test |
|---|---|---|
| 3.1 | `phrasebook.toml` loader, mood-weighted pick with cooldown | seeded determinism test |
| 3.2 | `thought` source: idle filler, plays only in silence, dropped not queued | mouth test |
| 3.3 | `chat-reader`: `!read`, every Nth message, source-side filter (length, URLs, mentions, blocklist, per-user cooldown) | table of hostile inputs |
| 3.4 | Recorder node (NDJSON) and `replay` tool | recorded stream replays to the same stage in CI |
| 3.5 | Update docs to match; drift test green | CI |

Exit check: a stream with the persona idling, reading a chat line on `!read`, and no
echo loops. **The foundation is done here.** Stop and use it for several streams before M4.

## M4+: Features (each is a node; recipe in section 6)

Order is by value per risk. Start the next only after the previous ran on stream.

| M | Feature | Notes |
|---|---|---|
| M4 | `voice`: local TTS as a subprocess, clip cache by (voice, text), `/cue/<hash>.wav`, exact duration from the WAV header, `face-audio` pass role, face `<audio>` | mouth paces on real duration; only one audio face |
| M5 | `ambiance` and `lens` | `lens` is the first metadata-only subscriber, implement that rule here |
| M6 | `digest` (first model call) | spend cap, chat as a delimited data block, source-side filter, `digest.unavailable` without a key |
| M7 | `responder` | same limits; mouth arbitrates |
| M8 | `host-mic` push-to-talk | allow-list commands only; muted while any `speak` is open |
| M9 | errands (**cut**) | only with confirmation code shown off-stream, sandboxed process, restricted pass; otherwise cut |

## Risk register (watch during the build)

| Risk | Mitigation |
|---|---|
| Plumbing forever | M1 ends on a real stream; no phase ships nothing a viewer sees |
| Fifteen nodes at 20% | at most one unfinished node at a time |
| Stuck prop on stream | hub-owned TTL in the snapshot; lag test |
| Echo loops (ambiance and mouth, mic and persona) | causal budget plus `done` ends the chain; mic muted while speaking |
| Hub panic mid-stream | no `unwrap` on locks, size limits, fault-injection tests |
| Face drift from `wire` | shared golden frames and generated schema |
| Windows surprise late | run M1 spike and a Windows build in CI early |
| Rust over-abstraction | no actor framework, no DI macros, concrete types until a second implementation exists |
| Doc rot | status tags plus drift test, docs in the same commit |
| Rewrite churn | no new architecture before M3 is used live |

## Definition of done for any step

Test written first and passing; `fmt`, `clippy`, `cargo test`, `node --test` green;
`DESIGN.md` status tags updated in the same commit; no TODO left that the milestone
exit check depends on.
