---
name: pulse-dev
description: How to build, test and change Pulse, the Rust stream overlay in the pulse/ folder. Use for any errand that reads or changes code under pulse/.
---

# Working on Pulse

Work from the `pulse/` folder. Read `HANDOFF.md` first, then the sections of `DESIGN.md` the errand touches.
`DESIGN.md` is the contract. If the errand contradicts it, change the design in the same pull request and say so.

## Where things are

- `crates/wire` holds topics and message bodies. `crates/core` holds the rules and `pulse.toml`.
- `crates/persona`, `crates/world` and `crates/agents` hold the features. Each is a `Node` with a `Grant`.
- `face/` is the overlay page. It is plain ES modules with no build step, at most 1,000 lines in all.

To add a feature, follow `DESIGN.md` section 6 step by step. A new message needs a row in its node table, or a
test fails.

## Before you commit

Run all of these from `pulse/`. All must pass.

```
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace --locked
node --test face/*.test.mjs
```

If a tool is missing in the sandbox and cannot be installed, say in the pull request which checks did not run.
After changing a type in `crates/wire`, run `BLESS=1 cargo test -p pulse-wire --test schema` and commit the result.

## Commits and the pull request

- One behaviour per commit, named `type(scope): what`. Tests and docs go in the same commit.
- Prefer the smallest change that does the errand. Leave unrelated code alone.
- In the pull request, say what changes for the streamer, how you tested it, and what only a live stream can check.
- Changes to the picture need the owner's eyes. Add a line for them to `docs/CHECKS.md`.
