# Answering

`[responder]` lets your personas answer you, and viewers who say their name. The answer is a caption, and it is spoken if they
have [a voice](voice.md). It **costs money**.

- **You** talk with [your mic](mic.md) or with `!talk <text>`. You are always answered, by `main` if you name nobody.
- **Viewers** write a name in chat: "Ene, what game is this?". They wait for each other, and your answer never waits for theirs.

They remember the last few things that were said, for ten minutes or until the hub stops. With [`[digest]`](digest.md) they also
know about earlier streams, and with [`[session]`](session.md) and [`[task]`](task.md) about
the jobs under way.

## What runs it

`responder` hears chat, what a moderator removes, your commands, what you set with `!now`, and the lines that are said. It asks
Claude for an answer and offers it to be said. If somebody gets no answer, the hub's log has the reason.

Claude gets the text of the message without the viewer's name. Links, mentions and what `deny` forbids are left out of the answer.

## What it needs

[A persona](persona.md) and [an API key](../claude.md). For viewers, [`[twitch]`](twitch.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `model` | `"haiku"` | `"haiku"`, `"sonnet"` or `"opus"`, see [models](../claude.md#models) |
| `gap_seconds` | `30` | The least time between two answers to viewers |
| `viewer_gap_seconds` | `120` | The least time before the same viewer is answered again |
| `max_usd` | `0.5` | The most to spend in any 24 hours |

## If it does not work

Look in `cache/pulse.log`:

| What you see | What to do |
|---|---|
| `a viewer got no answer` | The reason is on the same line, such as one of the two gaps above |
| `no reply` | The call failed or reached a [limit](../claude.md#limits). The reason is on the same line |
| Nothing at all | The message did not have a persona's name, or the hub did not get it. See [`[twitch]`](twitch.md) |

## Why

- **Off until you add it**, because it can cost far more than the recaps. For the same reason it answers only a message with a name.
- **You never wait for a viewer.** Your answer and one viewer's are made side by side, and both must fit under the limit.
- **What they remember** is the last 6 exchanges of 10 minutes. A line counts once somebody has begun to say it, also if `!shush` cut
  it. An answer to a viewer may draw on what other viewers asked, which was public, but never on your words. You may have turned the
  captions off.
- **5 seconds with Haiku.** On 2026-12-22, 90 answers took 1.0 second (median) and 1.3 (longest) on one PC. The limit is about four times
  that, for a busy hour. The 20 seconds of the other models are reasoned and not measured. `cargo run -p pulse-agents --example
  reply_times` measures your model.
- **10 seconds with a lookup.** Of 150 questions on the same day, 149 were answered in 1.4 seconds (median) and 4.9 (longest).
