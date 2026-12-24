# Your mic

`[mic]` lets you talk to your personas. Say a [command](../commands.md) or anything else, and start with a name: "Ene, clear
chat". Viewers see your words above theirs, unless you turn that off.

## What runs it

- `host-mic` runs a program that listens and prints what you said, and tells that to the rest of Pulse, with what you are saying
  so far. Without settings it is two scripts that come with Pulse: one records, the other turns the recording into text.
- `host-caption` hears that and shows your words to viewers.
- `host-gate` hears it too, and decides whether you spoke to a persona, to which one, and what you want.

The mic is open even while you are muted in OBS.

## What it needs

[A persona](persona.md), and Windows for the programs that come with Pulse. On another system, set `listen` to a program of
your own.

It works without a download, with the recognizer of Windows. That one understands only English and hears far worse than
[whisper.cpp](#a-better-recognizer).

## Set it up

1. Add a line with `[mic]` to `pulse.toml`. Nothing below it is needed.
2. Restart the hub, put on headphones, and say "Ene, how are you?". Without headphones a persona's voice is captioned as yours.

### A better recognizer

1. Run `powershell -ExecutionPolicy Bypass -File setup-whisper.ps1` once. With an NVIDIA card it downloads 1.3 GB for that, and
   otherwise 150 MB for the processor. Add `-Device cpu` to leave the card alone.
2. Set these under `[mic]`, and restart the hub:

   ```toml
   server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "whisper-server.ps1", "-Language", "auto"]
   listen = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "listen.ps1", "-Server", "http://127.0.0.1:7790/inference", "-HoldKey", "F9", "-OpenKey", "F10"]
   ```

A `record` and a `transcribe` with `curl.exe` from before still work. `listen` is faster and leaves no recording on the disk.

## Settings

| Setting | Default | Does |
|---|---|---|
| `listen` | none | The program that prints what you said. With it, `record` and `transcribe` are not used |
| `record` | `listen.ps1`, with the keys F9 and F10 | The program that records, and its arguments |
| `transcribe` | `transcribe.ps1` | The program that turns a recording into text. `{wav}` becomes the file |
| `server` | none | A program that stays running for `listen` or `transcribe` to ask. The hub starts it again if it stops, or if it gives no answer three times in a row |
| `needs_name` | `true` | An open mic acts only on a line that names a persona. With `false`, a line without a name is for `main` |
| `captions` | `true` | `false` hides your words from viewers |

If the recognizer writes a name in another way, add that to `names` of [the persona](persona.md#settings).

### How they listen

`listen` and `record` can name one of these. `pulse.example.toml` has the line of `record` to change.

- `listen.ps1` keeps the mic open, whichever window has the focus. A word in your caption can still change until you pause. A
  persona only acts on a line that starts or ends with its name. A breath does not end what you say, a pause of 0.7 seconds does.
- `record.ps1` is only for `record`. It has no open mic, only a key to hold (`-Key`).

| Setting | At first | Does |
|---|---|---|
| `"-HoldKey", "F9"` | F9 | Hold it to talk without saying a name, also while the mic is closed. Without a name it is for `main` |
| `"-OpenKey", "F10"` | F10 | Opens or closes the mic, with a high or a low beep |

A key is a name like `F9`, `M`, `5`, `Ctrl+Shift+M`, `Mouse4` or `Mouse5`, and `""` is no key. The open key no longer
reaches other programs, so do not pick a letter you type. Add `"-Closed"` to start with the mic closed.
Windows hides the hold key while a program run as administrator has the focus, OBS included.

Close the mic with its key to stop the captions.

### The recognizer

`whisper-server.ps1` in `server` keeps the recognizer loaded, which is what makes the captions live. It runs on
the graphics card if `setup-whisper.ps1` got that ready, and on the processor otherwise. Change these in its line, or add them at
the end:

| Setting | At first | Does |
|---|---|---|
| `"-Device", "cpu"` | the card, if it is ready | Leaves the whole card to the game |
| `"-Threads", "4"` | 4 | On the processor, `"8"` is faster, `"2"` leaves more for a game |
| `"-Language", "auto"` | `auto` | The language you speak most, like `"es"` or `"en"`, is faster. With `"es"`, English was still written in English when tried |
| `"-Prompt", "Hey Ene, how are you?"` | two phrases with Ene's name | Teaches it the spelling of names. With more personas, write a phrase with each name, without accents |

## If it does not work

| What you see | What to do |
|---|---|
| A persona does not react to its name | Look for `mic heard` in the hub's window, and add that spelling to `names` of [the persona](persona.md#settings) |
| Noise becomes words | Add `"-MinLevel", "500"` to the line of `listen` or `record`. It is 250 at first, and higher ignores more |
| `run setup-whisper.ps1` | Whisper is not installed. [Run it](#a-better-recognizer) |
| `--check` finds `no program powershell` | The scripts need Windows. Set `listen` to a program of your own |
| `whisper-server stopped, is port 7790 in use?` | Close the other program that uses the port |
| The hold key does nothing while a game has the focus | That program runs as administrator. Hold keys do not work there |

## Why

- **Programs that print words**, so that any recognizer fits, also one that hears you while you speak. Pulse never has the sound, and
  with `listen` it is never on the disk.
- **Whisper runs on the graphics card if it can.** On an RTX 5070 the large model takes 0.15 seconds for a sentence and 1.1 GB of
  its memory. On the processor the small one takes 0.5 seconds and 4 threads, and hears worse.
- **Whisper has a voice detector**, because without one it wrote words for noise. It is not used by itself when it is installed, or `[mic]` would mean something else after a setup script.
- **An open mic needs a name.** Each answer costs money, and "say" is an ordinary word.
- **The mic stays on while a persona talks.** Muting it would drop what you say meanwhile.
- **Cut sentences.** A long one is cut at a breath, with the key held too, so that captions keep up and nothing is lost. Those parts are only shown. A persona acts once, on all of
  it, after the pause. If you close the mic halfway, nothing happens, because half a command is worse than none.
- **Commands without a text** must be all that you say. Longer phrases like "clear chat" are harder to hear by mistake.
- **A server starts again when it ends or hangs**, and not with the program that listens. It hangs when it gives no answer three
  times in a row. That it heard nothing is an answer, so silence never starts it again. Without a mic the listener is tried every
  30 seconds, and loading a model each time would take the computer from the game. A `transcribe` has 30 seconds for a recording,
  and `listen.ps1` waits 10.
