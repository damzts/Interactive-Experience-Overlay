# Assumptions

One line each: question, choice, why.

- Which commit trailer? Claude, not the Copilot line in `HANDOFF.md`, because Copilot did not write the code.
- What line width? `max_width = 120` in `rustfmt.toml`, so the scaffold passed its own format gate.
- Which step first, 1.1 or 1.4? 1.4, because per-session queues are what 1.1 to 1.7 attach to.
- `insta` snapshots or shared fixtures for golden frames? `fixtures/frames.json`, because Rust and the face read the same file.
- Is the face pass injected into the page or fetched? Fetched before each join, so a restarted hub needs no page reload.
- Do persona topics carry an id, and must a reserved topic have a sayer? No id, and at most one sayer.
