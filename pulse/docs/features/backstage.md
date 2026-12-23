# What Claude does, on screen

`[backstage]` shows viewers what Claude is thinking about while it works, and a quiet card with its calls, tokens and cost since
the hub started. Without this table none of that is on stream.

On the card of a [session](session.md), it adds the kind of step that the agent is on and how much of its limit is used.

## What runs it

`backstage` hears when a call to Claude starts, what it is thinking about, and what it used when it ends. It never gets the
question, the answer or a viewer's name.

## What it needs

One of [`[digest]`](digest.md), [`[responder]`](responder.md), [`[banter]`](banter.md) and [`[session]`](session.md), or it shows
nothing. A [task](task.md) on your subscription does not count, because nobody tells Pulse what it used.

While a session and a task are both on screen, what Claude is thinking about is not shown, so that both cards fit.

There is nothing to set. The cards are at the top right, where they hang from the line of [`[world]`](world.md) if you have it, or in
[`?area=board`](../overlay.md#one-source-for-each-part).
