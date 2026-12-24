# When something is wrong

- **The hub does not start.** Something is missing or misspelled, and the last line in its window says what to fix.
- **Before a stream**, close the hub and run `cargo run --release -p pulse-hub -- --check`. It looks for everything that your
  tables need: pictures, phrasebook, programs, scripts, keys and the port. It prints a line for each, and what to do if one is
  broken. It starts nothing and spends nothing. It asks only GitHub, so it cannot tell whether another key is accepted or a
  channel exists.
- **Nobody spoke.** `cache/pulse.log` has the reasons and warnings of this run, and `cache/pulse.old.log` those of the one
  before. They say why a message got no answer or a line was dropped. No chat, no names and nothing you said is in them.
- **Something seems dead during a stream.** Open `http://127.0.0.1:7777/healthz` on the same PC. Under `parts`, `down` says what
  is wrong with Twitch, a voice, the mic or any other part, and `stops` how often it happened. Viewers never see it.
- **One feature does not work.** "If it does not work" on its page says what you may see and what to do.
