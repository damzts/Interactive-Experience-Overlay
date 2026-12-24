# Votes

`[vote]` lets chat decide on the weather of [the world](world.md) or on the theme. A persona announces the vote. A sign for
each answer hangs from the line, with its number and its count.

For each vote a bird flies to its sign, and the answer with the most votes hangs lowest. A sign has room for a few birds only, so
the number is what counts. When the vote is over, the winner stays up beside the result. With
`[components.vote-card]` in [`world.toml`](world.md#components) they are rows at the top left.

To vote, a viewer types `!1`, `!2` and so on, and nothing else. Each viewer counts once, and the last vote stands. With fewer
than three voters nothing changes, and a tie is drawn by lot.

- **Weather** is one of [the effects of the world](world.md#effects), such as rain. The winner lasts three minutes.
- **Theme** is [how the overlay looks](overlay.md#change-the-look). The winner stays until the next vote or your `!theme`.

It asks by itself when at least `min_voters` people wrote in the last five minutes. With [`[hints]`](hints.md), a card says so one
to two minutes before.

The signs are in Spanish or English, the first of the two in `languages` of the [`main` persona](persona.md#the-languages).

## What it needs

[`[twitch]`](twitch.md). For the weather, [`world.toml`](world.md#settings) with two effects or more that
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

---

How it works inside: [The world](../developer/world.md#votes).
