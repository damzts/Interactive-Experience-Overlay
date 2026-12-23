# Recaps, chat's questions and memory

`[digest]` reads what chat wrote and does three things with it. It **costs money**.

- **Recaps.** A persona sums up chat in a sentence or two, every 10 minutes if it moved, or when you say `!digest`.
- **Chat's questions.** The questions that chat left open are kept. When nobody has talked for some seconds a persona passes one
  on: "Chat wants to know: ...". Answer aloud or in chat, without saying a name, and the same persona adds "That one was for Vee."
  Each question is asked once, and let go if you do not answer.
- **Memory.** They remember earlier streams: topics, running jokes and what you are working on, but no viewers and no chat
  messages.

## What runs it

- `chat-digest` hears chat, what a moderator removes, your commands, and what is said. It asks Claude for the recap and offers
  it to be said. It also writes the memory.
- `chat-asker` hears the finished recap, and that you or a persona talk. It offers the questions, and asks no model.

## What it needs

[A persona](persona.md), [`[twitch]`](twitch.md) and [an API key](../claude.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who says the recaps and asks chat's questions, like `["ene", "shintaro"]`. Several take turns, see [who does what](persona.md#who-does-what) |
| `model` | `"haiku"` | `"haiku"`, `"sonnet"` or `"opus"`, see [models](../claude.md#models) |
| `every_minutes` | `10` | The time between two recaps. `0` is only on `!digest` |
| `min_messages` | `8` | Fewer new messages than this get no recap by themselves |
| `ask` | `true` | `false` turns chat's questions off |
| `ask_every_minutes` | `4` | The least time between two questions, 1 or more |
| `remember` | `true` | `false` turns the memory of earlier streams off |
| `max_usd` | `0.5` | The most to spend in any 24 hours |

### What they remember

The memory is one small file that you can read, `cache/memory.json`, and it never grows past a page or two. All your personas
share it, in answers and in [banter](banter.md). It also keeps how each [session](session.md) and [task](task.md) ended, so you can ask any of them
"what did the coder do?" or "what do you think of it?". One with `on_stream = false` leaves nothing in it.

What you told them is in it only while `captions` under [`[mic]`](mic.md) are on. `!forget` empties it, for good.

## If it does not work

`no digest` in `cache/pulse.log` has the reason on the same line, such as a limit that is used up.
