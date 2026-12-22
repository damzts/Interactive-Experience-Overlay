# Assumptions

One line each: question, choice, why.

- What line width? `max_width = 120` in `rustfmt.toml`, so the scaffold passed its own format gate.
- `insta` snapshots or shared fixtures for golden frames? `fixtures/frames.json`, because Rust and the face read the same file.
- Is the face pass injected into the page or fetched? Fetched before each join, so a restarted hub needs no page reload.
- Do persona topics carry an id, and must a reserved topic have a sayer? No id, and at most one sayer.
- What kind is the host's `!say`? `attention` from source `host`, with no rate limit, because the host's own words come first.
- Is the avatar always visible? No, only while a line is up, so nothing can stay stuck on screen.
- Should the chat wall hide `!commands`? Not decided, so they still show, as before.
- Which node says idle lines? A new `idle` node, so the phrasebook stays out of the mouth.
- Does `!read` read the host's own messages? No, only viewers'.
- Is reading chat unasked on by default? Yes (`read_every = 1`), because the owner asked not to have to drive it.
- What does a replay play? Only `stage.*`, which is what viewers saw, so no node has to run again.
- Which voice? Windows speech (Zira) through `voice.ps1`, because it needs no download. `[voice] command` swaps it.
- Which natural voice? Supertonic 3, on the processor. Kokoro took 7 s for a line, Piper has no voice that speaks both
  languages, and the larger models (Qwen3-TTS, Chatterbox) need Python and memory on the game's graphics card.
- Which face is heard? The one inside OBS, or one opened with `?audio`, so no second pass role or URL change is needed.
- Are old clips deleted? No. `cache/voice` grows until the owner clears it.
- Does `ambiance` offer lines as the long-range design says? No, `idle` already does, so `ambiance` only draws.
- Does the lens show nodes joining and leaving? Not yet, because the hub does not publish `hub.join` or `hub.leave`.
- Are the world nodes on by default? Yes in the example, because the plan's next feature is meant to be seen.
- Which model writes the digest? `claude-opus-5-6` by default; `model` under `[digest]` or `[responder]` picks a cheaper one.
- Is the spend cap per month? No, per run of the hub, because Pulse has no database. A monthly limit
  belongs on the API workspace in the Claude Console.
- Are viewer names sent to the model? No, only message text.
- When does a recap happen by itself? Every 10 minutes, if at least 8 new fit messages arrived.
- Where does the key come from? Only `pulse.toml`. An `ANTHROPIC_API_KEY` in the environment is ignored,
  so nothing is billed without a choice made for Pulse.
- Which messages does `responder` answer? Only ones that say `ene`. Asking the model about every message
  would cost far more.
- Is `responder` on by default? No. It can spend much more than the recap, so turning it on is a choice.
- Does it remember the conversation? No, each reply sees one message.
- Is the mic muted while she speaks, as the plan says? No. You talk to her whenever you hold the key, and
  muting would drop what you said while she was reading chat. Use headphones so she is not heard back.
- With an open mic, what is meant for her? Only lines that start or end with her name. Each answer costs money,
  and "say" or "errand" are ordinary words.
- Which key opens and closes the mic? F10, next to F9. It beeps, because the overlay does not show the state.
- Are captions word by word? Nearly. The phrase so far is transcribed again and again, so a word can change
  until the pause. The model stays loaded in a server, on the processor, to leave the graphics card to the game.
- Why "clear chat" and not "clear"? Longer phrases are harder to hear by mistake.
- Can free talk be typed? Yes, `!talk how are you` in chat does the same as saying it.
- Which key? F9. Change it in `[mic] record`.
- Why two programs? So that changing the recognizer does not mean rewriting push-to-talk and recording.
  A transcriber that loads a large model loads it again at each press.
- Which Whisper setup? CPU build, so it does not compete with a game for the graphics card, the
  multilingual `base` model, and a voice detector. Without the detector it wrote words for noise.
- M9, where do errands run? Anthropic's cloud (owner's choice), with their API key and a cap of 5 USD each.
- M9, is a separate doorman needed? No. With one errand at a time there is nothing to queue.
- M9, may the agent read issues? No. The repository is public, so issues are strangers' text.
- Refactor, are keys split into their own file? No. The owner pastes them in `pulse.toml`.
- Refactor, may an errand table have an empty token? Yes. `!errand` then says what is missing, and the hub runs.
- Refactor, where does a prop without an area go? `world`, so recordings made before areas still replay.
- Refactor, is `look.css` built? No. `?area=` moves things, and nobody asked for other colours yet.
- Errands, who chooses the agent? The host by name, or else Haiku by the descriptions, before the code. It costs well under a cent.
- Errands, does the card show the cost? Only if viewers may follow Claude. Otherwise money stays in the hub's window.
- Errands, what is a day? The last 24 hours, so no time zone is needed. The default limit is 10 USD.
- Errands, may several agents work on one errand? No. One agent, one errand at a time.
- Backstage, may viewers see money? Yes, if the owner adds `[backstage]`, because they asked for usage on stream.
  Without the table it stays in the hub's window.
- Backstage, does it need `[persona]` or a key? No. Alone it shows nothing and does no harm.
- Backstage, from when does it count? The start of the hub, in memory. It is about this stream, not a bill.
- Backstage, is an errand with `on_stream = false` counted? Yes. The totals say nothing about the job.
- Backstage, what does a tiny or unknown cost look like? `under $0.01`, or no dollars at all for zero. `$0.00` would say it was free.
- Backstage, how are tokens shortened? Cut to one decimal, never rounded up, so `999,999` is `999.9k`.
- Backstage, which cards give way on a full board? Thinking cards share a row and show two lines, because the errand stays longer.
