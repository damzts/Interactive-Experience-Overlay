# Talking when it is quiet

`[idle]` lets your personas say one of the lines in `phrasebook.toml` when nobody has said anything for some time. No model is
asked, so it costs nothing.

## What runs it

`idle` hears only when a persona starts and stops talking. After `seconds` without a line it offers one. Everything else goes
before it, and a line that cannot be said at once is dropped.

## What it needs

[A persona](persona.md), and a phrasebook with at least one line. `phrasebook.toml` comes with Pulse.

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

Each line is a `[[line]]` table with a `text` and, if you like, a `mood`: `neutral`, `happy`, `sad` or `excited`.

## If it does not work

`it has no lines` from `--check` means that the phrasebook has no `[[line]]`. Add one with a `text`.
