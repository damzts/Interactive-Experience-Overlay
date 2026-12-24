# The world

`[world]` puts a telephone line over the top of the picture, with a pole at the right edge. It stays on screen, and the game shows
through everywhere else.

Each message in chat is a bird, except those of [accounts that you ignore](twitch.md#ignore-bots). It lands on the line, the line
shakes, and it flies off after 45 seconds. There are 12 birds for messages at most. When the line is full, the bird that has sat
longest hops for a new message and stays. In a [vote](vote.md) the bird of a vote sits on the sign of its answer.

When a persona talks, her voice runs along the line, and the birds turn to her. The line shakes as loud as she is. In a browser
without sound, and before her first voice, it goes by the letters.

Nothing moves without a reason. While nobody writes, the page draws nothing new, so it takes no power from your game.

On the pole is a box with a lamp and a dial, which are dark and empty without [`[backstage]`](backstage.md). A
[session](session.md) or a [task](task.md) that is under way has a tag below the box.

## Effects

An effect crosses the whole picture once, stays at the top, and ends by itself. For example, say "make it rain" or "que llueva", or
type `!effect rain`. Chat can choose one in a [vote](vote.md) on the weather.

- In the **rain** the line drips and the persona gets wet.
- In the **wind** leaves fly by, and the line, the chat and the persona lean.
- With **static** the line and the text tear whenever something happens.

[The list of effects](../../world/effects.toml) has all of them, with the words for each in English and Spanish, and how long it
lasts.

What happens on Twitch brings effects too:

- A new **follower** sends a **spark** down the line to the pole. It takes three seconds, because follows come often.
- A **sub**, a resub or a gift lights **lanterns** along the line for 15 seconds.
- A **raid** launches **fireworks** over the whole picture for 14 seconds. Its viewers land on the line as a flock, one bird for
  each and at most 24, and the line sags under them. They leave after 45 seconds. On a tall
  canvas the line is short, and those who find no room fly by.

A **persona** brings an effect when she says a line of yours [that names it](idle.md#settings).

You can open an effect to **viewers**, who then type `!effect rain`. See [Open an effect to viewers](#open-an-effect-to-viewers).

They show no name. If [`[events]`](events.md) is on, a persona says who it was. Rain, wind and static take three minutes. The
others are short, and can pass over them.

Only one long effect is on at a time, and after its end the same one rests for a while. An effect that you ask for
too early does not happen, and is not kept for later. What chat chose in a vote always happens, and ends the one that is on.

## What runs it

`world-keeper` puts the line, the pole and the birds on screen, and decides whether an effect happens. Of chat it hears only that
a message came, not who wrote it or what it says. `herald` hears what happens on Twitch, and asks `world-keeper` for the effects
of it.

## What it needs

Nothing. Without [`[twitch]`](twitch.md) there are no birds, and only you bring effects. Followers also need
[a login on Twitch](events.md#set-up-new-followers). To bring an effect yourself you need [a persona](persona.md), as for
[every command](../commands.md).

The colours come from [the theme](../overlay.md#change-the-look). To place it alone in OBS, use
[`?area=sky`](../overlay.md#one-source-for-each-part). An effect then changes only this part, not a chat or a
persona in a source of its own. On the whole canvas, cards and the window of a
question hang from the line beside the pole, and chat lines that something hangs over are hidden meanwhile.

## Settings

`[world]` alone is enough.

| Setting | Default | Does |
|---|---|---|
| `viewers_rest_seconds` | `120` | How long all viewers wait after an effect that one of them brought |

For one effect, add a table with its name, such as `[world.effects.static]`:

| Setting | Default | Does |
|---|---|---|
| `on` | `true` | `false` turns this effect off for everybody |
| `by` | as in the list | What brings it: `"vote"`, `"host"`, which is you, `"viewer"`, `"persona"`, `"follow"`, `"sub"`, `"resub"`, `"gift"`, `"gifts"` or `"raid"` |
| `seconds` | as in the list | How long it lasts, 3 to 3600. From 30 on it is a long one, and only one of those is on at a time |
| `rest_seconds` | as in the list | The least time from its end until it may come again, 0 to 86400 |
| `least` | none | An event that is smaller does not bring it: viewers for `"raid"`, subs for `"gifts"`, months for `"resub"` |

`by` replaces the whole list of that effect. So this makes it rain in a raid, also when you or a vote bring it, and leaves the
fireworks to you:

```toml
[world.effects.rain]
by = ["vote", "host", "raid"]

[world.effects.fireworks]
by = ["host"]
```

An event brings every effect that names it. What you turn off in `[events]` still brings its effect. The hub's window says so at
the start, and so does `--check`.

### Only for big events

With `least` a raid of fewer than five viewers launches no fireworks. Its birds still come:

```toml
[world.effects.fireworks]
least = 5
```

A follow, a sub and a single gift have no size, and neither has what you, a vote or a persona bring. So `least` does not hold them
back. To have lanterns for five gifts or more and for nothing else, leave the rest out of `by`:

```toml
[world.effects.lanterns]
by = ["gifts"]
least = 5
```

What a persona says about the event has [a `least` of its own](events.md#each-kind-by-itself).

### Open an effect to viewers

No effect is open to viewers until you add `"viewer"` to its `by`:

```toml
[world]
viewers_rest_seconds = 120

[world.effects.rain]
by = ["vote", "host", "viewer"]
```

Then anybody in chat can type `!effect rain` or `!effect lluvia`. After an effect that a viewer brought, no viewer can bring another
one for `viewers_rest_seconds`, whoever they are, and the effect also has its own rest. The time counts from the end of the effect.
Viewers never end an effect that is on. What you, a vote or an event brings ends a long effect of theirs. If
[`[hints]`](hints.md) is on, a card tells viewers what to type.

## If it does not work

`an effect does not happen` in the hub's window is followed by the reason. A name in `pulse.toml` that is no effect stops the
start, and the hub lists the names that exist.
