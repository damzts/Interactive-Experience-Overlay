# She reads chat

`[reader]` lets her read viewers' messages aloud when she is free: "Vee says: ...". `!read` makes her read a recent one now.

## What runs it

`chat-reader` hears chat, what a moderator removes, your commands, and when she starts and stops talking. When she has been
quiet for 3 seconds, it offers her the newest message that is fit to say.

It leaves out links, mentions and emote names. It skips commands, your own messages, messages over 150 characters, and those
with something from `deny`. After a minute a message is too old to be read unasked.

## What it needs

[`[persona]`](persona.md) and [`[twitch]`](twitch.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `every` | `1` | Reads after this many new messages. `0` is only on `!read` |
| `gap_seconds` | `10` | The least time between two messages, 10 or more |
| `viewer_gap_seconds` | `20` | The least time before the same viewer is read again |

`!read` does not wait for any of them.
