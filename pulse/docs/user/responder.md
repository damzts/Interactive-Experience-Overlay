# Answering

`[responder]` lets your personas answer you, and viewers who say their name. The answer is a caption, and it is spoken if they
have [a voice](voice.md). It **costs money**.

- **You** talk with [your mic](mic.md) or with `!talk <text>`. You are always answered, by `main` if you name nobody.
- **Viewers** write a name in chat: "Ene, what game is this?". They wait for each other, and your answer never waits for theirs.

They remember the last few things that were said, for some minutes or until the hub stops. With [`[digest]`](digest.md) they also
know about earlier streams, and with [`[session]`](session.md) and [`[task]`](task.md) about
the jobs under way.

Links, mentions and what `deny` forbids are left out of an answer. Claude never gets the name of the viewer.

## What it needs

[A persona](persona.md) and [an API key](claude.md). For viewers, [`[twitch]`](twitch.md).

## Settings

They are under `[responder]` in [`pulse.toml`](settings.md#pulsetoml).

## If it does not work

Look in `cache/pulse.log`:

| What you see | What to do |
|---|---|
| `a viewer got no answer` | The reason is on the same line, such as `gap_seconds` |
| `no reply` | The call failed or reached a [limit](claude.md#limits). The reason is on the same line |
| Nothing at all | The message did not have a persona's name, or the hub did not get it. See [`[twitch]`](twitch.md) |

---

How it works inside: [Claude](../developer/claude.md#answers).
