# A window for a viewer's question

`[desk]` opens a small window with a viewer's question while a persona thinks and answers. A cursor picks the message in chat, and
the window shows what Claude is thinking about. It closes when the persona has answered.

There is one window at a time. A question that comes meanwhile is answered without one.

If a moderator removes the message, the window goes blank and closes.

## What it needs

[`[responder]`](responder.md). For the cursor to pick the message, [`[chat]`](chat.md) on the same page.

## Settings

| Setting | Default | Does |
|---|---|---|
| `cooldown_seconds` | `0` | The least time from the end of one window to the next. Questions still get an answer in between |

With [the wires](world.md#the-wires) the window hangs from the line. To place it in OBS, turn on `[components.question-card]` and use
[`?area=question-card`](overlay.md#one-source-for-each-component).

---

How it works inside: [The world](../developer/world.md#the-window-for-a-question).
