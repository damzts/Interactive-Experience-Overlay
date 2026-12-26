# What is Pulse?

**Pulse is a live hub on your own computer. Information comes in, rules and Claude react to it, and a world on screen shows it all happening.**

It is four things that work on the same flow of information:

| Part | Think of | What it does |
|---|---|---|
| **Inputs** | a hub | Bring information in: Twitch chat, your voice, or any program of yours |
| **Rules** | a home assistant | When this happens, or while that is true, do something |
| **Claude** | an agent with a character sheet | Answers, recaps, remembers and does jobs, through personas that you write |
| **World** | a window on all of it | The overlay where you and your viewers see what is going on |

```
   INPUTS                   REACTIONS                     WORLD

   Twitch chat ──┐      ┌─▶ RULES   when this, do that ─┐
   your voice ───┼─ HUB ┤                               ├─▶ the overlay, in OBS or a browser
   your program ─┘   ▲  └─▶ CLAUDE  personas, memory ───┤
                     └──────────────────────────────────┘
                       what they say is information too
```

The arrow back is what makes it one thing. A rule can ask a persona to talk, a vote can change the weather, and a program of yours can hear all of it. No part knows the others.
Each hears what it asked for and says what it knows, so you can turn any of them off and the rest goes on.

## One raid, through all four

You have `[responder]` on, and this rule in `pulse.toml`:

```toml
[[when]]
hear = "twitch.event"
is = { kind = "raid" }
rest_seconds = 60
do = "!talk {viewers} people just came with a raid. Welcome them!"
```

1. **Input.** Twitch reports a raid with 40 people. In Pulse that becomes one piece of news.
2. **Rule.** It was waiting for a raid, so it asks a persona to welcome 40 people.
3. **Claude.** It gets the character of that persona, what is on stream, and what they remember of earlier days. It writes one line.
4. **World.** The persona comes on screen and says the line, with a caption. The raid itself also brings fireworks.

## Say it to somebody

- **To a viewer:** "The things on my stream react to you. They hear chat, they remember, and you can see it happen."
- **To a streamer:** "It is an overlay with characters who talk with chat, and rules like in a smart home. It runs on my PC."
- **To a programmer:** "It is a local message hub. Anything with a WebSocket can join, rules and Claude act on the messages, and a web page draws the state."

## What there is today

- **Inputs that come with it** are Twitch and your mic. Another chat, an API or a sensor joins through a small program that you write, in any language.
- **Rules** need no code. They use the same commands that you type in chat.
- **Personas** each have a character, a look, a voice and a length of answer. They share one memory.
- **Claude is optional** and costs money. Without it there is still chat on screen, votes, effects, and personas who say lines that you wrote.
- **A stream is optional too.** The world is a web page, and any browser shows it.

## Where to go

[Start](start.md) gets it running. After that there is a chapter for each part, and **Inside** is for whoever wants to change Pulse. To find a word or a message, use the search at the top.
