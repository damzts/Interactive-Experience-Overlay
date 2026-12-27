# Start

You need [Rust](https://rustup.rs), and OBS for a stream. The voices and the mic that come with Pulse need Windows. Run everything from the `pulse` folder.

## See it first

```
cargo run --release -p pulse-hub -- --demo
```

Open `http://127.0.0.1:7777` in a browser. Made-up viewers chat, vote and raid. It connects to nothing and costs nothing.

## Run it on your stream

1. Copy `pulse.example.toml` to `pulse.toml`, and set `channel` under `[twitch]`.
2. Run `cargo run --release -p pulse-hub`. This program is **the hub**. Its window tells you what goes on.
3. In OBS, add a **Browser** source with the URL `http://127.0.0.1:7777`, and the width and height of your canvas.

You now have chat on screen, votes, hints, and a persona who reads chat, thanks people and talks when it is quiet. She has captions and no voice yet. It needs no key and costs nothing.

## Turn on more

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, and restart the hub.

| Part | You get | Add | It needs |
|---|---|---|---|
| **Inputs** | Twitch chat and events | `[twitch]` | |
| | Your mic | `[mic]` | a setup script |
| | A program of your own | `[[pass]]` | the program |
| **Rules** | Something happens when something else does | `[[when]]` | |
| **Claude** | A character | `[persona.<id>]` | |
| | A voice for it | `[persona.<id>.voice]` | a setup script |
| | Chat read aloud | `[reader]` | `[twitch]` |
| | Lines when it is quiet | `[idle]` | |
| | Thanks for subs, gifts and raids | `[events]` | `[twitch]` |
| | Answers for you, and for viewers who say a name | `[responder]` | `[claude]` |
| | Recaps, and a memory of earlier streams | `[digest]` | `[claude]`, `[twitch]` |
| | A job on your repository, on your API key | `[session]` | `[claude]`, `[github]`, `[agents]` |
| | The same on your Claude subscription | `[task]` | `[github]` |
| **World** | Chat on screen | `[chat]` | `[twitch]` |
| | Votes | `[vote]` | `[twitch]` |
| | Hints for viewers | `[hints]` | `[twitch]` |
| | A window with the viewer's question | `[desk]` | `[responder]` |
| | What Claude does, on screen | `[backstage]` | another feature with Claude |

`[reader]`, `[idle]`, `[vote]` and `[hints]` act on a command. The example has a `[[when]]` for each that makes it happen by itself.

Whatever talks needs a persona, and so do your mic and your commands. The example has one.

**A voice.** Run `powershell -ExecutionPolicy Bypass -File setup-voice.ps1` once, then add:

```toml
[persona.ene.voice]
engine = "supertonic"
voice = 1
```

**Your mic.** Run `powershell -ExecutionPolicy Bypass -File setup-whisper.ps1` once, then add this, put on headphones, and say "Ene, how are you?". For an answer you also need `[responder]`.

```toml
[mic]
engine = "whisper"
```

**Claude.** In the [Claude Console](https://platform.claude.com), add credit and make a key. Set a limit for the day with it:

```toml
[claude]
api_key = "sk-ant-..."
max_usd_per_day = 3.0

[responder]
```

**The look:** open `http://127.0.0.1:7777/edit`. There you pick a theme, and arrange what is on screen with the mouse.

## Before each stream

With the hub closed, run `cargo run --release -p pulse-hub -- --check`. It says what is missing and what to do about it. It starts nothing and spends nothing.

## When something is wrong

| What you see | What to do |
|---|---|
| The hub does not start | The last line in its window says what to fix |
| Nothing in OBS | Open `http://127.0.0.1:7777` in a browser on the same PC. An empty page is normal while nobody writes or talks |
| One thing is missing on screen | Add it to the view at `/edit`, and turn on its feature in `pulse.toml` |
| Everything is there twice, or sounds twice | Use one source with everything, or one for each component, and not both |
| Nobody spoke, or answers stopped | Look in `cache/pulse.log`. It says why a line was dropped or a message got no answer, such as a limit that is reached |
| Captions and no sound | Turn on the Browser Source in OBS. The hub's window says why a line has no voice |

- **To see what happens,** start Pulse with `--watch`. The window shows what is said, by whom, and what caused it: `room.heat (thermometer) > stage.put (rules)`. Add a topic, such as
  `--watch room.*`, to see also what is in it.
- **During a stream,** `http://127.0.0.1:7777/healthz` on the same PC says under `down` what is wrong with a part, and under `refused` how often the hub refused what it said.
- **If a program of yours is refused,** the hub's window says once why.
- **After a stream,** read `cache/pulse.log`, and `cache/pulse.old.log` for the run before. No chat, no names and nothing you said is in them.
