# Memory

Pulse never records chat. It is made by people who did not agree to be stored. But a persona who has forgotten yesterday is dull. So chat is digested: it is read once, a few notes come out, and chat is forgotten.

```
 !digest: chat ──▶ one call to Claude ──┬─▶ a spoken recap
  since the last                        └─▶ at most a few notes ──▶ a text file for the day
 (in memory only)                                                             │
           each request to Claude  ◀── today, a line per day ─────────────────┘
```

**What you and chat talked about reaches the memory only through a recap**, and only the newest messages fit in one. If you want it remembered, type `!digest` now and then, and before you end the
stream. Pulse itself notes what is on, votes and raids without it. All this needs `[digest]`.

## The files

`cache/memory` has one text file for each day. All personas share it.

```
20:05 [now] On stream: Hollow Knight
20:31 [vote] Chat voted on the weather: rain won with 9 of 14 votes.
21:10 [host] The host beat the Mantis Lords on the sixth try.
21:25 [chat] Several people asked for slower text.
```

The word in brackets says where a note is from: Pulse itself, you (`host`), or chat. Pulse decides that and not Claude.

- **One viewer is not chat.** A note from chat needs at least two, and no note has a viewer's name.
- **If a moderator removes a message** while the hub runs, the notes made from it go too.
- **What chat says about a real name, an address or a phone number** is not kept.
- **What you said to a persona** can become a note, typed or spoken. With `captions = false` under `[mic]` none of it does.
- **What a persona said is never a source**, or its mistakes would become facts.

## Put something in, take something out

- **`!remember`** adds to your part of `always.md`, the file for what matters every day. What stands there above the line "# Learned" is yours and stays as it is.
- **You can edit any file**, also while the hub runs. Your change counts from the next answer on. A line without a word in brackets is yours.
- **`!forget`** deletes everything, or one day, for good. What had moved from that day to `always.md` stays there.

## What a persona gets

With each answer go `always.md`, the notes of today, a line for each of the last days, and the last jobs in short. That stays the same size after a year. For older things they search all files by words and dates, which can take a second
call. If nothing is there, they say so. They may not make up how something ended.

## When a day ends

Claude joins what repeats, drops what was only of the moment, and writes a headline. What came up on several days moves to `always.md`. Your own lines never change. If a file changes while
Claude works, its result is thrown away. To have a day tidied again, delete its headline. `!tidy` does it earlier, and the day still goes on. If it did nothing, there were too few new notes, or one was added meanwhile.

`day_ends` is an hour at which you never stream. Up to `12`, a day has the date on which it began, so a stream after midnight still belongs to the day before. From `13` on, it has the date
on which it ends.

## Jobs

With `[digest]`, what became of each session and task is in `cache/memory/jobs.jsonl`: who did it, what you asked, how it ended, what it opened, the time, the cost and the report. Only what viewers may see is in it, so nothing
if `on_stream = false`.

Whether a pull request was merged comes later, so Pulse looks that up on GitHub every few minutes. A persona then says "merged" because it is. Older jobs are found by the same search as the notes, and `!forget`
deletes them too.
