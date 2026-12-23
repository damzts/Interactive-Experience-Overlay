# Motes and pulses

Two tables put some life behind everything else on the overlay:

- `[ambiance]` lets small motes drift by. They get busier when chat is lively, calm down while a persona talks, and now and then
  glitch for some seconds.
- `[lens]` lights a small pulse at the right edge of the screen for each chat message.

## What runs it

- `ambiance` hears when a persona starts and stops talking, which weather chat [voted](vote.md) for, and that a message came, but
  not what it says.
- `lens` hears only that a message came.

## What it needs

Nothing. Without [`[twitch]`](twitch.md) there are no pulses, and the motes stay calm.

There is nothing to set. The colours come from [the theme](../overlay.md#change-the-look). To place them alone in OBS, use
[`?area=world`](../overlay.md#one-source-for-each-part).
