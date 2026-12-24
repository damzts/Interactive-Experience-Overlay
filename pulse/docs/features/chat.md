# Chat on screen

`[chat]` shows the newest messages of your chat for some seconds each. When chat is too fast to read, as in a raid, it
shows only the newest ones. Viewers keep the colours that they chose on Twitch.

## What runs it

`chat-wall` hears each message, also those of [accounts that you ignore](twitch.md#ignore-bots), what a moderator removes, and
your `!clear`. It draws at most 15 new lines a second. A message is cut after 80 characters.

## What it needs

[`[twitch]`](twitch.md), or there is nothing to show. For `!clear`, also [a persona](persona.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `lines` | `8` | Messages on screen at once, 1 to 8 |
| `seconds` | `8` | How long a message stays, if no newer one takes its place |
| `commands` | `true` | `false` hides messages that begin with a command, such as `!vote`, `!1` or `!discord`. They work all the same |

To move or resize it, see [the overlay](../overlay.md).

## Why

- 15 new lines a second is the limit, because eight lines that change faster cannot be read. In a raid older messages are never drawn.
- More than eight lines do not fit in the area when they are long.
- `commands = false` also hides the commands of other bots, because to a viewer they are the same. "!!!" is no command.
