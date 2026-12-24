# Voices

`[persona.<id>.voice]` makes a persona speak its captions aloud. A persona without one sounds like `main`, and if nobody has a
voice there are only captions. Two voices come with Pulse:

| | Windows speech, `voice.ps1` | Natural voice, `neural-voice.ps1` |
|---|---|---|
| Sounds like | a screen reader | a person |
| Languages | one for each voice | Spanish and English, chosen for each line |
| Needs | nothing | `setup-voice.ps1` once, 170 MB on disk and 400 MB of memory |
| Time to speak a line | 0.4 s | 0.3 to 0.9 s, on 4 threads of the processor |

[Any other engine](#a-program-of-your-own) fits too.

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
   engine = "natural"
   voice = 1
   pitch = 3
   robot = 0.6
   ```

3. Restart the hub. Its window says `the neural voice is ready`.

To go back, write only `engine = "windows"`. A `command` and a `server` from before still work.

The natural voice is Supertonic 3. Its licence lets you earn money with it, but you must say that it is machine-made, so
write it in your channel's description.

## Settings

| Setting | Default | Does |
|---|---|---|
| `engine` | none, set this or `command` | `"windows"` or `"natural"` |
| `voice` | the first | For natural a number from 0 to 9, where 0 to 4 are the higher ones. For Windows a name, like `"Microsoft Zira Desktop"`. `"Microsoft Sabina Desktop"` is Spanish, if Windows has it |
| `pitch` | `0` | Natural only. -12 to 12, higher is higher. Spanish gets hard to follow from 5 up |
| `robot` | `0` | Natural only. 0 to 1, how much it sounds like a machine. 0 is a person |
| `speed` | `1.05` | Natural only. 0.5 to 2, higher is faster |
| `command` | none | In place of `engine`, a program that speaks a line, and its arguments. `{out}` becomes the file to write |
| `server` | none | A program that stays running for `command` to ask. The hub starts it again if it stops, or if three lines in a row get no clip |
| `volume` | `1.0` | How loud the overlay plays it, from `0`, which is silent, to `1`, which is as loud as the voice is |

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

Give each persona its own table, like `[persona.shintaro.voice]`. Each natural voice loads the model again, which takes 400 MB of
memory.

### A program of your own

Any engine fits if a program can read a line on stdin and write a WAV file to `{out}`. If its model is slow to load, start it with
`server` and let `command` ask it. These are the lines that a natural voice stands for. Write them out to change more:

```toml
[persona.ene.voice]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "1", "-Port", "7791"]
command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7791/"]
```

| Add to `neural-voice.ps1` | Does |
|---|---|
| `"-Steps", "5"` | Is cleaner than the usual 3 and takes half as long again. With 2 it loses words |
| `"-Threads", "2"` | Takes half as much of the processor as the usual 4, and up to a third longer. More than 4 was not faster |
| `"-Language", "en"` | For lines too short to tell. An `engine` takes it from `languages` of the persona |
| `"-Port", "7792"` | Each voice needs its own, also in `command` |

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
