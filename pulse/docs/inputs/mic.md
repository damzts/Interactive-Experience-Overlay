# Your voice

`[mic]` turns what you say into text on your PC, and the sound stays there. The mic is open even while you are muted in OBS, and whichever window has the focus.

- **What you say is talk for a persona, and never a command.** So a word that was misheard, or a guest at your mic, can clear nothing and start nothing.
- **You are captioned while you talk**, and those words can still change. A persona acts once, on the finished sentence. A pause ends it, a breath does not.
- **An open mic needs a name** at the start or the end, because each answer costs money. With the key to hold, you need none.
- **It stays on while a persona talks**, so nothing you say is lost. Use headphones, or its voice is captioned as yours.
- **If you close it halfway through a sentence, nothing happens.**

## Two engines

| `engine` | Setup | Good for |
|---|---|---|
| `"whisper"` | `setup-whisper.ps1` | names and short sentences |
| `"nemo"` | `setup-nemo.ps1` | speed and long sentences. It often misses names. It can also speak |

The setup takes the build for your NVIDIA card if there is one. Add `-Device cpu` for the other. `device = "cpu"` leaves the card to your game. `device = "gpu"` insists on it, and the hub says so if
that fails. If the mic and the voices use NeMo on the same device, one server does both.

## Names

Both engines are taught `name` and `nicknames`. What sounds like one is accepted too, if it has three sounds or more. For the rest, say the name a few times, look for `mic heard` in the hub's window,
and add what it wrote to that persona's `heard_as`. Leave out words that you often start or end a sentence with.

## Keys

One key is to hold, and one opens and closes the mic. A key is a name like `F9`, `Ctrl+Shift+M` or `Mouse4`, and `""` is none. The key that opens the mic no longer reaches other programs, so
take no letter that you type.

## An engine of your own

Any program can listen if it prints a line for each thing you say. The first lines of `listen.ps1` say how. This is what Whisper stands for:

```toml
[mic]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "whisper-server.ps1", "-Device", "auto", "-Language", "auto", "-Prompt", "Hey Ene, how are you?"]
listen = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "listen.ps1", "-Server", "http://127.0.0.1:7790/inference", "-HoldKey", "F9", "-OpenKey", "F10"]
```

## If it does not work

| What you see | What to do |
|---|---|
| A persona does not react to its name | Add the spelling after `mic heard` to `heard_as`. With NeMo, also try the key to hold, or Whisper |
| Noise becomes words | Raise `min_level` |
| `run setup-whisper.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Run it |
| `NeMo stopped` | The line above it says why. Update the driver, or set `device = "cpu"` |
| `whisper-server stopped, is port 7790 in use?` | Close the other program that uses the port |
| The key does nothing in a game or in OBS | That program runs as administrator. Windows hides the key to hold from Pulse there |
