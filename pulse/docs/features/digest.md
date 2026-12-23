# Recaps, chat's questions and memory

`[digest]` reads what chat wrote and does three things with it. It **costs money**.

- **Recaps.** She sums up chat in a sentence or two, every 10 minutes if it moved, or when you say `!digest`.
- **Chat's questions.** She keeps the questions that chat left open. When nobody has talked for some seconds she passes one on:
  "Chat wants to know: ...". Answer aloud or in chat, without saying her name, and she adds "That one was for Vee." She asks each
  question once, and lets it go if you do not answer.
- **Memory.** She remembers earlier streams: topics, running jokes and what you are working on, but no viewers and no chat
  messages.

## What runs it

- `chat-digest` hears chat, what a moderator removes, your commands, and what is said. It asks Claude for the recap and offers
  it to be said. It also writes the memory.
- `chat-asker` hears the finished recap, and that you or she talk. It offers her the questions, and asks no model.

## What it needs

[`[persona]`](persona.md), [`[twitch]`](twitch.md) and [an API key](../claude.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `model` | `"opus"` | `"opus"`, `"sonnet"` or `"haiku"`, see [models](../claude.md#models) |
| `every_minutes` | `10` | The time between two recaps. `0` is only on `!digest` |
| `min_messages` | `8` | Fewer new messages than this get no recap by themselves |
| `ask` | `true` | `false` turns chat's questions off |
| `ask_every_minutes` | `4` | The least time between two questions, 1 or more |
| `remember` | `true` | `false` turns the memory of earlier streams off |
| `max_usd` | `0.5` | The most to spend in any 24 hours |

### What she remembers

The memory is one small file that you can read, `cache/memory.json`, and it never grows past a page or two. All your characters
share it, in answers and in [banter](banter.md). It also keeps how each [errand](errand.md) ended, so you can ask any of them
"what did the coder do?" or "what do you think of it?". An errand with `on_stream = false` leaves nothing in it.

What you told her is in it only while `captions` under [`[mic]`](mic.md) are on. `!forget` empties it, for good.

## If it does not work

`no digest` in `cache/pulse.log` has the reason on the same line, such as a limit that is used up.
