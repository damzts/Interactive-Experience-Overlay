# Reading your chat

`[twitch]` connects Pulse to the chat of your channel. Nothing is shown because of it alone. The other features use
what it reads.

## What runs it

`twitch` hears nothing from the rest of Pulse. It tells everybody else about three things, unless
[an account that you ignore](#ignore-bots) did them:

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
| `client_id` | none | The Client ID of your app on dev.twitch.tv, to thank [new followers](events.md#set-up-new-followers) |
| `ignore` | none | The login names of accounts whose chat is only shown, see [Ignore bots](#ignore-bots) |

To be recognised in a channel that is not yours, see [who can command](../commands.md#who-can-command).

### Ignore bots

A bot that writes in your chat, such as Nightbot, looks like a viewer to Pulse. So a persona may read it aloud or answer it, and it
makes chat look active. Put its login name in `ignore`, the one in the address of its Twitch page:

```toml
[twitch]
channel = "your_channel"
ignore = ["nightbot", "streamelements"]
```

Capitals make no difference, and an `@` before the name does no harm. Of an account on the list:

- **Chat** is still shown, if you have [`[chat]`](chat.md). It brings no bird, and nobody reads it aloud or answers it. It is in no
  recap, no memory and no vote, it brings no effect, and it does not count as active chat or in a bet of a
  [huddle](huddle.md).
- **Follows, subs, gifts and raids** are left out, as if they had not happened: no thanks, no effect and no flock. A sub that a
  viewer gives to the account is still thanked, because the viewer gave it.

You cannot ignore yourself. Your own channel on the list stops the start, and the account under `user_id` of `[host]` still counts
if its name is on the list.

A login name can change on Twitch. If an account comes back under another name, change the list.

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `set channel under [twitch]` | Write your channel's name |
| The hub does not start, `is no login name` | Correct the entry of `ignore` with this number |
| No chat arrives, and the hub's window has no `joined twitch chat` | Check the spelling of `channel`. Pulse cannot tell that a channel does not exist |
| `twitch session ended` | The connection was lost. Pulse connects again by itself |

## Why

- **Ignored accounts.** Their chat is still shown, because you see in OBS what is in chat. It brings no bird, because the birds are how
  a viewer sees that chat is alive. If such an account raids, there is no flock.
- **No news on a timer.** The node waits for the connection. Windows wakes a program only every 15.6 ms, so a timer made each message
  9 to 13 ms later.
- **A quiet connection is tested.** After 45 seconds without a word Pulse asks Twitch for an answer, and connects again if none comes
  in 10.
- **Twitch may repeat itself.** A message counts once, by its id. The single gifts of a gift bomb are left out, because the summary says
  the same and 100 of them would use up the node's rate.
