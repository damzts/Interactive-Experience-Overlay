# Voices

`[persona.<id>.voice]` makes a persona speak its captions aloud. A persona without one sounds like `main`, and if nobody has a
voice there are only captions. Two voices come with Pulse:

| | Windows speech, `voice.ps1` | Natural voice, `neural-voice.ps1` |
|---|---|---|
| Sounds like | a screen reader | a person |
| Languages | one for each voice | Spanish and English, chosen for each line |
| Needs | nothing | `setup-voice.ps1` once, 170 MB on disk and 400 MB of memory |
| Time to speak a line | 0.4 s | 0.2 to 0.5 s, on 4 threads of the processor |

Any other engine fits if a program can read a line on stdin and write a WAV file to `{out}`. If its model is slow to
load, start it with `server` and let `command` ask it.

## What runs it

`voice` hears each line that a persona starts to say. It runs that persona's program to make a clip, and tells the
overlay to play it. It keeps clips in `cache/voice` for the next time, up to 200 MB. Sound comes only from the page in OBS that
[shows them](../overlay.md#one-source-for-each-component).

## What it needs

[A persona](persona.md), and Windows for the two voices that come with Pulse.

## Set it up

`pulse.example.toml` turns Windows speech on for Ene. For the natural voice:

1. Run `powershell -ExecutionPolicy Bypass -File setup-voice.ps1` once.
2. In `pulse.toml`, replace what is under `[persona.ene.voice]`:

   ```toml
   [persona.ene.voice]
   server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "1", "-Pitch", "3", "-Robot", "0.6", "-Steps", "3", "-Language", "es"]
   command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7791/"]
   ```

3. Restart the hub. Its window says `the neural voice is ready`.

To go back, copy `command` from `pulse.example.toml` and delete `server`.

The natural voice is Supertonic 3. Its licence lets you earn money with it, but you must say that it is machine-made, so
write it in your channel's description.

## Settings

| Setting | Default | Does |
|---|---|---|
| `command` | none, you must set it | The program that speaks a line, and its arguments. `{out}` becomes the file to write |
| `server` | none | A program that stays running for `command` to ask. The hub starts it again if it stops, or if three lines in a row get no clip |
| `volume` | `1.0` | How loud the overlay plays it, from `0`, which is silent, to `1`, which is as loud as the voice is |

**To change how a persona sounds**, edit these, or add them at the end of the list if they are not there, and restart the hub:

| Voice | Setting | Values |
|---|---|---|
| Natural, in `server` | `"-Voice", "1"` | 0 to 9. 0 to 4 are the higher ones |
| | `"-Pitch", "3"` | -12 to 12, higher is higher. Spanish gets hard to follow from 5 up |
| | `"-Robot", "0.6"` | 0 to 1, how much it sounds like a machine. 0 is a person |
| | `"-Speed", "1.05"` | 0.5 to 2, higher is faster |
| | `"-Steps", "3"` | 5 is cleaner and takes half as long again. With 2 it loses words |
| | `"-Language", "es"` | `es` or `en`, only for lines too short to tell |
| | `"-Threads", "4"` | 2 if a game stutters, which takes longer. 8 was slower than 4 when tried |
| Windows, in `command` | `"-Voice", "Microsoft Zira Desktop"` | `Microsoft Sabina Desktop` is Spanish, if Windows has it |
| | `"-Rate", "1"` | -10 to 10 |

To hear all ten natural voices, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples` and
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

Give each persona its own table, like `[persona.shintaro.voice]`. With `neural-voice.ps1`, each needs its own `server` with another
`-Port`, and that port in `command`. Each one loads the voice again, so watch your memory.

```toml
[persona.shintaro.voice]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "7", "-Steps", "3", "-Language", "es", "-Port", "7792"]
command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7792/"]
```

## If it does not work

| What you see | What to do |
|---|---|
| `a line was not voiced` in the hub's window | The reason is on the same line. The captions still show |
| `nobody can hear her` in the hub's window | Turn on the Browser Source in OBS with the whole overlay, or the one with `?area=persona` |
| `run setup-voice.ps1` | The natural voice is not installed. Do step 1 above |
| `--check` says that `command` needs `{out}` | Write `{out}` where the program takes the file |

## Why

- **Windows speech is in the example** because it needs no download. Supertonic is the natural voice because it is fast on the
  processor and speaks both languages. Kokoro took 7 seconds for a line, Piper has no voice for both languages, and the larger models
  need the graphics card of the game.
- **Programs, not libraries.** Any engine can be used without a change in Pulse.
- **When a server counts as hung.** After three lines in a row without a clip. A line has 15 seconds. Lines that were cut do not count,
  nor clips that were kept, nor lines from the first 30 seconds, when it may still load. The natural voice was ready in 1.5 to 1.7
  seconds on one PC. A bigger model may take longer, so the 30 seconds double up to 5 minutes until it makes a clip.
- **`volume` belongs to the overlay** and not to the clip, so a new one needs no new clips.
- **Kept clips have no setting.** A deleted one is made again in half a second.
- **Sound comes from one page**, the one in OBS or one opened with `?audio`, so that you do not hear it twice.
