# The world

`[world]` puts a telephone line over the top of the picture, with a pole at the right edge. It stays on screen, and the game shows
through everywhere else.

Each message in chat is a bird. It lands on the line, the line shakes, and it flies off after 45 seconds. There are 12 birds at
most. When the line is full, the bird that has sat longest hops for a new message and stays.

Nothing moves without a reason. While nobody writes, the page draws nothing new, so it takes no power from your game.

## Effects

An effect crosses the whole picture once, stays at the top, and ends by itself. For example, say "make it rain" or "que llueva", or
type `!effect rain`. Chat can choose one in a [vote](vote.md) on the weather.

- In the **rain** the line drips and the persona gets wet.
- In the **wind** leaves fly by, and the line, the chat and the persona lean.
- With **static** the line and the text tear whenever something happens.

[The list of effects](../../world/effects.toml) has all of them, with the words for each in English and Spanish, and how long it
lasts. These three take three minutes.

Only one long effect is on at a time, and after its end the same one rests for a while. An effect that you ask for
too early does not happen, and is not kept for later. What chat chose in a vote always happens, and ends the one that is on.

## What runs it

`world-keeper` puts the line, the pole and the birds on screen, and decides whether an effect happens. Of chat it hears only that
a message came, not who wrote it or what it says.

## What it needs

Nothing. Without [`[twitch]`](twitch.md) there are no birds. To bring an effect yourself you need [a persona](persona.md), as for
[every command](../commands.md).

The colours come from [the theme](../overlay.md#change-the-look). To place it alone in OBS, use
[`?area=sky`](../overlay.md#one-source-for-each-part). An effect then changes only this part, not a chat or a
persona in a source of its own. Cards at the top right cover a part of the line while they are there.

## Settings

`[world]` alone is enough. For one effect, add a table with its name, such as `[world.effects.static]`:

| Setting | Default | Does |
|---|---|---|
| `on` | `true` | `false` turns this effect off for everybody |
| `by` | `["vote", "host"]` | Who may bring it: chat in a vote, or you. `["host"]` keeps it out of votes |

## If it does not work

`an effect does not happen` in the hub's window is followed by the reason. A name in `pulse.toml` that is no effect stops the
start, and the hub lists the names that exist.
