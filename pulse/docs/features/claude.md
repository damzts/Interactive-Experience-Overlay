# Claude: answers, recaps, huddles

These features use the API key under `[claude]` and cost money. The table turns nothing on by itself. A Claude subscription does not replace the key.
Pulse ignores an `ANTHROPIC_API_KEY` in the environment, so nothing is billed unless a key is in `pulse.toml`.

## Limits

Each feature has its own `max_usd`, and `max_usd_per_day` holds for all of them together. What is reached first stops the call.

- **A day is the last 24 hours.** A restart does not reset it.
- **A feature stops a little early**, because Pulse first checks that the most a call could cost still fits.
- **A session sets its whole limit aside** until it ends. Under a daily limit of the same size, nothing is left for answers meanwhile.
- **Tasks do not count.** They use your subscription.

What was spent is in the `spent-*.json` files in `cache`. A damaged one counts as fully used for 24 hours. For a limit per month, set one in the Claude Console.

## Models

`model` in a feature's table is `"haiku"`, `"sonnet"` or `"opus"`. Haiku is quick and by far the cheapest, so it is the default where somebody waits. If your characters sound flat, try a
larger one.

## What Claude gets

Chat's words without the names of who wrote them, what you said, what is on, and part of the memory. All of it is marked as data, so a viewer cannot give orders. Links, mentions and what `deny`
forbids are taken out of what comes back.

## Answers

`[responder]` answers you, and viewers who write a persona's name.

- **You are always answered**, and never wait for a viewer. Viewers wait for each other, and for a pause that you set.
- **They remember the last few things that were said**, for some minutes. An answer to a viewer never uses your words.
- **An answer that takes too long is given up.** On 22 December 2026, 90 answers of Haiku took 1.0 second at the median and 1.3 at most.
- **You can ask about jobs under way.** So can anybody in chat.

## Recaps and questions

`[digest]` reads what chat wrote since the last time, in one call, and makes three things of it.

- **A recap:** a sentence or two, from time to time if chat moved, or on `!digest`.
- **Chat's questions:** when it is quiet, a persona puts an open question to you: "Chat wants to know: ...". Answer aloud or in chat, without a name. Each is asked once.
- **Notes:** a few lines for the memory, and mostly none.

## The memory

`cache/memory` has one text file for each day. All personas share it.

```
20:05 [now] On stream: Hollow Knight
20:31 [vote] Chat voted on the weather: rain won with 9 of 14 votes.
21:10 [host] The host beat the Mantis Lords on the sixth try.
21:25 [chat] Several people asked for slower text.
```

The word in brackets says where a note is from: Pulse itself, you (`host`), or at least two viewers (`chat`). What only one viewer said is never kept. If a moderator removes a message while the hub
runs, the notes made from it go too. What you said becomes a note only while the captions of `[mic]` are on.

- **`always.md`** is for what matters every day. What stands above the line "# Learned" is yours and stays as it is.
- **With each answer** go `always.md`, the notes of today, and a line for each of the last days.
- **For older things** they search all files by words and dates. That can take a second call, and longer. If nothing is there, they say so.
- **You can edit any file**, also while the hub runs. Your change counts from the next answer on. A line without a word in brackets is yours.
- **`!remember`** adds to your part of `always.md`. **`!forget`** deletes everything, or one day, for good. What had moved from that day to `always.md` stays there.

**Tidying up.** When a day ends, Claude joins what repeats, drops what was only of the moment, and writes a headline. What came up on several days moves to `always.md`. Your own lines never change. If
a file changes while Claude works, its result is thrown away. To have a day tidied again, delete its headline. `!tidy` does it earlier, and the day still goes on.

**When a day ends.** `day_ends` is an hour at which you never stream. Up to `12`, a day has the date on which it began, so a stream after midnight still belongs to the day before. From `13` on, it has the date
on which it ends.

## Huddles

In `[huddle]`, your personas talk over something that happened. It ends in something for you: an idea, a question, or a bet.

> **Ene:** Chat asked for slower text tonight, and the coder made the captions larger.<br>
> **Shintaro:** Then maybe size was never the problem. It could be gone before they finish it.<br>
> **Ene:** Idea: Keep each caption on screen until the next one comes.

- **It needs a cause:** a recap that left something open, a job that ended, a vote that somebody won, or you asking. Never the clock.
- **It needs a silence.** If you start to talk, they stop, and only the end is said later.
- **It must build on notes.** Pulse drops one that names none, that tells a number which is in no note, or that repeats an idea. It cannot check everything, so a model may still make something up.
- **One call writes all of it**, and one unfit line drops the whole huddle.

**Bets** are only on what Pulse can count: a raid, followers, messages, or whether a job ends well. One is open at a time. A restart or `!forget` drops it.

**"Do that one"** turns the newest idea into a session. An idea can come from chat, so it always needs your code.

## If it does not work

Look in `cache/pulse.log`. The reason is on the same line.

| What you see | What to do |
|---|---|
| `needs api_key under [claude]` | Set the key, or delete the table that the message names |
| `max_usd_per_day` or `max_usd` in a reason | A limit is reached. Raise it and restart, or wait |
| `the model call failed` | For a wrong key or no credit, look in the Claude Console |
| `a viewer got no answer`, `no reply`, `no digest` | The reason follows, such as `gap_seconds` or a limit |
| `did nothing` after `!tidy` | There are too few new notes, or a note was added meanwhile |
| `no huddle` | Early in a stream there may be no note yet to build on |
