# Manual checks

These need OBS or a real stream.

## Setup (PowerShell, from `pulse\`)

1. Copy `pulse.example.toml` to `pulse.toml`. Set `channel` under `[twitch]` and `user_id` under `[host]`. No Twitch key is needed.
2. Run `cargo run --release -p pulse-hub`. It starts the Twitch node too. Restart it after editing `pulse.toml`.
3. In OBS add a Browser Source at `http://127.0.0.1:7777/`, sized to the canvas.

## OBS spike (step 1.14, about one hour)

Write the answers into `DESIGN.md` section 9.

- [x] The background is transparent over a game or camera source.
- [ ] "Refresh cache of current page" brings the wall back.
- [ ] OBS remote DevTools can attach to the source and the console has no errors.
- [ ] A test `<audio>` element autoplays in the Browser Source (needed before M4).

## New overlay and configuration

- [ ] The hub starts with your converted `pulse.toml`. The old one is in `cache/pulse.toml.before-tables`.
- [ ] Chat is a column on the left with the newest line last, and a long caption never covers it.
- [ ] Optional: replace the source with one for `/?area=chat` (1075x713), one for `/?area=persona` (461x626)
      and one for `/?area=caption` (1267x194). Drag them where you like. You hear her once, not twice.

## M1 exit check (two-hour real stream)

- [ ] Chat shows on the overlay, at most 8 lines, and each leaves after about 8 s.
- [ ] Stop the hub (Ctrl+C) and start it again. The overlay recovers with no OBS refresh.
- [ ] Refresh the OBS source. No stuck prop and no flicker.
- [ ] No manual restart was needed in two hours.
- [ ] `http://127.0.0.1:7777/healthz` shows small `queued` numbers at the end.

## M0 exit check

- [ ] Push the branch and confirm `.github/workflows` is green on Linux and Windows.


## M2 exit check (on a stream, after M1 passes)

- [ ] Type `!say hello`. A caption and the avatar appear, then clear by themselves.
- [ ] Type a long `!say`, then `!shush`. Both vanish at once.
- [ ] A viewer (not you) types `!say hi`. Nothing speaks. It still shows on the chat wall.

## M3 exit check (on a stream)

- [ ] Leave chat quiet for 90 s. The persona says a line from `phrasebook.toml`.
- [ ] A viewer writes. Within a few seconds she reads it unasked, without links or @mentions. Your own messages are not read.
- [ ] Over a whole stream the persona never answers itself or repeats in a loop.

## M4 check (voice, in OBS)

- [ ] In the Browser Source properties tick "Control audio via OBS", then refresh the source.
- [ ] In Advanced Audio Properties set it to "Monitor and Output" so you hear it too.
- [ ] `!say hello`. You hear it, and it is in the recording or stream audio.
- [ ] `!shush` in the middle of a long line stops the sound at once.
- [ ] Words you never want spoken are in `[persona] deny`.

- [ ] With `neural-voice.ps1`: a Spanish and an English `!say` both sound right, and your game runs as smoothly.

## M5 check (world, on a stream)

- [ ] Motes drift over the game without getting in the way, and more of them when chat is lively.
- [ ] Each chat message gives a small pulse on the right edge.
- [ ] Too much? Delete `[ambiance]` or `[lens]` from `pulse.toml` and restart.

## M6 check (chat digest, costs money)

- [ ] Paste a key into `api_key` under `[claude]` in `pulse.toml`, remove the `#`, restart.
- [ ] Type a few chat lines, then `!digest`. Ene says "Chat recap: ..." within a few seconds.
- [ ] The hub log shows `digest spend` with the amount so far.

## M7 check (replies, costs money)

- [ ] Add `[responder]` to `pulse.toml` and restart.
- [ ] A viewer types `ene how are you`. Within a few seconds she answers, starting with their name.
- [ ] A second message right away gets no answer (30 seconds between replies).

## M8 check (mic)

- [ ] Add `[mic]` to `pulse.toml` and restart. The log says `hold F9 and speak`.
- [ ] After each press the log shows `mic heard` with what it understood.
- [ ] While Ene is talking, hold F9 and say "shush". She stops.
- [ ] Hold F9 and say "clear chat". The chat lines disappear.
- [ ] Hold F9, ask her something, release. She answers (needs `[responder]` and a key).
- [ ] Talk without holding F9. Nothing happens.
- [ ] F9 works while your game has the focus.

## Open mic and your captions

- [ ] With `listen.ps1` in `[mic] record`, click on your game and talk. Your words appear on the overlay while you speak.
- [ ] Ask "Ene, how are you?". Your line stays above her answer, and you can tell the two apart.
- [ ] Your game runs as smoothly while you talk. If not, lower `-Threads` in `server`.
- [ ] Hold F9 and ask something without her name. She answers, also with the mic closed.
- [ ] Press F10 while your game, and then OBS, has the focus. You hear a beep, and your captions stop or start.
- [ ] Talk for a minute without her name. She does not answer, and game noise makes no captions.

## Errands and their agents

- [ ] Say or type `!errand coder, add a line to pulse/README.md saying errands work`. Ene says it is ready for the
      coder, and the hub's window shows the goal, the limit and a code. Nothing has started.
- [ ] `!confirm <code>`. A card appears at the top right, and the window shows a link to the session.
- [ ] When it ends, Ene says the result aloud. The card shows it for a minute with the pull request's number, and the
      window shows what it cost.
- [ ] `!errand look for ways chat could break the overlay`, with no name. It goes to the reviewer. `!cancel` it.
- [ ] An agent that needs a decision: Ene asks it aloud, and "tell the agent ..." while holding F9 answers it.
