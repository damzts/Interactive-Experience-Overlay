# What Claude does, on screen

`[backstage]` shows viewers when Claude works, what it is thinking about, and what it used since the hub started. Without this
table none of that is on stream.

With [the wires](world.md#the-wires) it uses the box on the pole:

- The **lamp** is lit for as long as a call to Claude runs.
- The **meter** opens for six seconds after each call, with the cost and the tokens. Then its needle stays where the cost is. The left end
  is one cent, the right end is 10 dollars, and each third of the way is ten times as much.

`[components.work-card]` in `world.toml` is a quiet card at the top right. It has the calls, the tokens and the cost.

On the tag and the card of a [session](session.md), it adds the kind of step that the agent is on and how much of its limit is
used.

## What runs it

`backstage` hears when a call to Claude starts, what it is thinking about, and what it used when it ends. It never gets the
question, the answer or a viewer's name.

## What it needs

One of [`[digest]`](digest.md), [`[responder]`](responder.md), [`[huddle]`](huddle.md) and [`[session]`](session.md), or it shows
nothing. A [task](task.md) on your subscription does not count, because nobody tells Pulse what it used.

While a session and a task both have a card on screen, what Claude is thinking about is not shown, so that both fit.

There is nothing to set. What Claude is thinking about is at the top right, where it hangs from the line of the wires, or in
[`?area=work-card`](../overlay.md#one-source-for-each-component).

## Why

- It is about this stream and is no bill, so it counts from the start of the hub and keeps nothing.
- The dial ends at 10 dollars, because one session can cost more than an evening of answers. The limits belong to other features.
- A tiny cost is `under $0.01`, because `$0.00` would say that it was free. Tokens are cut and never rounded up.
- A session with `on_stream = false` counts, because the totals say nothing about the job.
- What Claude thinks about is a line that the API writes. It is cleaned like other text of a model, and leaves when a moderator removes
  the message. It is only asked for when this feature or [`[desk]`](desk.md) will show it.
