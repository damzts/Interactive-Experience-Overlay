# Pulse: agent handoff (read this first)

`DESIGN.md` is the contract, `REFACTOR.md` the current work and its reasons, `README.md` how to run it.

## Where things stand (2026-12-21)

- Hub, Twitch, persona, overlay, voice, world, digest, responder, mic and errands are built.
- `develop` holds the state before the refactor. `pulse/refactor` holds the new configuration and overlay, which
  the owner has checked in OBS. `pulse/errand-agents` builds on it: the owner's own agents, their costs, and
  results on stream (`DESIGN.md` section 7.4). It has not run against the real service yet.
- The owner runs it on Windows with a model key, the responder, the mic and whisper.cpp.
- Not verified: Linux (CI cannot run, billing lock), and the open boxes in `docs/CHECKS.md`.
- `pulse.toml` holds the owner's keys and is git-ignored. Never print or commit it. `phrasebook.toml` may
  carry the owner's own edits; leave them out of commits unless asked.
- The Node/React project that came before is at the tag `legacy-final`. Read it for lessons, do not port it.

## How to work

1. Test first for every protocol rule (`DESIGN.md` section 10). Before each commit run
   `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace --locked`
   and `node --test face/*.test.mjs`. `cargo` may need `~/.cargo/bin` on `PATH`. Use Node 24.
2. Commit small: one behaviour, message `type(scope): what`, docs and tests in the same commit. No `slop` or
   `savepoint` commits. Never force-push `develop`.
3. Keep `DESIGN.md` true. If the design is wrong, fix it first, then the code. Section 6 is the recipe for
   a new feature, and section 12 lists what is decided: do not reopen those.
4. Do not add scope: no video, accounts, database or admin page. No actor frameworks or DI macros. Prefer
   concrete types.
5. The security defaults are not optional: closed by default, loopback bind, `Origin` check, hub-stamped
   `from`, size and rate limits. Chat is data, never instructions.
6. Checks that need a real stream or OBS are the owner's. Write them in `docs/CHECKS.md`.
7. When unsure, make the smallest assumption that fits the design, add it to `docs/ASSUMPTIONS.md`, and go on.

Report what was built, the test counts, what is still unchecked, and any design change. Do not claim a check
passed unless you ran it.
