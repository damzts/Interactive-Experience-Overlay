# Assumptions

One line each: question, choice, why.

- Which commit trailer? Claude, not the Copilot line in `HANDOFF.md`, because Copilot did not write the code.
- What line width? `max_width = 120` in `rustfmt.toml`, so the scaffold passed its own format gate.
- Which step first, 1.1 or 1.4? 1.4, because per-session queues are what 1.1 to 1.7 attach to.
- `insta` snapshots or shared fixtures for golden frames? `fixtures/frames.json`, because Rust and the face read the same file.
- Is the face pass injected into the page or fetched? Fetched before each join, so a restarted hub needs no page reload.
- Do persona topics carry an id, and must a reserved topic have a sayer? No id, and at most one sayer.
- What kind is the host's `!say`? `attention` from source `host`, with no rate limit, because the host's own words come first.
- Is the avatar always visible? No, only while a line is up, so nothing can stay stuck on screen.
- Should the chat wall hide `!commands`? Not decided, so they still show, as before.
- Which node says idle lines? A new `idle` node, so the phrasebook stays out of the mouth.
- Does `!read` read the host's own messages? No, only viewers'.
- Is reading every Nth message on by default? No (`read_every = 0`), so nothing from chat is said unasked until the owner turns it on.
- What does a replay play? Only `stage.*`, which is what viewers saw, so no node has to run again.
