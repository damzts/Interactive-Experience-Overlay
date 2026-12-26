# Sketches: new inputs, hub features and outputs

**Nothing in this folder is part of Pulse.** It is for you to try and to say yes or no. The programs run beside Pulse.

## Try it

It needs Node 22 or newer. It has its own port and settings, so it does not touch your `pulse.toml`. In the `pulse` folder:

```
cargo run -p pulse-hub -- --config sketches/sketch.toml
```

1. Open `http://127.0.0.1:7778`. You see the score, and the hub with its programs.
2. Change `sketches/score.txt` and save. The card changes.
3. Knock at the door, in PowerShell. A card appears for 8 seconds:

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:7790/hello -Headers @{ "x-word" = "knock" } -Body '{"text":"Hi"}'
```

## Inputs: two that fit anything, and no more for now

You liked I1, I2, I5 and I6, and saw no clear use for them. So nothing is built for one use.

| | What it brings | |
|---|---|---|
| **I1 door** | A web request becomes a signal: a POST to `/hello` is `door.hello` | runs |
| **I2 file** | A text file that another program writes | runs |
| I5 keys, I6 home | **Need no program of their own.** What reads keys, buttons or sensors can usually send a web request, so it comes in by the door | nothing to build |

I3 (the load of this PC) and I4 (OBS) are gone.

The door listens only on this PC, wants a word with each request, and can say nothing but `door.*`. Something in another room, or a phone, cannot reach it. That needs a decision about your home network first.

## Hub features: all four match your view

| | | |
|---|---|---|
| **H1** | Rules without code: "when this is said, say that" | runs here as `when.mjs`, next in the hub |
| **H2** | Draw without code | **built, #235**. This folder uses it |
| **H3** | A program may bring an effect | next |
| **H4** | See what flows | next |

**H1** in `pulse.toml`:

```toml
[[when]]
hear = "door.count"
above = { value = 9 }
rest_seconds = 60
say = "stage.put"
body = { id = "many", kind = "notice", ttl_ms = 8000, props = { title = "More than nine", text = "It is {value} now" } }
```

A rule names its cause, so the hub's limits against loops hold. Rules like to grow into a language, so I would stop at one condition, and leave the rest to programs.

**H3.** To ask for rain, a program has to say who asks, and there are only your vote, you, viewers, personas and Twitch. It would have to pretend to be you. One more word, `program`,
for `by` in `world.toml` fixes that. It is off until you turn it on for an effect.

**H4.** `pulse --watch` prints each signal in a window, with who said it and what caused it: `door.hello (door) > stage.put (when)`. Without contents, unless you ask for them.

## Outputs: made to fit any use

The gauge and the notice of the first sketch are replaced by five looks in #235: number, text, list, trend and timer. The first gauge turned red when it was nearly full, which is wrong for a
health bar. Now a value is good or bad only where you say so.

**O3 flow** stays here: a picture of the hub, with which programs said something, and how much. One that said nothing since the picture began is missing. It only peeks, so it never sees contents.

## Still open

1. Flow: on stream, only for you, or not at all?
2. The order: I would do H3, H4 and then H1, from small to large.

Known limits: this folder has no tests, and was looked at only in a browser, not in OBS.
