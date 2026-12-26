# Turn things on

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, and restart the hub.

## Free

| You get | Add | It needs |
|---|---|---|
| Chat on screen | `[chat]` | `[twitch]` |
| Chat read aloud | `[reader]` | `[twitch]` |
| Talk when it is quiet | `[idle]` | |
| Thanks for subs, gifts and raids | `[events]` | `[twitch]` |
| Votes | `[vote]` | `[twitch]` |
| Hints for viewers | `[hints]` | `[twitch]` |
| A program of your own joins | `[[pass]]` | the program |
| Something happens when something else does | `[[when]]` | |
| Your own character | `[persona.<id>]` | |
| A voice | `[persona.<id>.voice]` | a setup script |
| Your mic | `[mic]` | a setup script |

**What happens by itself** is a rule. `[reader]`, `[idle]`, `[vote]` and `[hints]` wait for `!read`, `!idle`, `!vote` and `!hint`, and the example has a `[[when]]` for each that types it for you.

**A voice.** Run `powershell -ExecutionPolicy Bypass -File setup-voice.ps1` once, then add:

```toml
[persona.ene.voice]
engine = "supertonic"
voice = 1
```

**Your mic.** Run `powershell -ExecutionPolicy Bypass -File setup-whisper.ps1` once, then add this, put on headphones, and say "Ene, how are you?":

```toml
[mic]
engine = "whisper"
```

**With an NVIDIA card**, `setup-nemo.ps1` gets one faster engine for both. Then write `engine = "nemo"`.

Whatever talks needs a persona, and so does the mic. The example has one.

## With a Claude API key. Costs money

All of these use `[claude]`. In the [Claude Console](https://platform.claude.com), add credit and make a key. Set a limit for the day with it:

```toml
[claude]
api_key = "sk-ant-..."
max_usd_per_day = 3.0
```

| You get | Add | It needs |
|---|---|---|
| Answers for you, and for viewers who say a name | `[responder]` | |
| Recaps of chat on `!digest`, and a memory of earlier streams | `[digest]` | `[twitch]` |
| A window with the viewer's question | `[desk]` | `[responder]` |
| What Claude does, on screen | `[backstage]` | one of the others here |

## Jobs on your GitHub repository

Claude opens a pull request while you stream. `[session]` runs on your API key and `[task]` on your Claude subscription. Both also need `[github]`, and `[agents]` says who does them.
The steps are in [Jobs](../features/jobs.md).

## What it looks like

In `world.toml`, put `theme = "signal-ghost"` above the first `[table]`. Others are `plain`, `amber-terminal` and `frutiger-aero`. Each part of the picture is a
table there too, such as `[components.wires]`.

- A table with `draw` shows what a program of yours says, without code.
- `alone = true` takes a part off the page with everything. Only its own address, such as `http://127.0.0.1:7777/?area=chat`, still has it.
- `[components.panel]` tells the same as the wires in one panel that opens when there is news. Turn on one of the two.
- `[components.street]` is a street along the bottom edge that remembers the evening.
- `[components.flow]` is a picture of the hub: who says something, and how much.
