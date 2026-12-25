# Memory without a recording

Pulse never records chat. It is made by people who did not agree to be stored. But a persona who has forgotten yesterday is dull. The solution is one step in between.

```
 chat since the last ──▶ one call to Claude ──┬─▶ a spoken recap
   (in memory only)                           ├─▶ open questions, for you
                                              └─▶ at most a few notes ──▶ a text file for the day
                                                                               │
                            each request to Claude  ◀── today, a line per day ─┘
```

Chat is read, a few notes come out, and chat is forgotten. The notes have no names in them.

## What is worth a note

One question decides: would somebody ask about it next week, or would it change what a persona says? Mostly the answer is no.

## Where a note is from

Each note is marked as yours, as chat's, or as Pulse's own. Pulse decides that and not Claude: Claude only names the messages behind a note.

- **One viewer is not chat.** A note from chat needs at least two.
- **What a persona said is never a source**, or its mistakes would become facts.
- **What chat says about a real name, an address or a phone number** is not kept.

## Text files

The memory is plain text, one file for each day, and there is no other copy. You can read it, correct it and delete it with any editor. A database would be a second place that could disagree with what you see.

## Only a part goes along

Each request to Claude gets what always matters, the notes of today, and one line for each of the last days. That stays the same size after a year. For older things there is a search, by words and dates.

At the end of a day a stronger model tidies up. It is stronger because what it drops is gone.

## They must not make up endings

If a note says that something broke, they may not say that it was fixed. In a test with real calls, three of three answers did exactly that before this rule was there.

**How good it is.** In three paid runs on 22 December 2026 with a made-up memory, 57% of the answers were right without the search, and 97% with it. The rules for counting were corrected after the answers were seen, and later changes
were not measured.
