# Sketches: new inputs, hub features and outputs

**Nothing here is part of Pulse yet.** It is for you to try and to say yes or no. The inputs and outputs run, as programs and components beside Pulse. Of the hub features, one is tried as a program
and the others are only described.

## Try it

It needs Node 22 or newer. It has its own port and settings, so it does not touch your `pulse.toml`. In the `pulse` folder:

```
cargo run -p pulse-hub -- --config sketches/sketch.toml
```

1. Open `http://127.0.0.1:7778`. You see this PC's load, the score, and the hub with its programs.
2. Change `sketches/score.txt` and save. The card changes.
3. Knock at the door, in PowerShell. A card appears for 8 seconds:

```powershell
Invoke-RestMethod -Method Post http://127.0.0.1:7790/hello -Headers @{ "x-word" = "knock" } -Body '{"text":"Hi"}'
```

## Inputs

| | What it brings | What it opens up | State |
|---|---|---|---|
| **I1 door** | A web request becomes a signal: a POST to `/hello` is `door.hello` | Whatever can send a request: a button deck, a script, a home automation | runs |
| **I2 file** | A text file that another program writes | Scores, song names, counters | runs |
| **I3 pc** | How busy the processor and the memory are | A warning before the stream stutters | runs |
| I4 OBS | Live or not, recording or not, the scene of OBS | Things that happen only while you are live | idea |
| I5 keys | A key or a controller button, only those that you name | An effect at the press of a button | idea |
| I6 home | Sensors and lamps, over MQTT | The room on screen, and the screen in the room | idea |

The door listens only on this PC, wants a word with each request, and can say nothing but `door.*`. A phone cannot reach it. That would need a decision about your home network first.

## Hub features

**H1. Rules without code.** "When this is said, say that." Today every connection between two programs is a program. `when.mjs` tries it with `when.json`. In the hub it could be in `pulse.toml`:

```toml
[[when]]
hear = "pc.load"
above = { processor = 85 }
rest_seconds = 60
say = "stage.put"
body = { id = "busy", kind = "notice", ttl_ms = 8000, props = { title = "Busy", text = "The processor is at {processor} %" } }
```

- For: your playground is then a file. A rule names its cause, so the hub's limits against loops hold.
- Against: rules like to grow into a language. I would stop at one condition, and leave the rest to programs.

**H2. Draw without code.** A new fact needs three files today, also for a plain card. A table in `world.toml` could do it:

```toml
[components.room]
shows = "room"
as = "gauge"            # or notice
title = "Room"
value = "{celsius}"
most = 40
```

- For: a sensor is on screen without JavaScript.
- Against: a second way to make a component. It works only if the few looks, O1 and O2, are good enough.

**H3. A program may bring an effect.** To ask for rain, a program has to say who asks, and there are only your vote, you, viewers, personas and Twitch. It would have to pretend to be you.
One more word, `program`, for `by` in `world.toml` fixes that. It is small, and off until you turn it on for an effect.

**H4. See what flows.** `pulse --watch` prints each signal in a window, with who said it and what caused it: `door.hello (door) > stage.put (when)`. Without contents, unless you ask for them.

- For: today no place shows a whole story, and that is what one needs to connect something.
- Against: nothing in the hub changes for it, so it could also stay a program.

## Outputs

| | What it shows | State |
|---|---|---|
| **O1 gauge** | A number between nothing and its most. It turns red near the end | runs |
| **O2 notice** | Any title and text. It stays, or goes by itself | runs |
| **O3 flow** | The hub: which programs said something, and how much. One that was silent so far is missing. It only peeks, so it never sees contents | runs |
| O4 trend | How a number went in the last minutes | idea |
| O5 timer | A countdown to a time that a program says | idea |

## What I would do

1. **H3**, because it is small and programs cannot do it honestly today.
2. **O1 and O2 into Pulse**, then **H2** on top of them.
3. **H1**, after you have used `when.json` for something real.
4. **I1 and I2** stay programs, moved to a folder of examples.
5. **O3** if you like how it looks. **H4** when something is hard to find.

## Your turn

Write beside each line of the pull request, or answer here:

1. Which of I1 to I6 would you use on a stream? One real use beats all the others.
2. H1 to H4: yes, no or later?
3. O3: on stream, only for you, or not at all?
4. Is a rule in `pulse.toml` (H1) what you meant by "configurable", or do you want programs to do it?

Known limits: these have no tests and were looked at only in a browser, not in OBS. They follow the default theme, and the others were not looked at.
