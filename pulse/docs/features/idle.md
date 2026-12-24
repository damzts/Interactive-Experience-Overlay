# Talking when it is quiet

`[idle]` lets your personas say one of the lines in `phrasebook.toml` when nobody has said anything for some time. No model is
asked, so it costs nothing.

## What runs it

`idle` hears only when a persona starts and stops talking. After `seconds` without a line it offers one. Everything else goes
before it, and a line that cannot be said at once is dropped.

Whoever has the turn picks from the lines that it may say. If all of those were said a short time ago, the turn goes to the next
one in `who` who has a line. Nobody says a line that is for somebody else.

## What it needs

[A persona](persona.md), and a phrasebook with at least one line for each one in `who`. `phrasebook.toml` comes with Pulse. It has
lines in English and Spanish for everybody, and some that only Ene, Shintaro or Konoha say. A persona gets those by its id.

## Settings

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who says the lines, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `seconds` | `90` | How long it is quiet before somebody says a line |
| `phrasebook` | `"phrasebook.toml"` | The file with the lines, next to `pulse.toml` |

In the phrasebook, before the lines:

| Setting | Default | Does |
|---|---|---|
| `cooldown_minutes` | `30` | A line is not said again within this |
| `weights` | 1 for each mood | How often each mood comes up. `0` silences a mood |

Then comes a `[[line]]` table for each line:

```toml
[[line]]
text = "Podría estar en mi casa. Con un refresco bien frío."
language = "Spanish"
who = ["shintaro"]
```

| Setting | Default | Does |
|---|---|---|
| `text` | none, you must set it | What is said |
| `language` | any | `"English"` or `"Spanish"`. Only a persona that has it in its [`languages`](persona.md#settings) says the line. A persona without `languages` speaks English |
| `who` | everybody | The ids of the personas who may say it |
| `mood` | `"neutral"` | `neutral`, `happy`, `sad` or `excited`. It picks the picture |
| `event` | none | Makes it a line for [a raid, a sub or a follow](events.md#your-own-lines), and not for when it is quiet |
| `effect` | none | The name of [an effect of the world](world.md#effects) that comes when the line is said, like `"rain"`. Not for a line with `event` |

For a line in a third language, leave `language` out and set `who`.

With an `effect`, a persona changes the world:

```toml
[[line]]
text = "It is far too dry in here."
effect = "rain"
```

If [the effect](world.md#effects) is off, the line is said and nothing else happens.

## If it does not work

| What you see | What to do |
|---|---|
| `has no line that it may say` from `--check` | Every line is in a language that this persona does not have in `languages`, is for somebody else, or has a mood with weight `0`. Add one |
| `lines for somebody who is not on stream` from `--check` | Nothing, if you took that persona out. If not, correct the id in `who` |
| `the table [events] is gone from this file` | Your phrasebook is from an older Pulse. The message has the lines to put in its place |

## Why

- Lines without a `language` or `who` are for everybody. `--check` only names the ids that nobody has, because the phrasebook that
  comes with Pulse has lines for three personas.
- An `effect` comes from a line that you wrote. No model chooses one, because what it reads has words of chat in it.
