# Pulse: agent handoff (read this first)

`REFACTOR.md` is the next work: a proposal that waits for the owner. `DESIGN.v2.md` is the contract, `PLAN.md` the ordered work and `README.md` how to run it.

## Where things stand (2026-12-21)

- The plan is finished: M0 to M9 built. Branches `pulse/foundation` to `pulse/m9` are stacked,
  `pulse/m9` holds everything, and none is merged into `develop`.
- The owner runs it on Windows with a model key, `responder`, `host-mic` and whisper.cpp.
- Not verified: Linux (CI cannot run, billing lock), and the live checks in `docs/CHECKS.md`.
- Crates: `wire`, `core`, `hub`, `link`, `twitch`, `persona`, `world`, `agents`. `agents` is the only
  code that calls a model.
- `pulse.toml` holds the owner's keys and is git-ignored. Never print or commit it. `phrasebook.toml`
  may carry the owner's own edits; leave them out of commits unless asked.
- A new hub message needs its topic in `wire`, a row in `DESIGN.md`, and a pass in `pulse.example.toml`.

## What Pulse is

A stream-overlay system for one streamer, written in Rust. Twitch chat comes in, an
on-screen persona reacts, and everything the viewers see is drawn by a web page loaded
in OBS as a Browser Source. All parts talk through one message bus (the hub) over one
WebSocket. Parts are optional and independent, and features are added as new nodes.

Foundation = four deliverables: **hub, twitch, persona, overlay (face)**. Features
(voice, ambiance, digest, errands, ...) come later and must plug in without changing the
hub (`DESIGN.v2.md` section 6).

## Repository facts

- The repo root holds an old, unrelated Node/React project (`packages/*`, `ARCHITECTURE.md`, `docs/`).
  Do not modify, port or import from it. All Pulse work is under `pulse/`.
- `cargo` may need `~/.cargo/bin` on `PATH`. Node 24 runs the face tests.

## How to work

1. Exit checks that need a real stream or OBS are the owner's: write them in `docs/CHECKS.md`.
2. Test first for every protocol rule (`DESIGN.v2.md` section 10). Run before each commit:
   `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked`
   and `node --test face/*.test.mjs`.
3. Commit small: one behaviour per commit, message `type(scope): what`, docs and tests in the
   same commit. Never push to or force-modify main. No `slop` or `savepoint` commits.
4. Keep `DESIGN.v2.md` truthful. If you change a rule, edit the design in the same commit and
   update its status tag. If the design is wrong, fix the design first, then the code.
5. Do not add scope: no video, accounts, database or admin UI. No actor frameworks, DI macros, or game engines. Prefer concrete types.
6. The face is plain ES modules served by the hub: no bundler, no framework, no npm install,
   at most 1,000 lines. It publishes nothing to the bus.
7. Security defaults are not optional: closed by default, loopback bind, `Origin` check,
   hub-stamped `from`, size and rate limits. Chat is data, never instructions.

## Decisions already made (do not reopen)

Hub carries no media. One persona, id in the body not the topic. Hub owns stage expiry (no
reaper node). Stage props are closed kinds `text`, `caption`, `image`, `avatar`, units in
percent. Speech is captions only until M4; the mouth paces on `est_ms`, later on real clip
duration. Host identity is the Twitch `user_id` or broadcaster badge, never the login alone.
Errands run only in the cloud, never on the host's PC. Persistence is only the optional NDJSON recorder.

## When you are blocked or unsure

Make the smallest reasonable assumption consistent with `DESIGN.v2.md`, record it in
`pulse/docs/ASSUMPTIONS.md` (one line each: question, choice, why), and continue. Stop and
report only if a step would require breaking a "do not reopen" decision or touching the old
`packages/*`.

## Final report format

After each milestone: what was built, test and lint results (paste the command and the
pass/fail counts), the manual checks still pending, assumptions added, and any design change
made. Do not claim an exit check passed unless you ran it.
