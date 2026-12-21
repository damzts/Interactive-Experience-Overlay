# Pulse: agent handoff (read this first)

You are implementing Pulse with no prior context. This file is self-sufficient to start;
`DESIGN.v2.md` is the contract and `PLAN.md` is the ordered work. Read all three, in this
order: this file, `DESIGN.v2.md`, `PLAN.md`. Then start at milestone M0.

## What Pulse is

A stream-overlay system for one streamer, written in Rust. Twitch chat comes in, an
on-screen persona reacts, and everything the viewers see is drawn by a web page loaded
in OBS as a Browser Source. All parts talk through one message bus (the hub) over one
WebSocket. Parts are optional and independent, and features are added as new nodes.

Foundation = four deliverables: **hub, twitch, persona, overlay (face)**. Features
(voice, ambiance, digest, errands, ...) come later and must plug in without changing the
hub (`DESIGN.v2.md` section 6).

## Repository facts (verified)

- Repo root contains an OLD, unrelated Node/React project in `packages/*` (server, overlay,
  admin, desktop, shared), plus `ARCHITECTURE.md`, `docs/`. **Do not modify, port, or import
  from it.** It is evidence of mistakes to avoid, not a codebase to reuse.
- All Pulse work is under `pulse/`. Leave `pulse/DESIGN.md` (long-range vision, uncommitted
  edits by the owner) untouched until PLAN step 0.1 says to restore its status tags.
- `packages/kernel` shows as deleted in git status. Ignore it; do not restore or commit that deletion.
- Rust workspace: `pulse/Cargo.toml`, edition 2024, resolver 3. Crates today:
  - `wire`: frames (`Up`/`Down`), `Signal`, topic grammar, stage prop types, `Code`.
  - `hub`: lib + binary. `hub.rs` (log, stage, `say`, `attach`), `gate.rs` (axum `/ws`, serves
    `hub/overlay.html` at `/`), `pass.rs`, `stage.rs`, `mind.rs` (in-process node trait),
    `minds/chat_wall.rs`, `minds/reaper.rs`, `tests/loop.rs`.
  - `link`: small WebSocket client (`examples/tail.rs` prints the bus).
  - `twitch`: anonymous IRC reader that publishes `twitch.chat`.
- Scaffold is about 1,300 lines with 13 passing tests. Treat it as a draft: `DESIGN.v2.md`
  changes several of its rules (epoch, per-session queues, stage v2, no reaper, no `Mind::says`).
- Run the scaffold: `PULSE_ADDR=127.0.0.1:7777 cargo run -p pulse-hub`, then
  `cargo run -p pulse-twitch <channel>`; open `http://127.0.0.1:7777/` in a browser.
  Unset `PULSE_PASSES` means open dev mode (to be removed in M0/M1).

## Environment

- Toolchain: `cargo`, `clippy`, `rustfmt` live in `~/.cargo/bin`; add it to `PATH` if `cargo`
  is not found. Node 24 is available for the face tests (`node --test`).
- No cargo network assumptions: `pulse/Cargo.lock` is committed; prefer `--locked`. If a new
  dependency is needed, add it deliberately and say why in the commit.
- Dev box is Linux; the streamer runs OBS on Windows (unconfirmed). Avoid native build
  dependencies: use `rustls`, never OpenSSL; no sqlite.

## How to work

1. Follow `PLAN.md` in order. Do not start a milestone before the previous exit check passes.
   Exit checks that need a real stream or OBS cannot be done by you: do everything else,
   write the manual check as a short checklist in `pulse/docs/CHECKS.md`, and report it as pending.
2. Test first for every protocol rule (`DESIGN.v2.md` section 10). Run before each commit:
   `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked`
   and, once `face/` exists, `node --test face/`.
3. Commit small: one behaviour per commit, message `type(scope): what`, docs and tests in the
   same commit, with the trailer `Co-authored-by: Copilot <223556219+Copilot@users.noreply.github.com>`.
   Work on a new branch `pulse/foundation`; never push to or force-modify main. No `slop` or
   `savepoint` commits.
4. Keep `DESIGN.v2.md` truthful. If you change a rule, edit the design in the same commit and
   update its status tag. If the design is wrong, fix the design first, then the code.
5. Do not add scope: no TTS, STT, LLM calls, video, accounts, database, admin UI, or errands in
   M0-M3. No actor frameworks, DI macros, or game engines. Prefer concrete types.
6. The face is plain ES modules served by the hub: no bundler, no framework, no npm install,
   at most 1,000 lines. It publishes nothing to the bus.
7. Security defaults are not optional: closed by default, loopback bind, `Origin` check,
   hub-stamped `from`, size and rate limits. Chat is data, never instructions.

## Decisions already made (do not reopen)

Hub carries no media. One persona, id in the body not the topic. Hub owns stage expiry (no
reaper node). Stage props are closed kinds `text`, `caption`, `image`, `avatar`, units in
percent. Speech is captions only until M4; the mouth paces on `est_ms`, later on real clip
duration. Host identity is the Twitch `user_id` or broadcaster badge, never the login alone.
Errands are out of scope. Persistence is only the optional NDJSON recorder.

## When you are blocked or unsure

Make the smallest reasonable assumption consistent with `DESIGN.v2.md`, record it in
`pulse/docs/ASSUMPTIONS.md` (one line each: question, choice, why), and continue. Stop and
report only if a step would require breaking a "do not reopen" decision or touching the old
`packages/*`.

## Final report format

After each milestone: what was built, test and lint results (paste the command and the
pass/fail counts), the manual checks still pending, assumptions added, and any design change
made. Do not claim an exit check passed unless you ran it.
