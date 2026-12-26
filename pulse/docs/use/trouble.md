# When something is wrong

| What you see | What to do |
|---|---|
| The hub does not start | The last line in its window says what to fix |
| Nothing in OBS | Open `http://127.0.0.1:7777` in a browser on the same PC. An empty page is normal while nobody writes or talks |
| One thing is missing on screen | Turn on its table in `world.toml`, and its feature in `pulse.toml` |
| Everything is there twice, or sounds twice | Use one source with everything, or one for each component, and not both |
| No chat arrives | Check the spelling of `channel`. Pulse cannot tell that a channel does not exist |
| Nobody spoke | Look in `cache/pulse.log`. It says why a line was dropped or a message got no answer |
| Captions and no sound | Turn on the Browser Source in OBS. The hub's window says why a line has no voice |
| A persona does not react to its name | Find `mic heard` in the hub's window, and add that spelling to `heard_as` |
| A program of yours shows nothing | Have it print each `nope`, which says what was refused. Then check that a table in `world.toml` draws the `kind` that it says |
| A program of yours starts again and again | The hub's window says `stopped, starting it again`, with its name and why |
| Answers stopped | A limit is reached. The log names it. Raise it and restart, or wait |

**Where to look**

- **Something does not arrive:** start Pulse with `--watch`. The window shows what is said, by whom, and what caused it: `door.hello (door) > stage.put (rules)`. Add a
  topic, such as `--watch room.*`, to see also what is in it. None of it is kept.
- **Before a stream:** `cargo run --release -p pulse-hub -- --check`, with the hub closed. It starts nothing and spends nothing.
- **During a stream:** `http://127.0.0.1:7777/healthz` on the same PC. `down` says what is wrong with a part, and
  `refused` how often the hub refused what it said.
- **After a stream:** `cache/pulse.log`, and `cache/pulse.old.log` for the run before. No chat, no names and nothing you said is in them.
