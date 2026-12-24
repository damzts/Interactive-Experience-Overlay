# Recaps, chat's questions and memory

`[digest]` reads what chat wrote and does three things with it. It **costs money**.

- **Recaps.** A persona sums up chat in a sentence or two, every 10 minutes if it moved, or when you say `!digest`.
- **Chat's questions.** The questions that chat left open are kept. When nobody has talked for some seconds a persona passes one
  on: "Chat wants to know: ...". Answer aloud or in chat, without saying a name, and the same persona adds "That one was for Vee."
  Each question is asked once, and let go if you do not answer.
- **Memory.** They remember earlier streams in files that you can read and change: what you did, what chat wanted, votes, raids
  and what your agents did. No viewers and no chat messages are in it.

## What runs it

- `chat-digest` hears chat, what a moderator removes, your commands, and what is said. It asks Claude for the recap and offers
  it to be said. It also hears what is on, votes and raids, and writes the memory.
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
| `day_ends` | `5` | The hour at which [a day](#when-a-day-ends) of the memory ends, `0` to `23` |
| `tidy_model` | `"sonnet"` | Who tidies up a day of the memory, once for each stream. The same names as `model` |
| `max_usd` | `0.5` | The most to spend in any 24 hours |

### What they remember

`cache/memory` has one text file for each day, with a note on each line. All your personas share it.

```
20:05 [now] On stream: Hollow Knight
20:31 [vote] Chat voted on the weather: rain won with 9 of 14 votes.
21:10 [host] The host beat the Mantis Lords on the sixth try.
21:25 [chat] Several people asked for slower text.
21:40 [session] The coder is done. ...
```

The word in brackets says where a note is from:

| Word | Who writes it |
|---|---|
| `now`, `vote`, `raid` | Pulse, when it happens. A raid counts from 5 viewers |
| `session`, `task` | Pulse, when a [session](session.md) or a [task](task.md) ends. With `on_stream = false` it leaves nothing |
| `host` | A recap, about what you decided, planned, finished or struggled with |
| `chat` | A recap, about what at least two viewers asked for or joked about. They tell it as what chat said, not as a fact |

A recap adds three notes at most, and mostly none. What only one viewer said is never kept. If a moderator removes a message while
the hub runs, the notes that were made from it go too.

What you told them becomes a note only while `captions` under [`[mic]`](mic.md) are on.

`always.md` in the same folder is for what matters every day. What you write above the line "# Learned" stays as it is, and they
take it as your word. The rest is Pulse's.

With each answer go `always.md`, the notes of today, a line for each of the last seven days that have notes, and since which day
there are notes.

**Asking about earlier.** "What did we do on November 10?", "what did we play last week?" and "¿te acuerdas de ...?" are looked up in
all the files, also those from months ago, before Claude is asked. For other questions, a persona can look once by itself. That takes
a second call to Claude, and the answer takes about twice as long. The search is by words and dates, so a file with many plain words
is found best. If nothing is there, they say that they do not remember.

**Tidying up.** When a day [ends](#when-a-day-ends), or when you next start the hub, Claude goes over it. It joins what repeats, drops
what was about a moment only, and puts a headline above it that starts with `#`. What came up on several days moves to
`always.md`, and what is done leaves it. This is one call for each day with streams, and one or two cents with Sonnet (calculated). A day with
fewer than four notes needs no call. A day with 40 notes is tidied before it is over.

Your own lines are never changed by it. When Claude cannot be reached, Pulse tries again an hour later. A call that was paid for
and brought nothing is not repeated: the notes stay as they are, and the headline is made of them. To have a day tidied once
more, delete its headline.

**To tidy up sooner,** say "tidy up your notes", or type `!tidy`. Claude goes over the notes of today, and they tell you when it is
done. The day goes on: it still ends at its hour, gets its headline then and is tidied once more. Each time costs one or two cents
(calculated) out of `max_usd`, and joins and drops some more. So it takes at least four notes that came since the last time. If a
note is added while Claude works, the notes stay as they are and you can ask again.

**To change it,** open a file in any editor, also while the hub runs. Your change counts from the next answer on. A line without a
word in brackets is your own words, and stays. `!forget` deletes all of it, for good.

**To add something,** say "remember that ..." or type `!remember my cat is called Tofu`. It goes into your part of `always.md`. One thing
may have 200 characters, and all of them together about 1,500. When there is no room left, they tell you.

**To forget one day,** say "forget yesterday", or type `!forget 2026-12-08`. The file of that day is deleted, for good. They say which
day it was. If it is not clear which one you mean, like "last week", they forget nothing. What had already moved from that day to
`always.md` stays there, and you can delete the line.

The memory of older versions, `cache/memory.json`, is read once and then called `memory.old.json`.

### When a day ends

A day ends at 5 in the morning by the clock of your PC, so a stream that goes on after midnight is in one file. Set `day_ends` to
an hour at which you never stream. "Yesterday" and `!forget <day>` go by it too.

```toml
[digest]
day_ends = 10    # for streams that go on until the morning
```

`0` is midnight. Up to `12` a day has the date on which it began: with `10`, 9 in the morning still belongs to the day before.
From `13` on it has the date on which it ends: with `18`, the stream that begins at 8 in the evening has the date of the next day.

## If it does not work

`no digest` in `cache/pulse.log` has the reason on the same line, such as a limit that is used up.
After `!tidy`, look there for `did nothing`, which has the reason too.

## Why

**Recaps and questions**

- A question waits until you have been quiet for 8 seconds and a persona for 4. Without `[mic]` Pulse cannot hear that you are talking.
- Anything that you say within 45 seconds counts as the answer, except a command. `chat-asker` learns that you spoke, and not what.
- The spoken recap and the notes come from the same call, so the memory costs little more.

**What is kept**

- **Text files**, read for each request. There is no second copy that your edit could disagree with.
- **One question decides:** would somebody ask about it next week, or would it change what a persona says?
- **Pulse decides where a note is from.** Claude gives only the numbers of the messages behind it. With one from chat it is `chat`, and a
  note that mixes your words with one viewer's is dropped. What a persona answered is never a source.
- **Who is behind a note** is only in memory, because no viewer is remembered. So a removal after a restart finds nothing.
- **What chat says about a real name, an address or a phone number** is neither kept nor used. What you write by hand is up to you.
- **A note about a job** has the goal and the line that viewers got, and not the report.
- `!forget` does not cover a session that is under way. It ends later.

**What is used**

- A request has at most 8,000 characters of memory, however many days there are. A lookup adds 20 notes or 4,000 bytes.
- "On Tuesday" is the last one. "Next Tuesday" is no question about before.
- They may not add how something ended or why, unless a note says so. In a paid run, three of three answers about a broken mic made up
  that it was fixed. The same holds for your plans.

**Tidying up**

- It is Sonnet's job, because what it drops is gone.
- Each new line names the notes that it is made of, so what chat said stays `chat`. A headline with chat behind it is not used.
- If a file changed meanwhile, the answer is thrown away, because your edit counts more.

**How good it is.** On 2026-12-22 `memory_eval` asked Haiku about a made-up memory in three paid runs. Counted by the final rules, 57% was
right before lookups, 97% with them, and 97% with the rule against made-up endings. Those rules were corrected after the answers were
seen, and later changes have no paid run. `cargo run -p pulse-agents --example memory_eval -- --trial` calls no model. A paid run
costs about $0.03 (calculated).
