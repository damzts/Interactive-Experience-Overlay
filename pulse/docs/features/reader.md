# Reading chat aloud

`[reader]` lets your personas read viewers' messages aloud when nobody is talking: "Vee says: ...". `!read` asks for a recent one
now, and "Shintaro, read chat" makes him read it.

## What runs it

`chat-reader` hears chat, what a moderator removes, your commands, and when a persona starts and stops talking. When it has
been quiet for 3 seconds, it offers the newest message that is fit to say to whoever's turn it is.

It leaves out links, mentions and emote names. It skips commands, your own messages, messages over 150 characters, and those
with something from `deny`. After a minute a message is too old to be read unasked.

## What it needs

[A persona](persona.md) and [`[twitch]`](twitch.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who reads, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `every` | `1` | Reads after this many new messages. `0` is only on `!read` |
| `gap_seconds` | `10` | The least time between two messages, 10 or more |
| `viewer_gap_seconds` | `20` | The least time before the same viewer is read again |

`!read` does not wait for any of them.

## Why

- It reads without being asked, because you should not have to drive it.
- `gap_seconds` starts at 10 because the mouth takes one read in 10 seconds. A shorter gap would only lose lines.
- A message whose read-out was dropped is kept, so `!read` still finds it.
