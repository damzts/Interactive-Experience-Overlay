# The API key, and what Claude costs

`[claude]` in `pulse.toml` holds one key. [Answers](features/responder.md), [recaps](features/digest.md),
[banter](features/banter.md) and [errands](features/errand.md) use it. The table turns nothing on by itself.

## Set the key

1. In the [Claude Console](https://platform.claude.com), add credit and make an API key.
2. Put it in `pulse.toml`:

   ```toml
   [claude]
   api_key = "sk-ant-..."
   ```

3. Restart the hub.

A Claude subscription does not replace the key, except for errands: see
[key or subscription](features/errand.md#key-or-subscription).
Pulse ignores an `ANTHROPIC_API_KEY` in the environment, so nothing is billed unless you put a key in this file.

## Limits

Each feature has its own `max_usd`. It counts the last 24 hours, and a restart does not reset it. Before each call Pulse checks
that the most it could cost still fits, so a feature stops a little before its limit. A call that got lost counts in full.

What was spent is in the `spent-*.json` files in `cache`, and for errands in `cache/errand.json`. If one is damaged, its whole
limit counts as used for 24 hours, and the hub's window names the file. For a limit per month, set one for the workspace in the
Claude Console.

To show viewers what Claude uses, add [`[backstage]`](features/backstage.md).

## Models

`model` picks `"opus"` (the default), `"sonnet"` or `"haiku"`. Haiku is the cheapest, and the fastest for answers. An answer that
takes longer than 5 seconds with Haiku, or 20 with the others, is given up on.

## What is sent

Claude gets chat's words without the names of who wrote them. It is told that they are data, so a viewer cannot give it orders.
What you say to a character, what you set with `!now`, and what she remembers go with each request.

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `needs api_key under [claude]` | Set the key, or delete the table that the message names |
| `the model call failed` in `cache/pulse.log` | The reason is on the same line. For a wrong key or no credit, look in the Claude Console |
