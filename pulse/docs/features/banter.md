# They talk to each other

`[banter]` lets your characters play a short scene of two to four lines when it is quiet. `!banter the last boss` asks for one
now, about that. It **costs money**: each scene is one request to Claude.

People come first. When you speak, or a character answers somebody or reads chat, the rest of the scene is dropped. The
characters know what you set with `!now`. They do not remember a scene when you ask them about it later.

## What runs it

`banter` hears your commands and the lines that are said. Of chat and your mic it learns only that somebody wrote or spoke. It
asks Claude for the whole scene, and offers each line when the one before has ended.

It starts a scene by itself when nobody has talked for 8 seconds and somebody wrote in the last five minutes.

## What it needs

[`[persona]`](persona.md), at least one [`[cast]`](cast.md) table and [an API key](../claude.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `model` | `"opus"` | `"opus"`, `"sonnet"` or `"haiku"`, see [models](../claude.md#models) |
| `every_minutes` | `15` | The least time between two scenes that they start themselves. `0` is only on `!banter` |
| `max_usd` | `0.5` | The most to spend in any 24 hours |

## If it does not work

`no scene` in `cache/pulse.log` has the reason on the same line, such as a limit that is used up.
