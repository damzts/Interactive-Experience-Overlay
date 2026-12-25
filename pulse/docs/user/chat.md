# Chat on screen

`[chat]` shows the newest messages of your chat for a short time each. When chat is too fast to read, as in a raid, it
shows only the newest ones. Viewers keep the colours that they chose on Twitch.

Only so many new lines appear in a second as can be read. A line is cut when it gets too long for its place. `!clear` wipes them all.

## What it needs

[`[twitch]`](twitch.md), or there is nothing to show. For `!clear`, also [a persona](persona.md).

## Settings

They are under `[chat]` in [`pulse.toml`](settings.md#pulsetoml).

To move or resize it, see [the overlay](overlay.md).

---

How it works inside: [The world](../developer/world.md#chat-lines).
