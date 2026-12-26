# Sketches: two inputs

**Nothing in this folder is part of Pulse.** Two programs that run beside it, to try and to say yes or no to. The hub features and the outputs that were sketched here are built.

## Try it

It needs Node 22 or newer. It has its own port and settings, so it does not touch your `pulse.toml`. In the `pulse` folder:

```
cargo run -p pulse-hub -- --watch --config sketches/sketch.toml
```

1. Open `http://127.0.0.1:7778`. You see the score, and the hub with its programs. The window shows what is said.
2. Change `sketches/score.txt` and save. The card changes.
3. Knock at the door, in PowerShell. A card appears for 8 seconds:

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:7760/hello -Headers @{ "x-word" = "knock" } -Body '{"text":"Hi"}'
```

## The inputs

| | What it brings |
|---|---|
| **door** | A web request becomes a signal: a POST to `/hello` is `door.hello` |
| **file** | A text file that another program writes |

What reads keys, buttons or sensors can usually send a web request, so it comes in by the door and needs no program of its own.

The door listens only on this PC, wants a word with each request, and can say nothing but `door.*`. Something in another room, or a phone, cannot reach it. That needs a decision about
your home network first.

You saw no clear use for these inputs, so they stay sketches until there is one.

Known limits: this folder has no tests, and was looked at only in a browser, not in OBS.
