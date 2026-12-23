# The world

`[world]` puts a telephone line over the top of the picture, with a pole at the right edge. It stays on screen, and the game shows
through everywhere else.

Each message in chat is a bird. It lands on the line, the line shakes, and it flies off after 45 seconds. There are 12 birds at
most. When the line is full, the bird that has sat longest hops for a new message and stays.

Nothing moves without a reason. While nobody writes, the page draws nothing new, so it takes no power from your game.

## What runs it

`world-keeper` puts the line, the pole and the birds on screen. It hears only that a message came, not who wrote it or what it says.

## What it needs

Nothing. Without [`[twitch]`](twitch.md) there are no birds.

There is nothing to set. The colours come from [the theme](../overlay.md#change-the-look). To place it alone in OBS, use
[`?area=sky`](../overlay.md#one-source-for-each-part). Cards at the top right cover a part of the line while they are there.
