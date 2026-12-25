# Talking when it is quiet

`[idle]` lets your personas say one of the lines in `phrasebook.toml` when nobody has said anything for some time. No model is
asked, so it costs nothing.

Everything else goes before such a line, and one that cannot be said at once is dropped. If the persona whose turn it is has no fresh
line, the turn goes to the next one in `who`. Nobody says a line that is for somebody else.

## What it needs

[A persona](persona.md), and a phrasebook with at least one line for each one in `who`. `phrasebook.toml` comes with Pulse. It has
lines in English and Spanish for everybody, and some that only Ene, Shintaro or Konoha say. A persona gets those by its id.

## Settings

They are under `[idle]` in [`pulse.toml`](settings.md#pulsetoml).

The lines are in `phrasebook.toml`. Its first lines explain everything that you can set there. A line looks like this:

```toml
[[line]]
text = "Podría estar en mi casa. Con un refresco bien frío."
language = "Spanish"
who = ["shintaro"]
```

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

---

How it works inside: [Speaking](../developer/speaking.md#lines-that-you-wrote).
