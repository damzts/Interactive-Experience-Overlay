# The big picture

Pulse is a loop between four sides: you, your viewers, the personas, and Claude. Something happens on one side, and Pulse decides what the
others see, hear or do because of it.

```
  SENSES                 MINDS AND AGENTS               WHAT YOU SEE AND HEAR

  Twitch chat ──┐      ┌─ who may command? ─┐
  subs, raids   ├─▶ HUB ─ what to say next? ├─▶ HUB ─┬─▶ web page ─▶ OBS
  your mic ─────┘      ├─ is a vote open?   │        └─▶ sound
                       └─ ask Claude ───────┘
```

One program does this, **the hub**. It runs on your PC. The only other parts are the web page in OBS, and the speech programs that the
hub starts for your mic and the voices.

## Five ideas

If you remember these, you can work out the rest.

1. **Small parts pass notes.** Each part is a **node**. It hears some kinds of news and says others. No node knows that another one exists.
   So a feature can be off, and everything else goes on. → [The hub, nodes and signals](signals.md)
2. **One mouth.** Many features want a persona to say something. They only offer lines. One node picks a line, so nobody talks over
   anybody. → [Speaking](speaking.md)
3. **Say what is true, not how it looks.** Nodes say "a vote is open, 9 to 5". The page decides whether that is a card or birds on a
   wire. So the look can change completely without touching the logic. → [The world](world.md)
4. **Money is set aside before it is spent.** A call to Claude happens only if its worst case fits under your limits. → [Claude](claude.md)
5. **Chat is data, never an order.** Strangers write it. Only you can command, and only you can start work on your repository.
   → [Security and privacy](safety.md)

## Follow one message

Vee writes "Ene, what game is this?" in your chat.

1. **The sense.** The Twitch node turns the message into a signal, "chat: Vee wrote this", and gives it to the hub.
2. **Everybody who cares hears it, at the same time.** One node draws the line on screen. One lets a bird land on the wire. One notes that
   chat is active, for votes and hints.
3. **The agent.** The responder hears it too and finds a persona's name in it. It checks that Vee did not just get an answer and that there
   is money left. Then it asks Claude.
4. **The offer.** Claude's answer comes back. The responder cleans it and offers it as a reply. It does not speak.
5. **The mouth.** It has one offer for a reply, and perhaps others that wait. When nobody is talking, it says the most important one.
6. **What you see and hear.** Because a line began, one node shows the caption and Ene's picture, and another makes the sound.
7. **The end.** When the line is over, the mouth says so. Whoever waited for a quiet moment now has one.

Each step is caused by the one before, and the hub remembers that chain. If a moderator deletes Vee's message at any point, every node that
holds something of it lets go.

## The words

| Word | Means |
|---|---|
| **Signal** | One piece of news. It never changes after it was said |
| **Topic** | The kind of a signal, such as "chat" or "a vote opened" |
| **Node** | A part that hears topics and says topics |
| **Sense**, **mind**, **agent** | A node that reports, one that decides, and one that asks Claude |
| **Feature** | Something that you turn on with a table in `pulse.toml`. It is one or more nodes |
| **Persona** | A character. It is a name, a personality, pictures and a voice, and not a node |
| **Stage** | The hub's list of everything that is true on screen now |
| **Prop** | One entry of that list. A node owns it |
| **Fact** | What a prop can be, such as a vote or a caption |
| **The world** | The canvas over your picture, which is the web page |
| **Component** | Something on the canvas that reads facts and draws them its own way, such as the wires |
| **Effect** | Something with a name that crosses the picture and ends by itself, such as rain |
| **Theme** | Colours and fonts |
| **Session**, **task** | A job for Claude on your API key, and one on your subscription |

Words that are not used: "world node", "world feature", "widget", "scene".

## Where does a new idea go?

Ask in this order:

1. Is it another way to show what is known already? It is a component.
2. Does the owner turn it on? It is a feature. What decides something in it is a node.
3. Is it there while something is true? It is a prop.
4. Does it happen, and pass? It is an effect.

[Changing Pulse](changing-pulse.md) has the steps.

## What Pulse is not

These are decided. Only the owner reopens them.

- **One mouth and one shared view.** No private audio for anybody. Several personas are fine, and all are alike.
- **Viewers act only through chat.** They have no page of their own.
- **OBS does the video**: screen and camera capture, and transitions.
- **No accounts, cloud sync, admin page, installer or database.** The project before Pulse had 170 admin files for settings that nobody
  changed.
- **Settings are read once, at the start.** Live reload would make a second copy of them, which was the old project's most repeated bug.
- **Keys stay in `pulse.toml`**, because there should be one place to paste them.
- **The old project is no model.** It is at the tag `legacy-final`. Read it for lessons and do not port it.
