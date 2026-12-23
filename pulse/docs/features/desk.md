# A window for a viewer's question

`[desk]` opens a small window with a viewer's question while a persona thinks and answers. A cursor picks the message in chat, and
the window shows what Claude is thinking about. It closes when the persona has answered.

There is one window at a time. A question that comes meanwhile is answered without one.

## What runs it

`desk` hears which question the [responder](responder.md) took, what Claude is thinking about, and when the answer is said. It
opens and closes the window, and nothing else does. If a moderator removes the message, the window goes blank and closes.

## What it needs

[`[responder]`](responder.md). For the cursor to pick the message, [`[chat]`](chat.md) on the same page.

## Settings

| Setting | Default | Does |
|---|---|---|
| `cooldown_seconds` | `0` | The least time from the end of one window to the next. Questions still get an answer in between |

With [`[world]`](world.md) the window hangs from the line. To place it in OBS, use
[`?area=desk`](../overlay.md#one-source-for-each-part).
