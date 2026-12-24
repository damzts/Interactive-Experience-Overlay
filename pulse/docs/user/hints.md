# Hints for viewers

`[hints]` shows a card at the top right now and then, with one thing that viewers can do. It uses no model, so it costs nothing.

| Hint | Shown when |
|---|---|
| Call a persona by name | [`[responder]`](responder.md) is on. Each persona has its own hint |
| Write something, which may be read aloud | [`[reader]`](reader.md) is on, somebody in its `who` has [a voice](voice.md), and `every` is not `0` |
| Leave a question for you | [`[digest]`](digest.md) is on with `ask`, and `every_minutes` is not `0` |
| Move the world on screen with a message | [the wires](world.md#the-wires) are on |
| Bring an effect with `!effect` | [`world.toml`](world.md#open-an-effect-to-viewers) has an effect that is open to viewers |
| A vote opens in one or two minutes | [`[vote]`](vote.md) is about to ask by itself. This one does not wait for its turn |

Your own commands are never shown.

Each hint stays for 20 seconds, and only while chat is active: at least two people wrote in the last five minutes. A hint makes room
for the card of a session or a task. If an answer or a recap fails, for example because its `max_usd` is reached, its hint rests for
15 minutes. The text is in Spanish or English, like the signs of a [vote](vote.md).

## What it needs

[`[twitch]`](twitch.md), and at least one of the features in the table.

## Settings

| Setting | Default | Does |
|---|---|---|
| `every_minutes` | `10` | The time from one hint to the next, 1 or more |

---

How it works inside: [The world](../developer/world.md#hints).
