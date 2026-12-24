# The API key, and what Claude costs

`[claude]` in `pulse.toml` holds one key. [Answers](features/responder.md), [recaps](features/digest.md),
[huddles](features/huddle.md) and [sessions](features/session.md) use it. The table turns nothing on by itself.

## Set the key

1. In the [Claude Console](https://platform.claude.com), add credit and make an API key.
2. Put it in `pulse.toml`:

   ```toml
   [claude]
   api_key = "sk-ant-..."
   ```

3. Restart the hub.

A Claude subscription does not replace the key. It has a feature of its own, [tasks](features/task.md).
Pulse ignores an `ANTHROPIC_API_KEY` in the environment, so nothing is billed unless you put a key in this file.

## Limits

Each feature has its own `max_usd`. It counts the last 24 hours, and a restart does not reset it. Before each call Pulse checks
that the most it could cost still fits, so a feature stops a little before its limit. A call that got lost counts in full.

For one limit over all of them together, set `max_usd_per_day` from 0.01 up. There is none by default:

```toml
[claude]
api_key = "sk-ant-..."
max_usd_per_day = 3.0
```

It counts recaps, tidying up, answers, huddles and sessions in the last 24 hours, also those of a feature that you have turned off
since. The limit of each feature holds too, so what is reached first stops it. When this one stops something,
`cache/pulse.log` says `max_usd_per_day` in the reason, and each `spend` line there has what all of them spent.

- **Each session sets aside all that it may use** until it ends. A session of 5 dollars under a limit of 5 leaves nothing for answers
  meanwhile. Give sessions a lower `max_usd`, or the day a higher limit. If less than a session's `max_usd` is left, it gets that.
- [Tasks](features/task.md) do not count, because they use your subscription.
- Sessions can end a little over, by one request.

What was spent is in the `spent-*.json` files in `cache`, and for sessions in `cache/session.json`. If one is damaged, its whole
limit counts as used for 24 hours, and the hub's window names the file. For a limit per month, set one for the workspace in the
Claude Console.

To show viewers what Claude uses, add [`[backstage]`](features/backstage.md).

## Models

`model` in the table of a feature picks one of three. Haiku is the default where somebody waits for the result.

| Feature | Default |
|---|---|
| [Answers](features/responder.md) and [recaps](features/digest.md) | `"haiku"` |
| [Huddles](features/huddle.md), and tidying up the [memory](features/digest.md#what-they-remember) | `"sonnet"` |
| [Sessions](features/session.md) | `"opus"` |

For each word that it reads or writes, Haiku costs a fortieth of what Opus costs, and a twentieth of Sonnet. So `max_usd` lasts for
far more answers. An answer took about a second with Haiku. One that takes longer than 5 seconds, or 20 with the others, is given
up on. With Haiku it may take 10 if the persona looked something up in the memory first.

Opus was the default of all four before. Whether Haiku plays your characters as well is for you to judge. To go back, set it and
restart the hub:

```toml
[responder]
model = "opus"

[digest]
model = "opus"
```

## What is sent

Claude gets chat's words without the names of who wrote them. It is told that they are data, so a viewer cannot give it orders.
What you say to a persona, what you set with `!now`, and what they remember go with each request.

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `needs api_key under [claude]` | Set the key, or delete the table that the message names |
| `max_usd_per_day` in a reason in `cache/pulse.log` | All that uses the key has reached your [limit](#limits). Raise it and restart the hub, or wait |
| `the model call failed` in `cache/pulse.log` | The reason is on the same line. For a wrong key or no credit, look in the Claude Console |

## Why

- **The last 24 hours** and not a day or a month, in small files in `cache`. A restart does not reset it.
- **What counts before it is known.** The most that a call could cost is written down before it, and the real cost replaces it. A call that a
  crash cut off counts in full, and one that never connected counts nothing. A damaged file counts as the whole limit, because nobody
  knows what was spent.
- **No default for `max_usd_per_day`**, because the limits of the features hold already. It would silence somebody who set nothing.
- **One check for all.** Calls at the same time cannot pass the limit together.
- **No retries.** When Opus or Sonnet declines, the API may ask another model, and both are paid for and counted.
- **Of what you write, only `character` is part of a persona's instructions.** What you say, `!now`, the memory and chat go as data in the message.
