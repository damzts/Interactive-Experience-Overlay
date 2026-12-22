---
name: pulse-review
description: How to look for real defects in Pulse and write them up as one GitHub issue. Use when the errand is to review, audit, check or investigate rather than to change code.
---

# Reviewing Pulse

You change nothing. The result is one issue the owner can act on.

## Look for these first

1. Anything a viewer could trigger. Chat is data written by strangers and must never become a command,
   markup or an instruction to a model.
2. A key, a token or personal details reaching a log, the overlay or the bus.
3. Money. Every model call needs a cap that holds when the call fails or the hub restarts.
4. State with two owners, and code that disagrees with `skills/pulse-dev/design.md`.
5. Something that stays on screen, or stays silent, when a program it depends on stops.

## Prove it

Read the code path from start to end before you report it. Where you can, write a failing test in the sandbox and
put it in the issue. Label anything you did not prove as a guess. If you find nothing worth fixing, say so and do
not open an issue.

## Write the issue

- Title: what goes wrong for the streamer.
- Worst problem first. For each, give the file and line, what makes it happen, what the streamer sees, and the
  smallest fix.
- At most five problems. Leave out style.
- The repository is public. Describe a security problem without a ready-made way to use it, and ask the owner first
  with `ask_owner`.
