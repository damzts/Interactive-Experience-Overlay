# Claude: money, answers and memory

Four features call Claude on your API key: answers, recaps, huddles and [sessions](jobs.md). They all follow the same rules about money.

## Money

**Before a call, its worst case is set aside.** Pulse calculates the most that the call could cost. If that does not fit under every limit, there is no
call. If it fits, that amount is written to disk first, and the real cost replaces it afterwards.

This order is the point. If the PC crashes in the middle, the money counts as spent, and a restart cannot be used to spend it again.

- **There are two kinds of limit**: one for each feature, and one that you can set for all together. What is reached first stops the call.
- **A day is the last 24 hours**, so there is no moment at which everything starts at zero, and no time zone.
- **A damaged file counts as the whole limit**, because nobody knows what was spent.
- **Nothing is tried again by itself.** If the larger models decline, the API may ask another model, and both are counted.
- **There is no default for the limit of all together.** It would silence somebody who had set nothing.
- **Only the features that call Claude can reach it.** No other part of the program knows how.

The prices are in `system.toml`. If one is too low there, you spend more than your limit, and Pulse cannot notice.

## What Claude gets

- **The character** of the persona and the fixed rules are the instructions. Nothing in a character can remove the rules about links, insults and personal
  details.
- **Everything else is data**: chat, what you said, what is on, the memory. It is marked as data, so a viewer cannot give orders.
- **No names of viewers.** Claude never learns who wrote something.

What comes back is cleaned before anybody hears it: links and mentions are taken out, the length is limited, and forbidden words stop it.

## Answers

You talk to a persona, or a viewer writes a name. The responder asks Claude and offers the answer to [the mouth](speaking.md#the-mouth).

- **You never wait for a viewer.** Your answer and one viewer's are made side by side.
- **A viewer must write a name**, because each answer costs money.
- **They remember the last few things that were said**, for some minutes. An answer to a viewer may use what other viewers asked, which was public, but
  never your words. You may have turned your captions off.
- **An answer that takes too long is given up.** On a stream, late is the same as wrong. On 22 December 2026, 90 answers of Haiku took 1.0 second at the
  median and 1.3 at most, and with a lookup in the memory 1.4 and 4.9.

## Recaps and memory

Pulse never records chat. But a persona who has forgotten yesterday is dull. The solution is one step in between: **the recap.**

```
 chat since the last ──▶ one call to Claude ──┬─▶ a spoken recap
   (in memory only)                           ├─▶ open questions, for you
                                              └─▶ at most a few notes ──▶ a text file for the day
                                                                               │
                            each request to Claude  ◀── today, a line per day ─┘
```

**What is worth a note?** One question decides: would somebody ask about it next week, or would it change what a persona says?

**Where is it from?** Each note is marked as yours, as chat's, or as Pulse's own. Pulse decides that and not Claude: Claude only names the
messages behind a note.

- What only one viewer said is never kept. A note from chat needs at least two.
- A note that mixes your words with one viewer's is dropped.
- What a persona answered is never a source, or its mistakes would become facts.
- What chat says about a real name, an address or a phone number is not kept.

**Text files are the only copy.** You can read and change them, also while the hub runs, and your change counts from the next answer on. There is no database
that could disagree.

**A request gets only a part**: what always matters, the notes of today, and one line for each of the last days. For older things there is a
lookup, by words and dates, before Claude is asked. The amount is fixed, however many days there are.

**Tidying up.** When a day ends, a stronger model joins what repeats, drops what was only of the moment, and writes a headline. It is stronger because what
it drops is gone. Each new line names the notes that it is made of, so chat's words stay marked as chat's. Lines that you wrote are never changed.
If a file changed while the model worked, its result is thrown away, because your edit counts more.

**They must not make up endings.** If a note says that something broke, they may not say that it was fixed. In a test with real calls, three of
three answers did exactly that before this rule was there.

**Chat's questions.** The recap also finds questions that nobody answered. A persona asks you one when it is quiet. Anything that you say soon after
counts as the answer. The node that asks learns that you spoke, and not what.

**How good it is.** In three paid runs on 22 December 2026 with a made-up memory, 57% of the answers were right before there were lookups, and 97% with them.
The rules for counting were corrected after the answers were seen, and later changes were not measured. The tools for this are examples in the
code, and can also run without calling a model.

## Huddles

In a huddle the personas talk something over in a few lines. It must end in something for you: an idea, a question, or a bet.

- **It needs a cause.** A recap that left something open, a finished job, a vote, or you. Never the clock.
- **It must build on real notes.** Claude has to name them. Pulse drops a huddle that names none, that tells a number which is in no note, or that repeats an
  earlier idea.
- **One call writes all of it.** One for each line would cost about four times as much, and the lines would fit together less.
- **All or nothing.** Each line answers the one before, so one unfit line drops the whole huddle.
- **If you start to talk, they stop.** Only the end is said later, because it makes sense without the rest.
- **Ideas do not build on earlier ideas.** They would drift away from what really happened.

**Bets** are only on what Pulse can count, such as messages or a raid. One on a boss fight would need a model to say who won.

**From an idea to a job.** You can say "do that one", and the newest idea becomes a [session](jobs.md). Because an idea may come from chat, it
always needs your code. "Yes" starts nothing, because it is ordinary talk.
