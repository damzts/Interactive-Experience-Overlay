# Your mic

`[mic]` lets you talk to your characters. Say a [command](../commands.md) or anything else, and start with a name: "Ene, clear
chat". Viewers see your words above hers, unless you turn that off.

## What runs it

- `host-mic` runs two programs that you name in the settings: one records, the other turns the recording into text. It tells the
  rest of Pulse what you said, and what you are saying so far.
- `host-caption` hears that and shows your words to viewers.
- `host-gate` hears it too, and decides whether you spoke to a character and what you want.

The mic is open even while you are muted in OBS.

## What it needs

[`[persona]`](persona.md), and Windows for the programs that come with Pulse. For good recognition, run `setup-whisper.ps1`
once. Without it, `transcribe.ps1` uses Windows' own recognizer, which understands only English and hears far worse.

## Set it up

1. Run `powershell -ExecutionPolicy Bypass -File setup-whisper.ps1` once.
2. Copy `[mic]` from `pulse.example.toml` to `pulse.toml`, and remove the `#` in front of `record`, `server`, and the
   `transcribe` that starts with `curl.exe`.
3. Restart the hub, put on headphones, and say "Ene, how are you?". Without headphones her voice is captioned as yours.

## Settings

| Setting | Default | Does |
|---|---|---|
| `record` | none, you must set it | The program that records, and its arguments |
| `transcribe` | none, you must set it | The program that turns a recording into text. `{wav}` becomes the file |
| `server` | none | A program that stays running for `transcribe` to ask |
| `names` | `[]` | Other spellings of her name that the recognizer writes. Without any, she acts on every line |
| `captions` | `true` | `false` hides your words from viewers |

`names` for another character go under [`[cast]`](cast.md).

### How she listens

`record` picks one of two programs:

- `listen.ps1` keeps the mic open, whichever window has the focus. A word in your caption can still change until you pause. She
  only acts on a line that starts or ends with a name. A breath does not end what you tell her, a pause of 0.7 seconds does.
- `record.ps1` has no open mic, only a key to hold (`-Key`). Leave out `names`.

| Setting | At first | Does |
|---|---|---|
| `"-HoldKey", "F9"` | F9 | Hold it to talk to her without saying her name, also while the mic is closed |
| `"-OpenKey", "F10"` | F10 | Opens or closes the mic, with a high or a low beep |

A key is a name like `F9`, `M`, `5`, `Ctrl+Shift+M`, `Mouse4` or `Mouse5`, and `""` is no key. The open key no longer
reaches other programs, so do not pick a letter you type. Add `"-Closed"` to start with the mic closed.
Windows hides the hold key while a program run as administrator has the focus, OBS included.

Close the mic with its key to stop the captions.

### The recognizer

`whisper-server.ps1` in `server` keeps the recognizer loaded, which is what makes the captions live. It uses 4 threads of the
processor while you speak. Change these in its line, or add them at the end:

| Setting | At first | Does |
|---|---|---|
| `"-Threads", "4"` | 4 | `"8"` is faster, `"2"` leaves more for a game |
| `"-Language", "auto"` | `auto` | The language you speak most, like `"es"` or `"en"`, is faster. With `"es"`, English was still written in English when tried |
| `"-Prompt", "Hey Ene, how are you?"` | two phrases with Ene's name | Teaches it the spelling of names |

## If it does not work

| What you see | What to do |
|---|---|
| She does not react to her name | Look for `mic heard` in the hub's window, and add that spelling to `names` |
| Noise becomes words | Add `"-MinLevel", "500"` to the `record` line. It is 250 at first, and higher ignores more |
| `run setup-whisper.ps1` | Whisper is not installed. Do step 1 above |
| `whisper-server stopped, is port 7790 in use?` | Close the other program that uses the port |
| The hold key does nothing while a game has the focus | That program runs as administrator. Hold keys do not work there |
