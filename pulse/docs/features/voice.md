# Voices

`[persona.<id>.voice]` makes a persona speak its captions aloud. A persona without one sounds like `main`, and if nobody has a
voice there are only captions. Two engines come with Pulse. Both speak Spanish and English, chosen for each line:

| `engine` | Is | Runs on | Voices | Download |
|---|---|---|---|---|
| `"supertonic"` | Supertonic 3 | the processor | 10 | 170 MB |
| `"nemo"` | MagpieTTS in NVIDIA's NeMo-Speech.cpp, which can also [hear you](mic.md) | an NVIDIA card or the processor | Aria, Jason, John, Leo and Sofia | 1.7 GB, or 1.2 GB for the processor |

[Any other engine](#a-program-of-your-own) fits too.

## What runs it

`voice` hears each line that a persona starts to say. It runs that persona's program to make a clip, and tells the
overlay to play it. It keeps clips in `cache/voice` for the next time, up to 200 MB. Sound comes only from the page in OBS that
[shows them](../overlay.md#one-source-for-each-component).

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

| Setting | Default | Does |
|---|---|---|
| `engine` | none, set this or `command` | `"supertonic"` or `"nemo"` |
| `device` | the card if NeMo is set up for it | `"gpu"` or `"cpu"`, as for [the mic](mic.md#graphics-card-or-processor). Supertonic runs only on the processor |
| `voice` | the first | For Supertonic a number from 0 to 9, where 0 to 4 are the higher ones. For NeMo a name, like `"Sofia"`. The hub's window lists them when it starts |
| `pitch` | `0` | Supertonic only. -12 to 12, higher is higher. Spanish gets hard to follow from 5 up |
| `robot` | `0` | 0 to 1, how much it sounds like a machine. 0 is a person |
| `speed` | `1.05` | Supertonic only. 0.5 to 2, higher is faster |
| `steps` | `3` | Supertonic only. 1 to 50. 5 is cleaner and takes half as long again. With 2 it loses words |
| `threads` | `4` | Supertonic only. 2 takes half as much of the processor, and up to a third longer. More than 4 was not faster |
| `command` | none | In place of `engine`, a program that speaks a line, and its arguments. `{out}` becomes the file to write |
| `server` | none | A program that stays running for `command` to ask. The hub starts it again if it stops, or if three lines in a row get no clip |
| `volume` | `1.0` | How loud the overlay plays it, from `0`, which is silent, to `1`, which is as loud as the voice is |

To hear all ten voices of Supertonic, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples` and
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

| Add to `neural-voice.ps1` | Does |
|---|---|
| `"-Language", "en"` | For lines too short to tell. An `engine` takes it from `languages` of the persona |
| `"-Port", "7792"` | Each voice needs its own, also in `command` |

## If it does not work

| What you see | What to do |
|---|---|
| `a line was not voiced` in the hub's window | The reason is on the same line. The captions still show |
| `nobody can hear her` in the hub's window | Turn on the Browser Source in OBS with the whole overlay, or the one with `?area=persona` |
| `run setup-voice.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Do step 1 above |
| `there is no voice` | NeMo has none with that name. The same line lists those it has |
| `--check` says that `command` needs `{out}` | Write `{out}` where the program takes the file |

## Why

- **No voice is on in the example**, because each engine needs a setup script. The one of Windows needed none, but it sounded like a
  screen reader and spoke one language for each voice, so it is gone.
- **Supertonic** is there for every PC, because it is fast on the processor and speaks both languages. Kokoro took 7 seconds for a line, Piper has no voice for both languages, and the larger models
  need the graphics card of the game.
- **Programs, not libraries.** Any engine can be used without a change in Pulse.
- **When a server counts as hung.** After three lines in a row without a clip. A line has 15 seconds. Lines that were cut do not count,
  nor clips that were kept, nor lines from the first 30 seconds, when it may still load. Supertonic was ready in 1.5 to 1.7
  seconds on one PC. A bigger model may take longer, so the 30 seconds double up to 5 minutes until it makes a clip.
- **`volume` belongs to the overlay** and not to the clip, so a new one needs no new clips.
- **NeMo is for speed.** On an RTX 5070 a line of 5 seconds took 0.13 s, and the first one after a start 0.56 s. On the
  processor (Ryzen 7 5700X) it took about 3 s, so Supertonic is the better one there.
- **NeMo has no `speed` and no `pitch`.** Its server speaks only at one speed, and our way to a higher voice needs another one.
- **Pulse has no list of NeMo's voices.** It asks the server, so a model with more of them needs no change. NVIDIA's own service has more
  than the model that can be downloaded.
- **Kept clips have no setting.** A deleted one is made again in half a second.
- **Sound comes from one page**, the one in OBS or one opened with `?audio`, so that you do not hear it twice.
