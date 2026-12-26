# The big picture

Pulse is a hub. Programs join it, information flows between them, and a page shows what is true now.

```
  JOIN                        FLOW                       SEE

  Twitch, your mic ──┐                              ┌─▶ web page ─▶ OBS, a browser
  a vote, a persona ─┼──────▶     HUB     ──────────┤
  your own program ──┘        ▲             │       └─▶ sound, or any program
                              └─────────────┘
```

**The hub** is small on purpose. It passes on what is said to whoever asked for it, checks who may say what, and keeps the list of what is true. It runs just as well
without a stream.

**What comes with it** is everything else: Twitch, votes, effects, personas, Claude. They make Pulse good for a stream, and each is optional. They run in the same program as the hub, and join
it under the same rules as yours.

## Five ideas

If you remember these, you can work out the rest. The first three are the hub's.

1. **Small parts pass notes.** No part knows that another one exists. So one can be off, and everything else goes on.
2. **Say what is true, not how it looks.** "A vote is open, 9 to 5" can be a card or birds on a wire. So the look can change without touching the logic.
3. **Nobody gets in without a pass.** It names what a program may say and hear, and the hub refuses the rest.

The other two belong to the personas and Claude.

4. **One mouth.** Many features want a persona to say something. They only offer lines, and one part picks. So nobody talks over anybody.
5. **Strangers are never obeyed, and money is set aside first.** Chat is data and never an order. Claude is called only if the worst case fits under your limits.

## The words

| Word | Means |
|---|---|
| **Signal** | One piece of news. Its kind is its **topic**, such as "chat" |
| **Node** | Whatever joins the hub, to hear topics and say topics. Yours, or one that comes with Pulse |
| **Sense**, **mind**, **agent** | A node that reports, one that decides, one that asks Claude |
| **Pass** | What a node may say and hear |
| **Rule** | When one thing is said, use a command or say another. A table `[[when]]` in `pulse.toml` |
| **Feature** | Something that comes with Pulse and that you turn on with a table in `pulse.toml`. It is one or more nodes |
| **Persona** | A character. It is data, and not a node |
| **Stage** | The hub's list of what is true on screen now. An entry is a **prop** |
| **Fact** | What a prop can be, such as a vote or a caption |
| **The world** | The canvas over your picture |
| **Component** | Something on the canvas that draws facts its own way. It is a folder, or only a table |
| **Effect** | Something with a name that crosses the picture and ends by itself |
| **Session**, **task** | A job for Claude on your API key, and one on your subscription |

Words that are not used: "world node", "world feature", "widget", "scene".

## What Pulse is not

These are decided. Only the owner reopens them.

- **On a stream, viewers act only through chat.** They have no page of their own, and everybody sees and hears the same.
- **OBS does the video**: capture and transitions.
- **No accounts, cloud sync, admin page, installer or database.** The project before Pulse had 170 admin files for settings that nobody changed.
- **Settings are read once, at the start.** Live reload makes a second copy of them, which was the old project's most repeated bug.
- **The old project is no model.** It is at the tag `legacy-final`. Read it for lessons and do not port it.
