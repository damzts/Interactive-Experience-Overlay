# Voices

`[persona.<id>.voice]` makes a persona speak its captions aloud. A persona without one sounds like `main`, and if nobody has a
voice there are only captions. Two engines come with Pulse. Both speak Spanish and English, chosen for each line:

| `engine` | Is | Runs on | Voices | Download |
|---|---|---|---|---|
| `"supertonic"` | Supertonic 3 | the processor | 10 | 170 MB |
| `"nemo"` | MagpieTTS in NVIDIA's NeMo-Speech.cpp, which can also [hear you](mic.md) | an NVIDIA card or the processor | Aria, Jason, John, Leo and Sofia | 1.7 GB, or 1.2 GB for the processor |

[Any other engine](#a-program-of-your-own) fits too.

Sound comes only from the page in OBS that [shows them](overlay.md#one-source-for-each-component). Clips are kept in `cache/voice` for
the next time, up to [a size](system.md) that you can change. That includes lines that quote chat, so delete the folder if you do not want to keep them.

## What it needs

[A persona](persona.md), and Windows for the two engines that come with Pulse.

## Set it up

1. Run `powershell -ExecutionPolicy Bypass -File setup-voice.ps1` once for Supertonic, or the same with `setup-nemo.ps1`.
2. In `pulse.toml`, write one of these:

   ```toml
   [persona.ene.voice]
   engine = "supertonic"
   voice = 1
   pitch = 3
   robot = 0.6
   ```

   ```toml
   [persona.ene.voice]
   engine = "nemo"
   device = "gpu"       # or "cpu"
   voice = "Sofia"
   ```

3. Restart the hub. Its window says `the neural voice is ready`, or `NeMo is ready`.

`"natural"` is the old name of `"supertonic"` and still works.

The licence of Supertonic lets you earn money with it, but you must say that it is machine-made, so
write it in your channel's description.

## Settings

They are under `[persona.<id>.voice]` in [`pulse.toml`](settings.md#pulsetoml).

To hear all voices of Supertonic, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples` and
open that folder.

### One voice is louder than the others

Turn the loud one down:

```toml
[persona.ene.voice]
volume = 0.6
```

Restart the hub after that. No voice can be louder than it was made, so if all are too quiet now, raise the Browser Source in the
mixer of OBS. A new `volume` also holds for the clips that are kept already. A persona without a voice of its own has the one of
`main`, with the same `volume`. The line of [the world](world.md) shakes as much as before.

### Several voices

Give each persona its own table, like `[persona.shintaro.voice]`. Each of these tables with Supertonic starts a program
of its own, on its own port from 7791 up, which loads the model again and takes 400 MB of memory. A persona without a table uses the
program of `main`. NeMo speaks for all of them with one.

### A program of your own

Any engine fits if a program can read a line on stdin and write a WAV file to `{out}`. If its model is slow to load, start it with
`server` and let `command` ask it. These are the lines that a voice of Supertonic stands for. Write them out to change more:

```toml
[persona.ene.voice]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "1", "-Port", "7791"]
command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7791/"]
```

The first lines of `neural-voice.ps1` list what else you can add. Each voice needs a port of its own, also in `command`.

## If it does not work

| What you see | What to do |
|---|---|
| `a line was not voiced` in the hub's window | The reason is on the same line. The captions still show |
| `nobody can hear her` in the hub's window | Turn on the Browser Source in OBS with the whole overlay, or the one with `?area=persona` |
| `run setup-voice.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Do step 1 above |
| `there is no voice` | NeMo has none with that name. The same line lists those it has |
| `--check` says that `command` needs `{out}` | Write `{out}` where the program takes the file |

---

How it works inside: [Speaking](../developer/speaking.md#voices).
