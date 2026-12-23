# She thanks people

`[events]` makes her react to subs, resubs, gift subs and raids. She thanks for everything that comes in while she waits to
speak in one line, with the biggest news first.

## What runs it

`thanks` hears what happens on Twitch and when a line has ended. It offers her a line that goes before everything else, and one
at a time.

## What it needs

[`[persona]`](persona.md), [`[twitch]`](twitch.md), and `phrasebook.toml`, which comes with Pulse. Follows and channel points
need a Twitch login, which Pulse does not have.

## Settings

| Setting | Default | Does |
|---|---|---|
| `phrasebook` | `"phrasebook.toml"` | The file whose `[events]` table has your lines, next to `pulse.toml` |

Without your own lines she uses built-in ones in English. To write your own, remove the `#` in front of `[events]` at the end of
`phrasebook.toml` and in front of the lines that you want to change:

| List | For | She fills in |
|---|---|---|
| `sub` | a new sub | `{name}` |
| `resub` | a sub that goes on | `{name}`, `{months}` |
| `gift` | one gift sub | `{name}`, `{to}` |
| `gifts` | several gift subs at once | `{name}`, `{count}` |
| `raid` | a raid | `{name}`, `{count}` |
| `also` | what she adds when several things happen at once | `{names}` |

A list replaces her lines for that event, and `[]` keeps her silent about it. `someone` is her word for a giver who stays
anonymous. A name with something from `deny` is not thanked.
