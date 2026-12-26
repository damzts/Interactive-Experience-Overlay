# Rules

A rule joins two things that know nothing of each other: when one thing is said, say another. It needs no program. In `pulse.toml`:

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
| `above` | One value of what was heard, and the number that it must be above. Without it the rule always speaks |
| `rest_seconds` | How long the rule is silent after it spoke. What comes in that time is dropped |
| `say` | The topic to say |
| `body` | What to say. `{celsius}` is a value of what was heard, and `{now.celsius}` a value inside another one |

A text that is only `{celsius}` is the value itself, so a number stays a number. A value that is not there is empty, and takes away the one that was on screen.

## What a rule can say

- **Put something on screen:** `stage.put`, with an `id` of your choice. The same `id` again changes it, and what its `props` do not name stays as it was. After `ttl_ms` it goes, and without that it stays.
- **Take it away:** `stage.remove`, with the same `id`.
- **Bring an effect:** `world.ask`, with `body = { effect = "rain" }`. In `world.toml`, the effect must have `"program"` in its `by`.
- **News for your own programs:** any topic that you make up. Another rule can hear it too.

`--check` finds a rule that cannot work. `--watch` shows which one spoke and why: `room.heat (thermometer) > stage.put (rules)`.

## Good to know

- A rule has one condition and no memory. What needs more, such as "three times in a minute", is a [program](../use/connect.md).
- Some topics belong to one part of Pulse, such as `persona.speak`. A rule cannot say those while that part is on.
- A rule does not know when a moderator removes a line of chat. So do not put what viewers write on screen with one. `[chat]` does that, and takes the line away again.
- Two rules that answer each other are stopped by the hub after a few steps.
