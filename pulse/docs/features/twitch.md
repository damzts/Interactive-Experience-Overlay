# Reading your chat

`[twitch]` connects Pulse to the chat of your channel. Nothing is shown because of it alone. The other features use
what it reads.

## What runs it

`twitch` hears nothing from the rest of Pulse. It tells everybody else about three things:

- a message, with the name, badges and colour of who wrote it
- a sub, a resub, gift subs, a raid, or with `client_id` a new follower
- what a moderator removed: a message, all messages of one viewer, or the whole chat. Every feature then forgets it.

Pulse never records chat.

## What it needs

Your channel's name. It reads chat without a login, so it cannot write in chat, and it does not see channel points.
For new followers it needs a login, which [the page about thanks](events.md#set-up-new-followers) explains.

## Settings

| Setting | Default | Does |
|---|---|---|
| `channel` | none, you must set it | Your channel's name, as in the address of your Twitch page and without `#` |
| `client_id` | none | The Client ID of your app on dev.twitch.tv, so that she thanks [new followers](events.md#set-up-new-followers) |

To be recognised in a channel that is not yours, see [who can command](../commands.md#who-can-command).

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `set channel under [twitch]` | Write your channel's name |
| No chat arrives, and the hub's window has no `joined twitch chat` | Check the spelling of `channel`. Pulse cannot tell that a channel does not exist |
| `twitch session ended` | The connection was lost. Pulse connects again by itself |
