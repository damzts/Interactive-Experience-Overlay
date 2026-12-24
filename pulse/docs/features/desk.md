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

With [the wires](world.md#the-wires) the window hangs from the line. To place it in OBS, turn on `[components.question-card]` and use
[`?area=question-card`](../overlay.md#one-source-for-each-component).

## Why

The project before Pulse had a desktop of windows, and that is the part that went wrong. These rules are its lessons.

- A window is open because of something that happens, and for as long as that lasts. Nothing opens one by a timer or to fill silence.
- It is a frame with text and not an app. It has no focus, no order and no content of its own. A second cause must fit in this frame.
- It ends after 60 seconds of waiting or 45 of speaking, if its real end was missed.
- The cursor is only drawn. It waits 0.3 seconds for the message to appear in chat, and then goes without it.
- What a moderator removes is blanked before the window closes, so that nobody reads it during the movement.
- What you say gets no window, because the captions show it already.
- `[desk]` is a table of its own, because it puts viewers' words over the game in a new place.
