# Votes

`[vote]` lets chat decide on the weather of [the world](world.md) or on the theme. A persona announces the vote. A sign for
each answer hangs from the line, with its number and its count.

The bird of each vote sits on its sign, and the answer with the most votes hangs lowest. A sign has room for a few birds only, so
the number is what counts. When the vote is over, the winner stays up beside the result. Without `[world]`, or in a source of its
own with `?area=board`, the signs are rows at the top right.

To vote, a viewer types `!1`, `!2` and so on, and nothing else. Each viewer counts once, and the last vote stands. With fewer
than three voters nothing changes, and a tie is drawn by lot.

- **Weather** is one of [the effects of the world](world.md#effects), such as rain. The winner lasts three minutes.
- **Theme** is [how the overlay looks](../overlay.md#change-the-look). The winner stays until the next vote or your `!theme`.

## What runs it

`vote` hears chat, where it looks only for the numbers, and your `!vote`. It draws the signs, offers the lines that announce the
vote and the result, and tells `world-keeper` or `theme` what won. It also
tells `world-keeper` on which sign the bird of a vote belongs.

The signs are in Spanish or English, the first of the two in `languages` of the [`main` persona](persona.md). What is said about
the vote is in the language of whoever says it, found in the same way. Without either language, it is English. Themes keep
their names, because `!theme` takes those.

It asks by itself when at least `min_voters` people wrote in the last five minutes. With [`[hints]`](hints.md), a card says so one
to two minutes before.

## What it needs

[`[twitch]`](twitch.md). For the weather, [`[world]`](world.md) with two effects or more that
chat may bring. Without it, only the theme is asked about. For `!vote` and the announcements,
[a persona](persona.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who announces the vote and its result, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `about` | `["weather", "theme"]` | What to ask about, in turn. If chat must not change your look, set `["weather"]` |
| `every_minutes` | `15` | The time from one vote to the next. `0` is only on `!vote` |
| `seconds` | `60` | How long a vote is open, 10 or more |
| `min_voters` | `3` | Fewer voters change nothing |
| `show_seconds` | `12` | How long the result stays on screen |

## If it does not work

`no vote started` in the hub's window means that one is open already, or that you asked for something that is not in `about`.

## Why

- **`!1` and not `1`**, because a bare number is ordinary chat.
- **A tie is drawn by lot.** The first answer would win too often otherwise.
- **The same vote again sends no bird**, because a sign full of birds with a count of 1 would mislead. When a viewer changes their vote,
  the earlier bird stays, and the number is right.
- **The announcement of a coming vote** is made only if enough people will still count as there when it opens, so it comes true.
- **No text of a viewer** reaches the signs or the persona. Who voted for what is in memory until the vote closes.
