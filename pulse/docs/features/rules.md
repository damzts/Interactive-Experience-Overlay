# Rules

A rule joins two things that know nothing of each other: when one thing is said, use a command or say another. It needs no program. In `pulse.toml`:

```toml
[[when]]
hear = "twitch.event"
is = { kind = "raid" }
do = ["!say {viewers} people came with a raid!", "!effect rain"]

[[when]]
hear = "do.brb"
do = ["!say Back in five minutes", "!clear"]
```

The first acts when a raid comes. The second makes a command of your own: `!brb`.

## Commands

`do` takes one command or a list of them, as you type them in chat.

- **Not every command.** `!session`, `!task`, `!round`, `!cancel` and `!forget` are only for you to type.
- **`!digest`, `!talk`, `!tidy` and `!remember` need `rest_seconds`**, because they cost money or stay in the memory. Those that cost money cannot follow what chat writes.
- **`!effect`** brings only effects that have `"program"` in their `by` in `world.toml`.
- **A number may come from anywhere, a text may not.** `{viewers}` is a number. The name of who raids is a text of a stranger, so a command with it is not used, and
  the log says so. Texts work if you typed them, as in `do.brb`, or if a program of yours said them, and also from `host.now` and `vote.result`.
- **Nobody answers a rule.** What a persona would tell you, such as that chat said nothing new, is only in the log. `!read` leaves the rest of each viewer and persona alone, and lines keep to the limits of the mouth.
- **No rule with `do` can hear `persona.*`**, because what a persona says could start it again.

## Signals

With `say` and `body` a rule says any topic:

```toml
[[when]]
hear = "room.heat"
above = { celsius = 25 }
rest_seconds = 60
say = "stage.put"
body = { id = "hot", kind = "notice", ttl_ms = 8000, props = { title = "It is warm", text = "{celsius} degrees now" } }
```

The wires show a `notice`, and so does `[components.hint-card]`. For a kind of your own, add a table with `draw` in `world.toml`.

Add one `[[when]]` for each rule.

| Setting | What it does |
|---|---|
| `hear` | The topic to wait for. `room.*` is all that begin with `room.` and have one more word |
| `is` | Values of what was heard that must be exactly these |
| `above` | One value of what was heard, and the number that it must be above |
| `rest_seconds` | How long the rule is silent after it spoke. What comes in that time is dropped |
| `do` | The commands to use |
| `say` | In place of `do`, the topic to say |
| `body` | What goes with `say`. `{celsius}` is a value of what was heard, and `{now.celsius}` a value inside another one |

A text that is only `{celsius}` is the value itself, so a number stays a number. A value that is not there is empty, and takes away the one that was on screen.

## What a rule can say

- **Put something on screen:** `stage.put`, with an `id` of your choice. The same `id` again changes it, and what its `props` do not name stays as it was. After `ttl_ms` it goes, and without that it stays.
- **Take it away:** `stage.remove`, with the same `id`.
- **Bring an effect:** `world.ask`, with `body = { effect = "rain" }`. In `world.toml`, the effect must have `"program"` in its `by`.
- **News for your own programs:** any topic that you make up. Another rule can hear it too.

`--check` finds a rule that cannot work, and one whose command nobody would hear. `--watch` shows which one spoke and why: `room.heat (thermometer) > stage.put (rules)`.

## Good to know

- A rule has no memory. What needs more, such as "three times in a minute", is a [program](../use/connect.md).
- Some topics belong to one part of Pulse, such as `persona.speak`. A rule cannot say those while that part is on.
- A rule does not know when a moderator removes a line of chat. So do not put what viewers write on screen with one. `[chat]` does that, and takes the line away again.
- Two rules that answer each other are stopped by the hub after a few steps.
