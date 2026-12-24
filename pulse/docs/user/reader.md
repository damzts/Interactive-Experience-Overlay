# Reading chat aloud

`[reader]` lets your personas read viewers' messages aloud when nobody is talking: "Vee says: ...". `!read` asks for a recent one
now, and "Shintaro, read chat" makes him read it.

When it has been quiet for 3 seconds, somebody reads the newest message that is fit to say. Links, mentions and emote names are left
out. Commands, your own messages, long messages and those with something from `deny` are skipped. After a minute a message is too
old to be read unasked.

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

---

How it works inside: [Speaking](../developer/speaking.md#reading-chat-aloud).
