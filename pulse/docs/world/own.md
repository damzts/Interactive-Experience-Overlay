# Show your own things

What a program of yours says can be on screen in two ways: with a table in `world.toml`, or with a file of your own.

## Show anything, without code

A program says a fact with `stage.put`. A rule can do that too:

```json
{ "id": "boss", "kind": "boss", "props": { "name": "Ogre", "health": { "now": 80, "full": 400 } } }
```

A table in `world.toml` says how it looks. It names the shape of what you have, and never what it means:

```toml
[components.boss]
x = 30
y = 4
[components.boss.draw]
shows = "boss"            # the kind of the fact
as = "number"
title = "{name}"
value = "{health.now}"    # a value inside another one
most = "{health.full}"
warn_below = 100
```

| `as` | Draws | Takes |
|---|---|---|
| `number` | a value, and a bar if it has a `most` | `value`, and if you like `unit`, `least`, `most`, `warn_above`, `warn_below` |
| `dial` | a value on a round dial, to read from far away | `value` and `most`, and if you like `unit`, `least`, `warn_above`, `warn_below` |
| `text` | words | `text`, and if you like `note` |
| `image` | a picture of yours | `file`, its path in the folder `media` of `[cast]`. Or `value` and `steps`, each with a `file` and the number that it is `from` |
| `count` | a picture of yours, several times | `file` and `value`, and if you like `most`. With `value = 3` and `most = 5`, two are dim |
| `list` | a line for each of several things | `rows`, and of each row `text` and if you like `value`. `at_most` lines |
| `bars` | several things compared, with a bar for each | `rows`, and of each row `text` and `value`. The longest bar is full, or one that reaches `most`. `at_most` bars |
| `lights` | a small light for each of several things | `rows`, and of each row `text` and `lit`. `at_most` lights |
| `trend` | how a value went | `value`, and if you like `unit`, `least`, `most`. The last `minutes` |
| `timer` | the time to a moment or since one | `until` or `since`, in milliseconds of 1970 or as a date. `until = "end"` is when the fact itself goes |

- All but `image` and `count` can have a `title`. Every setting is a value, or a text with `{name}` where a value of the fact goes. What is not in the fact stays empty.
- `rows` is a list, such as `"{players}"`. If its rows are plain words, each is `{it}`. If it is names with values, each is `{key}` and `{value}`.
- A light is lit by `true`, by a number above 0, and by any text except an empty one, `false`, `off` and `0`.
- No value is good or bad by itself. Only `warn_above` and `warn_below` change the colour.
- Your pictures sway while there is wind.
- Bars and lights stand in the order of the rows. A bar moves when its value changes.
- Several facts of one kind stand below each other. The theme decides the colours.
- A trend begins again when the page is loaded again.

The fact can pick the picture. This one shows `sky/rain.png` while it rains and `sky/wind.png` in the wind. A picture that is not there is not shown:

```toml
draw = { shows = "effect", as = "image", file = "sky/{effect}.png" }
```

A number can pick it too:

```toml
draw = { shows = "chat", as = "image", value = "{viewers}", steps = [{ from = 0, file = "calm.png" }, { from = 20, file = "wild.png" }] }
```

A break of five minutes needs one rule in `pulse.toml`, and `!brb` starts it. The timer counts down to when the fact goes, so it needs `ttl_ms`:

```toml
[[when]]
hear = "do.brb"
say = "stage.put"
body = { id = "brb", kind = "break", ttl_ms = 300000, props = { title = "Back in" } }
```

```toml
draw = { shows = "break", as = "timer", title = "{title}", until = "end" }
```

For example, a program or a rule says `"props": { "doors": { "Front": "off", "Garden": true } }`, and this draws two lights:

```toml
draw = { shows = "house", as = "lights", title = "Open doors", rows = "{doors}", text = "{key}", lit = "{value}" }
```

## Your own components, effects and themes

For a look of your own, write a component. Put them in a folder `my-world` beside `pulse.toml`. It is laid out like `world/`, and nothing has to be built.

```
my-world/
    components/clock/component.toml  clock.js  clock.css
    effects.toml
    effects/snow.js
    themes/night.css
```

- **A component** is a folder. Turn it on with `[components.clock]`. This one counts messages, and its `clock.css` may be empty:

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

- **An effect of your pictures** is only an entry in `effects.toml`. The pictures are in the folder `media` of `[cast]`:

  ```toml
  [[effect]]
  name = "hearts"
  english = "hearts"
  spanish = "corazones"
  seconds = 12
  rest_seconds = 5
  by = ["raid", "gifts", "host"]
  pictures = ["hearts/a.webp", "hearts/b.webp"]
  moves = "falls"           # or "rises" or "crosses"
  ```

  A bigger raid brings more of them. A short effect is a burst, and a long one a gentle stream. Pictures without a background look best.
- **An effect that you draw yourself** is a file, and an entry in `effects.toml` like those in `world/effects.toml`. With `export const AIR = { wet: 1 }` it says what it does to the air,
  from 0 to 1. The components that come with Pulse heed `wet` and `wind`, so your snow can make the line drip.
- **To heed the air**, a component of yours reads `air("wet")` from `kit.js`, or `var(--air-wet, 0)` in its CSS. It is 0 while there is no such effect.
- **A theme** sets all properties under `:root` of `world/world.css`, those of the captions too. Then `theme = "night"` works.

Restart the hub after a change. Each needs a name that Pulse does not use yet. A component sees all that is on screen, so use only one that you trust.
