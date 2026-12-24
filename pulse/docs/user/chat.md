# Chat on screen

`[chat]` shows the newest messages of your chat for some seconds each. When chat is too fast to read, as in a raid, it
shows only the newest ones. Viewers keep the colours that they chose on Twitch.

At most 15 new lines appear in a second. A line is cut when it gets too long for its place. `!clear` wipes them all.

## What it needs

[`[twitch]`](twitch.md), or there is nothing to show. For `!clear`, also [a persona](persona.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `lines` | `8` | Messages on screen at once, 1 to 8 |
| `seconds` | `8` | How long a message stays, if no newer one takes its place |
| `commands` | `true` | `false` hides messages that begin with a command, such as `!vote`, `!1` or `!discord`. They work all the same |

To move or resize it, see [the overlay](overlay.md).

---

How it works inside: [The world](../developer/world.md#chat-lines).
