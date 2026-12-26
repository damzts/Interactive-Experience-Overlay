# Claude: answers, recaps, memory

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

`prompts.toml` has all that Claude is told. With it goes what a request is about: chat's words without the names of who wrote them, what you said, what is on, and part of the memory. All of it is marked as data, so a viewer cannot give orders. Links, mentions and what `deny`
forbids are taken out of what comes back.

## Answers

`[responder]` answers you, and viewers who write a persona's name.

- **You are always answered**, and never wait for a viewer. Viewers wait for each other, and for a pause that you set.
- **They remember the last few things that were said**, for some minutes. An answer to a viewer never uses your words.
- **An answer that takes too long is given up.** On 22 December 2026, 90 answers of Haiku took 1.0 second at the median and 1.3 at most.
- **You can ask about jobs under way.** So can anybody in chat.

## Recaps

With `[digest]` on, type `!digest`, and a persona sums up aloud what chat wrote since the last time. There is never a recap by itself. If there can be no recap, a persona says so.

The same call to Claude also writes a few lines for the memory, and mostly none.

**What you and chat talked about reaches the memory only through a recap**, and only the newest messages fit in one. If you want it remembered, type `!digest` now and then, and before you end the stream. Pulse itself notes what is on, votes and raids without it.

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

### Jobs

What became of each session and task is in `cache/memory/jobs.jsonl`, a line for each: who did it, what you asked, how it ended, what it opened, the time, the cost and the report. Only what viewers may see is in it, so nothing
if `on_stream = false`.

- **With each answer** go the last of them, in short. Each says where it stands now, like `[merged PR #12]` or `[open PR #12]`. Pulse looks that up on GitHub every few minutes.
- **Older ones, and the reports,** are found by the same search as the notes. "What happened with #12?" is looked up at once.
- **`!forget`** deletes them too, all or those of a day.

**Tidying up.** When a day ends, Claude joins what repeats, drops what was only of the moment, and writes a headline. What came up on several days moves to `always.md`. Your own lines never change. If
a file changes while Claude works, its result is thrown away. To have a day tidied again, delete its headline. `!tidy` does it earlier, and the day still goes on.

**When a day ends.** `day_ends` is an hour at which you never stream. Up to `12`, a day has the date on which it began, so a stream after midnight still belongs to the day before. From `13` on, it has the date
on which it ends.

## If it does not work

Look in `cache/pulse.log`. The reason is on the same line.

| What you see | What to do |
|---|---|
| `needs api_key under [claude]` | Set the key, or delete the table that the message names |
| `max_usd_per_day` or `max_usd` in a reason | A limit is reached. Raise it and restart, or wait |
| `the model call failed` | For a wrong key or no credit, look in the Claude Console |
| `a viewer got no answer`, `no reply`, `no digest` | The reason follows, such as `gap_seconds` or a limit |
| `did nothing` after `!tidy` | There are too few new notes, or a note was added meanwhile |
