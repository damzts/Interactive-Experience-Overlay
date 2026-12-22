# Manual checks

These need OBS or a real stream. M2 does not start until the M1 exit check passes (`PLAN.md`).

## Setup (PowerShell, from `pulse\`)

1. Copy `pulse.example.toml` to `pulse.toml`. Replace the `twitch` key with any long random string (not your Twitch stream key) set `channel` under `[twitch]`, and set `user_id` to your numeric Twitch id.
2. Run `cargo run --release -p pulse-hub`. It starts the Twitch node too. Restart it after editing `pulse.toml`.
3. In OBS add a Browser Source at `http://127.0.0.1:7777/`, sized to the canvas.

## OBS spike (step 1.14, about one hour)

Write the answers into `DESIGN.v2.md` section 9.

- [x] The background is transparent over a game or camera source.
- [ ] "Refresh cache of current page" brings the wall back.
- [ ] OBS remote DevTools can attach to the source and the console has no errors.
- [ ] A test `<audio>` element autoplays in the Browser Source (needed before M4).

## M1 exit check (two-hour real stream)

- [ ] Chat shows on the overlay, at most 8 lines, and each leaves after about 8 s.
- [ ] Stop the hub (Ctrl+C) and start it again. The overlay recovers with no OBS refresh.
- [ ] With `twitch` removed from `nodes` and run in its own terminal, stop it and start it again. Chat resumes.
- [ ] Refresh the OBS source. No stuck prop and no flicker.
- [ ] No manual restart was needed in two hours.
- [ ] `http://127.0.0.1:7777/healthz` shows small `queued` numbers at the end.

## M0 exit check

- [ ] Push the branch and confirm `.github/workflows` is green on Linux and Windows.


## M2 exit check (on a stream, after M1 passes)

Your `pulse.toml` needs the `[persona]` section, the three persona nodes in `nodes` and their passes. Copy them from `pulse.example.toml`.

- [ ] Type `!say hello`. A caption and the avatar appear, then clear by themselves.
- [ ] Type a long `!say`, then `!shush`. Both vanish at once.
- [ ] A viewer (not you) types `!say hi`. Nothing speaks. It still shows on the chat wall.

## M3 exit check (on a stream)

- [ ] Leave chat quiet for 90 s. The persona says a line from `phrasebook.toml`.
- [ ] A viewer writes. Within a few seconds she reads it unasked, without links or @mentions. Your own messages are not read.
- [ ] Over a whole stream the persona never answers itself or repeats in a loop.

The plan says to stop here and use the foundation for several streams before M4.

## M4 check (voice, in OBS)

- [ ] In the Browser Source properties tick "Control audio via OBS", then refresh the source.
- [ ] In Advanced Audio Properties set it to "Monitor and Output" so you hear it too.
- [ ] `!say hello`. You hear it, and it is in the recording or stream audio.
- [ ] `!shush` in the middle of a long line stops the sound at once.
- [ ] Words you never want spoken are in `[persona] deny`.

## M5 check (world, on a stream)

- [ ] Motes drift over the game without getting in the way, and more of them when chat is lively.
- [ ] Each chat message gives a small pulse on the right edge.
- [ ] Too much? Remove `ambiance` or `lens` from `nodes` and restart.

## M6 check (chat digest, costs money)

- [ ] Paste a key into `api_key` under `[claude]` in `pulse.toml`, remove the `#`, restart.
- [ ] Type a few chat lines, then `!digest`. Ene says "Chat recap: ..." within a few seconds.
- [ ] The hub log shows `digest spend` with the amount so far.

## M7 check (replies, costs money)

- [ ] Add `"responder"` to `nodes` in `pulse.toml` and restart.
- [ ] A viewer types `ene how are you`. Within a few seconds she answers, starting with their name.
- [ ] A second message right away gets no answer (30 seconds between replies).

## M8 check (mic)

- [ ] Add `"host-mic"` to `nodes` in `pulse.toml` and restart. The log says `hold F9 and speak`.
- [ ] After each press the log shows `mic heard` with what it understood.
- [ ] While Ene is talking, hold F9 and say "shush". She stops.
- [ ] Hold F9 and say "clear chat". The chat lines disappear.
- [ ] Hold F9, ask her something, release. She answers (needs "responder" and a key).
- [ ] Talk without holding F9. Nothing happens.
- [ ] F9 works while your game has the focus.

## M9: errands (not run against the real service)

1. Set `[errand]` in `pulse.toml`, protect the main branches, restart the hub.
2. Type `!errand add a line to pulse/README.md saying errands work`. Ene says it is ready, and the
   hub's window shows the goal and a code. Nothing has started.
3. Type `!confirm <code>`. The window shows a link to the session.
4. A pull request from `errand/...` appears, and Ene says the errand is done.
5. Start another and `!cancel` it.
