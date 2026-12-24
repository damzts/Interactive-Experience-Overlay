# Your mic

`[mic]` lets you talk to your personas. Say a [command](commands.md) or anything else, and start with a name: "Ene, clear
chat". Viewers see your words above theirs, unless you turn that off.

The mic is open even while you are muted in OBS. The sound stays on your PC.

## What it needs

[A persona](persona.md), and Windows for the programs that come with Pulse. On another system, set `listen` to a program of
your own.

It also needs an engine, which runs on your computer. Both understand Spanish and English:

| `engine` | Is | Download, with an NVIDIA card or without |
|---|---|---|
| `"whisper"` | whisper.cpp | 1.3 GB or 150 MB |
| `"nemo"` | NVIDIA's NeMo-Speech.cpp, which can also [speak](voice.md) | 1.7 GB or 1.2 GB, with its voices |

## Set it up

1. Run the setup of one engine once: `powershell -ExecutionPolicy Bypass -File setup-whisper.ps1`, or the same with
   `setup-nemo.ps1`. It takes the build for your NVIDIA card if there is one. Add `-Device cpu` for the one without.
2. Write this in `pulse.toml`:

   ```toml
   [mic]
   engine = "whisper"   # or "nemo"
   ```

3. Restart the hub, put on headphones, and say "Ene, how are you?". Without headphones a persona's voice is captioned as yours.

### Graphics card or processor

Without `device`, an engine uses the graphics card if its setup got the build for that. `device = "cpu"` leaves the card to the game,
and `device = "gpu"` insists on it: if the card cannot be used, the hub says so and nothing hears you.

If the mic and the voices use `"nemo"` on the same device, one server does it all. Whoever has no `device` joins the others.

## Settings

| Setting | Default | Does |
|---|---|---|
| `engine` | none, set this or `listen` | What hears you, `"whisper"` or `"nemo"`. It stands for the programs below, which only a program of your own needs |
| `device` | the card if it is set up | `"gpu"` or `"cpu"`, [where the engine runs](#graphics-card-or-processor) |
| `model` | `"turbo"` on the card, `"base"` on the processor | Whisper only. `"turbo"`, `"small"` or `"base"`. Get another one with `setup-whisper.ps1 -Model small` |
| `threads` | `4` | Whisper only, on the processor. `8` is faster, and `2` leaves more for a game |
| `name_boost` | `2.0` | NeMo only. 0 to 5, how strongly it is [taught the names](#the-names). From 3 up it writes them where nobody said them |
| `open` | `true` | `false` starts with the mic closed |
| `min_level` | `250` | 1 to 32767. Higher ignores more noise |
| `hold_key` | `"F9"` | Hold it to talk without saying a name, also while the mic is closed. Without a name it is for `main` |
| `open_key` | `"F10"` | Opens or closes the mic, with a high or a low beep |
| `language` | `"auto"` | The language you speak, like `"es"`, if it often takes one for another |
| `listen` | none | The program that prints what you said. With it, `record` and `transcribe` are not used |
| `record` | `listen.ps1`, if you set `transcribe` | The program that records, and its arguments |
| `transcribe` | none | The program that turns a recording into text. `{wav}` becomes the file |
| `server` | none | A program that stays running for `listen` or `transcribe` to ask. The hub starts it again if it stops, or if it gives no answer three times in a row |
| `needs_name` | `true` | An open mic acts only on a line that names a persona. With `false`, a line without a name is for `main` |
| `captions` | `true` | `false` hides your words from viewers |

### The names

Everything about a name is in the table of [the persona](persona.md#settings):

```toml
[persona.ene]
name = "Ene"
nicknames = ["Enecita"]          # you and viewers can use these too
heard_as = ["eni", "inn"]        # what the mic writes when you say one of them
```

- Both engines are taught `name` and `nicknames`.
- What sounds like one of those is known without a setting: "Cas" is Kaz, and "con oa" is Konoha. This needs a name of three sounds or more.
- For the rest, say the name a few times, look for `mic heard` in the hub's window, and put what it wrote into `heard_as`. Leave out
  words that you often start or end a sentence with.

### The keys and the pauses

The mic is open whichever window has the focus. A word in your caption can still change until you pause. A persona only acts on a
line that starts or ends with its name. A breath does not end what you say, a pause of 0.7 seconds does.

A key is a name like `F9`, `M`, `5`, `Ctrl+Shift+M`, `Mouse4` or `Mouse5`, and `""` is no key. The open key no longer
reaches other programs, so do not pick a letter you type.
Windows hides the hold key while a program run as administrator has the focus, OBS included.

Close the mic with its key to stop the captions.

### Programs of your own

Any program can listen if it prints a line for each thing you say. `listen.ps1` lists the words that such a line starts with.
These are the lines that `engine = "whisper"` stands for. Write them out to change more than the settings above:

```toml
[mic]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "whisper-server.ps1", "-Device", "auto", "-Language", "auto", "-Prompt", "Hey Ene, how are you? Ene, clear chat."]
listen = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "listen.ps1", "-Server", "http://127.0.0.1:7790/inference", "-HoldKey", "F9", "-OpenKey", "F10"]
```

| Add | To | Does |
|---|---|---|
| `"-OverRoom", "5"` | `listen.ps1` | Takes only what is this many times louder than the room for speech. It is 3 at first |
| `"-ServerSeconds", "20"` | `listen.ps1` | Waits longer than 10 seconds for the words of a recording |

`record.ps1` can take the place of `listen.ps1` in `record`. It has no open mic, only a key to hold (`-Key`).

## If it does not work

| What you see | What to do |
|---|---|
| A persona does not react to its name | Look for `mic heard` in the hub's window, and add that spelling to [`heard_as`](#the-names) |
| NeMo often misses the name | Run `setup-nemo.ps1` again if you did before 24 December 2026, because the older model cannot be taught names. Then use `heard_as`, the hold key, or `engine = "whisper"` |
| Noise becomes words | Set `min_level = 500` |
| `run setup-whisper.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. [Run it](#set-it-up) |
| `NeMo stopped` | The line above it says why. If it cannot use the card, update the driver, or set `device = "cpu"` |
| `--check` finds `no program powershell` | The scripts need Windows. Set `listen` to a program of your own |
| `whisper-server stopped, is port 7790 in use?` | Close the other program that uses the port |
| The hold key does nothing while a game has the focus | That program runs as administrator. Hold keys do not work there |

---

How it works inside: [Hearing](../developer/hearing.md#the-mic).
