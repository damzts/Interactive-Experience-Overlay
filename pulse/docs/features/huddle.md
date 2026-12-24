# They put their heads together

When something real has happened on stream, `[huddle]` lets your personas talk it over aloud, in two to four lines. It ends in
something for you: an idea that you could try, a question that only you can answer, or a [bet](#bets) on what happens next. It **costs money**: each huddle is one
request to Claude.

For example, chat asked for slower text and an hour later a session made the captions larger:

> **Ene:** Chat asked for slower text tonight, and the coder made the captions larger.<br>
> **Shintaro:** Then maybe size was never the problem. It could be gone before they finish it.<br>
> **Ene:** Idea: Keep each caption on screen until the next one comes.

Ask for one with "what do you all think?" or `!huddle`, and say what about if you like: "what do you all think about the last boss?"
What they came up with stays in [their memory](digest.md#what-they-remember), so you can ask "what ideas did you have today?"

## Do that one

With [`[session]`](session.md) you can say "do that one" or "give that one to the coder", and the newest idea of today becomes a
session. If the idea is work on the stream's program, they offer it themselves: "Shall I hand that to the coder?"

An idea can come from chat. So she says the idea again, the hub's window prints it with a code, and nothing starts until you confirm
the code. That also holds with `confirm = false`, for words of an idea that you say yourself, and for a task. An idea that says "do
issue 127" does not make Pulse read that issue.

## Bets

Two of them may bet on what happens next: "I bet chat writes at least 40 more messages in 20 minutes. Shintaro bets against it."
Pulse counts, and no model says who won. When it is over, the winner tells the loser, and it stays in the memory.

They can bet on a raid, on new followers, on messages in chat, and on whether the session or task under way ends well, if only one session runs. The first
three need `[twitch]`, and followers also need [your login](events.md#set-up-new-followers). One bet is open at a time, and two in a row are never about
the same. A restart or `!forget` drops it. If nobody knows how a job ended, nobody wins.

## What runs it

`huddle` starts one after a recap that left an open question or a wish of several people, after a session or a task that ended,
after a vote that somebody won, and when you ask. Nothing starts one by the clock.

It asks Claude for the whole huddle and offers each line when the one before has ended. It waits until nobody has talked for 3
seconds. If you speak, chat is answered or a vote opens, the talk is over, and only what it ends in is said in the next quiet
moment. After five minutes without one it is dropped.

They know what is in the memory, today's notes, the sessions and the task under way or just ended, and what you set with `!now`. Claude has to name the
notes that a huddle builds on. Pulse drops a huddle that names none or one that is not there, that tells a number which is in no
note, or that repeats an earlier idea. **Pulse cannot check everything.** A model may still say that something happened which did not.

## What it needs

At least two [personas](persona.md), [`[digest]`](digest.md) with `remember`, and [an API key](../claude.md).

## Settings

| Setting | Default | Does |
|---|---|---|
| `model` | `"sonnet"` | `"opus"`, `"sonnet"` or `"haiku"`, see [models](../claude.md#models) |
| `gap_minutes` | `15` | The least time between two. You may ask for one sooner |
| `max_usd` | `0.5` | The most to spend in any 24 hours. With Sonnet that is about 20 huddles or more, calculated and not measured |

## If it does not work

`no huddle` in `cache/pulse.log` has the reason on the same line, such as a limit that is used up or an idea that they had before.
Early in a stream there may be no note yet to build on.

## Why

- **One call for all of it.** One for each line would cost four times as much, and the lines would fit together less.
- **All or nothing.** Each line answers the one before. So one unfit line drops the huddle.
- **Only the end is said later**, because it makes sense to somebody who heard nothing else.
- **Ideas are not built on earlier ideas.** Those would drift away from what happened. An idea is a repetition when three fifths of the
  words that tell something are the same.
- **Whose words they are.** Words count as an idea's when three fifths of them are in it, or in a line that the mic has just heard a
  persona say. Your own words may look like that by chance. Then you confirm a code, which costs a moment. The other mistake costs money.
- **"Yes" starts nothing**, because it is ordinary talk.
- **Bets are only on what Pulse can count.** One on a boss would need a model to say who won. Chat can decide a bet by writing a lot, and that
  is half the fun.
