# The big picture

Pulse is a loop between four sides: you, your viewers, the personas, and Claude. Something happens on one side, and Pulse decides what the others see, hear or do because of it.

```
  SENSES                 MINDS AND AGENTS               WHAT YOU SEE AND HEAR

  Twitch chat ──┐      ┌─ who may command? ─┐
  subs, raids   ├─▶ HUB ─ what to say next? ├─▶ HUB ─┬─▶ web page ─▶ OBS
  your mic ─────┘      ├─ is a vote open?   │        └─▶ sound
                       └─ ask Claude ───────┘
```

One program does this, **the hub**. It runs on your PC.

## Five ideas

If you remember these, you can work out the rest.

1. **Small parts pass notes.** No part knows that another one exists. So a feature can be off, and everything else goes on.
2. **One mouth.** Many features want a persona to say something. They only offer lines, and one part picks. So nobody talks over anybody.
3. **Say what is true, not how it looks.** "A vote is open, 9 to 5" can be a card or birds on a wire. So the look can change without touching the logic.
4. **Money is set aside before it is spent.** Claude is called only if the worst case fits under your limits.
5. **Chat is data, never an order.** Strangers write it. Only you can command.

## The words

| Word | Means |
|---|---|
| **Signal** | One piece of news. Its kind is its **topic**, such as "chat" |
| **Node** | A part that hears topics and says topics |
| **Sense**, **mind**, **agent** | A node that reports, one that decides, one that asks Claude |
| **Feature** | Something that you turn on with a table in `pulse.toml`. It is one or more nodes |
| **Persona** | A character. It is data, and not a node |
| **Stage** | The hub's list of what is true on screen now. An entry is a **prop** |
| **Fact** | What a prop can be, such as a vote or a caption |
| **The world** | The canvas over your picture |
| **Component** | Something on the canvas that draws facts its own way |
| **Effect** | Something with a name that crosses the picture and ends by itself |
| **Session**, **task** | A job for Claude on your API key, and one on your subscription |

Words that are not used: "world node", "world feature", "widget", "scene".

## What Pulse is not

These are decided. Only the owner reopens them.

- **Viewers act only through chat.** They have no page of their own, and everybody sees and hears the same.
- **OBS does the video**: capture and transitions.
- **No accounts, cloud sync, admin page, installer or database.** The project before Pulse had 170 admin files for settings that nobody changed.
- **Settings are read once, at the start.** Live reload makes a second copy of them, which was the old project's most repeated bug.
- **The old project is no model.** It is at the tag `legacy-final`. Read it for lessons and do not port it.
