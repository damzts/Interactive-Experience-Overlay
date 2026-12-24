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

## What runs it

`hints` shows the hints in turn, for 20 seconds each, while chat is active: at least two people wrote in the last five minutes. [`system.toml`](../system.md) has these numbers.
`vote` tells it when a vote is coming, and only if enough people are there for the vote to open.

While a vote, a session or a task is on screen, hints are hidden. A session can take long, and there are no hints until its card leaves.
If an answer or a recap fails, for example because its `max_usd` is reached, its hint rests for 15 minutes.

The text is in Spanish or English. The first of the two in `languages` of the [`main` persona](persona.md) decides, and without one
it is English. The signs of a [vote](vote.md) follow the same rule.

## What it needs

[`[twitch]`](twitch.md), and at least one of the features in the table.

## Settings

| Setting | Default | Does |
|---|---|---|
| `every_minutes` | `10` | The time from one hint to the next, 1 or more |

## Why

- Two people make an active chat here, because you or a bot alone are none. A vote needs its `min_voters`.
- Nobody says the hints aloud. They would hold the mouth, and a voice may cost something.
- Subs are not hinted at, because asking for money is yours to decide.
- `viewers::can` in the code is the list. A feature that viewers can use adds itself there.
