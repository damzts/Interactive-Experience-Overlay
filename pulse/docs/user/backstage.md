# What Claude does, on screen

`[backstage]` shows viewers when Claude works, what it is thinking about, and what it used since the hub started. Without this
table none of that is on stream.

With [the wires](world.md#the-wires) it uses the box on the pole:

- The **lamp** is lit while Claude works on an answer or a recap. It stays dark for huddles and sessions.
- The **meter** opens for a moment after each call, with the cost and the tokens. Then its needle stays where the cost is. Each step
  to the right is worth more than the one before, so that both an answer and a session fit on it.

`[components.work-card]` in `world.toml` is a quiet card at the top right. It has the calls, the tokens and the cost.

On the tag and the card of a [session](session.md), it adds the kind of step that the agent is on and how much of its limit is
used.

It never shows the question, the answer or a viewer's name.

## What it needs

One of [`[digest]`](digest.md), [`[responder]`](responder.md), [`[huddle]`](huddle.md) and [`[session]`](session.md), or it shows
nothing. A [task](task.md) on your subscription does not count, because nobody tells Pulse what it used.

While a session and a task both have a card on screen, what Claude is thinking about is not shown, so that both fit.

There is nothing to set. What Claude is thinking about is at the top right, where it hangs from the line of the wires, or in
[`?area=work-card`](overlay.md#one-source-for-each-component).

---

How it works inside: [The world](../developer/world.md#what-claude-does).
