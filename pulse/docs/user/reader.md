# Reading chat aloud

`[reader]` lets your personas read viewers' messages aloud when nobody is talking: "Vee says: ...". `!read` asks for a recent one
now, and "Shintaro, read chat" makes him read it.

When it has been quiet for a moment, somebody reads the newest message that is fit to say. Links, mentions and emote names are left
out. Commands, your own messages, long messages and those with something from `deny` are skipped. A message that has waited too long
is not read unasked.

## What it needs

[A persona](persona.md) and [`[twitch]`](twitch.md).

## Settings

They are under `[reader]` in [`pulse.toml`](settings.md#pulsetoml).

`!read` does not wait for any of them.

---

How it works inside: [Speaking](../developer/speaking.md#reading-chat-aloud).
