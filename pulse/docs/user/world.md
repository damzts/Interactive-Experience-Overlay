# The world

The world is the canvas over your picture. It is always there, and the game shows through everywhere else. In `world.toml`, beside
`pulse.toml`, you say what is on it, how it looks and what can happen there. The file holds no keys.

## Components

A component reads what is true, such as an open vote, and draws it its own way. Each is on when its table is in
[`world.toml`](settings.md#worldtoml), which says what each one shows. At first the wires, chat, the persona and the captions are on.

If two of them show the same thing, you see it twice. So turn on a card where you do not want the wires, or turn the wires off. A
component without the feature that it needs is told in the hub's window at the start, and by `--check`.

[The overlay](overlay.md#the-components) says where each one is, what it needs, and how to move it.

## The wires

`[components.wires]` puts a telephone line over the top of the picture, with a pole at the right edge. It fills the canvas, so it has no
position.

Each message in chat is a bird, except those of [accounts that you ignore](twitch.md#ignore-bots). It lands on the line, the line
shakes, and after a while it flies off. When the line is full, the bird that has sat
longest hops for a new message and stays. In a [vote](vote.md) a bird flies to the sign of each answer that gets a vote. A page that
you open later starts with an empty line.

When a persona talks, her voice runs along the line, and the birds turn to her. The line shakes as loud as she is. In a browser
without sound, and before her first voice, it goes by the letters.

Nothing moves without a reason. While nobody writes, the page draws nothing new, so it takes no power from your game.

On the pole is a box with a lamp and a dial, which are dark and empty without [`[backstage]`](backstage.md). A
[session](session.md) or a [task](task.md) that is under way has a tag below the box.

## Effects

An effect crosses the whole picture once, stays at the top, and ends by itself. For example, say "make it rain" or "que llueva", or
type `!effect rain`. Chat can choose one in a [vote](vote.md) on the weather.

- In the **rain** drops fall under a dark sky.
- In the **wind** leaves fly by.
- With **static** the picture tears whenever something happens.

An effect is about the whole world. What is on screen does not react to it.

All effects are on without a table. [The list of effects](settings.md#the-effects) has them, with the words for each in English and Spanish, and how
long it lasts.

What happens on Twitch brings effects too:

- A new **follower** sends a **spark** along the top of the picture. It is short, because follows come often.
- A **sub**, a resub or a gift lights **lanterns** along the top.
- A **raid** launches **fireworks** over the whole picture. Its viewers land on the line as a flock, one bird for
  each up to a limit, and the line sags under them. On a tall
  canvas the line is short, and those who find no room fly by.

A **persona** brings an effect when she says a line of yours [that names it](idle.md).

You can open an effect to **viewers**, who then type `!effect rain`. See [Open an effect to viewers](#open-an-effect-to-viewers).

They show no name. If [`[events]`](events.md) is on, a persona says who it was. Rain, wind and static are long. The
others are short, and can pass over them.

Only one long effect is on at a time, and after its end the same one rests for a while. An effect that you ask for
too early does not happen, and is not kept for later. What chat chose in a vote always happens, and ends the one that is on.

## What it needs

Nothing. Without a `world.toml` Pulse uses the one that it was built with. Without [`[twitch]`](twitch.md) there are no birds, and only you bring effects. Followers also need
[a login on Twitch](events.md#set-up-new-followers). To bring an effect yourself you need [a persona](persona.md), as for
[every command](commands.md).

The colours come from [the theme](overlay.md#change-the-look). To place the wires alone in OBS, use
[`?area=wires`](overlay.md#one-source-for-each-component), and `?area=effects` for the effects. Cards and the window of a
question hang from the line beside the pole. In the source with everything, chat lines that something hangs over are hidden meanwhile.

## Your own components, effects and themes

Put them in a folder `my-world` beside `pulse.toml`. It is laid out like `world/`, and nothing has to be built. Pulse reads it at the
start, so restart the hub after a change.

```
my-world/
    components/clock/component.toml  clock.js  clock.css
    effects.toml
    effects/snow.js
    themes/night.css
```

- **A component** is a folder. `component.toml` says what it shows, what it needs, and where it is. Then turn it on with
  `[components.clock]` in `world.toml`. This one shows how many messages there were:

  ```toml
  # component.toml
  shows = ["crowd"]
  position = { x = 80, y = 85, width = 16, height = 10 }
  ```

  ```js
  // clock.js
  import { from } from "../../facts.js";
  import * as card from "../../kinds/card.js";

  export const kinds = { card };
  export default from({
    crowd: ({ messages }) => [{ kind: "card", props: { title: "Messages", text: String(messages) } }],
  });
  ```

  `clock.css` may be empty. The folders in `world/components/` are more examples. The hint is the smallest.
- **An effect** is a file, and an entry in `effects.toml` like those in `world/effects.toml`.
- **A theme** is a stylesheet that sets the properties under `:root` of `world/world.css`. Then `theme = "night"` and `!theme night` work.

Each needs a name that Pulse does not use yet. If something is missing, the hub does not start and says which file. `--check` lists what it
found.

A component is a program that runs in the page. It can see all that is on screen, so use only one that you trust.

## Settings

All of them are in [`world.toml`](settings.md#worldtoml). To change one effect, add a table with its name, such as `[effects.static]`.

`by` replaces the whole list of that effect. So this makes it rain in a raid, also when you or a vote bring it, and leaves the
fireworks to you:

```toml
[effects.rain]
by = ["vote", "host", "raid"]

[effects.fireworks]
by = ["host"]
```

An event brings every effect that names it. What you turn off in `[events]` still brings its effect. The hub's window says so at
the start, and so does `--check`.

### Only for big events

With `least` a raid of fewer than five viewers launches no fireworks. Its birds still come:

```toml
[effects.fireworks]
least = 5
```

A follow, a sub and a single gift have no size, and neither has what you, a vote or a persona bring. So `least` does not hold them
back. To have lanterns for five gifts or more and for nothing else, leave the rest out of `by`:

```toml
[effects.lanterns]
by = ["gifts"]
least = 5
```

What a persona says about the event has [a `least` of its own](events.md#each-kind-by-itself).

### Open an effect to viewers

No effect is open to viewers until you add `"viewer"` to its `by`:

```toml
viewers_rest_seconds = 120    # above the first [table]

[effects.rain]
by = ["vote", "host", "viewer"]
```

Then anybody in chat can type `!effect rain` or `!effect lluvia`. After an effect that a viewer brought, no viewer can bring another
one for `viewers_rest_seconds`, whoever they are, and the effect also has its own rest. The time counts from the end of the effect.
Viewers never end an effect that is on. What you, a vote or an event brings ends a long effect of theirs. If
[`[hints]`](hints.md) is on, a card tells viewers what to type.

## If it does not work

`an effect does not happen` in the hub's window is followed by the reason. A name in `world.toml` that is no effect or no
component stops the start, and the hub lists the names that exist.

`theme` and `[world]` were in `pulse.toml` before. If they are still there, the hub does not start. Delete them there, and set the theme and
the effects in `world.toml`.

---

How it works inside: [The world](../developer/world.md).
