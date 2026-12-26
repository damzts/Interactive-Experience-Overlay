# What Claude does

Pulse decides when Claude is called, what it is told, and what may come of it. Claude writes words for your personas and does jobs on your repository. It never sees more than Pulse hands it.

```
 prompts + persona + what is on + memory ──▶ Claude ──▶ cleaned ──▶ a line for a persona
        what was said, marked as data ───────▲
```

## What goes in

| What | Where you set it |
|---|---|
| The instructions | `prompts.toml` has all that Claude is told |
| Who is talking | `character` of the [persona](personas.md) |
| What is on stream | `!now Elden Ring` |
| What happened before | the [memory](memory.md), which you can edit, and jobs under way |
| Skills and files of your own | `[agents]` and `[context]`, for jobs only |
| What was said | chat without the names of who wrote it, and your words |

What was said is marked as data, so a viewer cannot give orders. Links, mentions and what `deny` forbids are taken out of what comes back.

`model` in a feature's table is `"haiku"`, `"sonnet"` or `"opus"`. Haiku is quick and by far the cheapest, so it is the default where somebody waits. If your characters sound flat, try a
larger one.

## Answers

`[responder]` answers you, and viewers who write a persona's name.

- **You never wait for a viewer**, or for a pause. While you are being answered, only your newest question waits. Viewers wait for each other, and for a pause that you set.
- **They remember the last few things that were said**, for some minutes. An answer to a viewer never uses your words.
- **An answer that takes too long is given up.** A late one would confuse everybody.
- **You can ask about jobs under way.** So can anybody in chat.

## Recaps

With `[digest]` on, type `!digest`, and a persona sums up aloud what chat wrote since the last time. The same call writes a few notes for the memory. If there can be no recap, a persona says so.

## Money

These features use the API key under `[claude]`. The table turns nothing on by itself. A Claude subscription does not replace the key, and only `[task]` uses one. Pulse ignores an `ANTHROPIC_API_KEY` in the
environment, so nothing is billed unless a key is in `pulse.toml`.

Each feature has its own `max_usd`, and `max_usd_per_day` holds for all of them together. What is reached first stops the call.

- **The most that a call could cost is set aside before it.** So a feature stops a little early, and a crash cannot spend the same dollar twice.
- **A day is the last 24 hours.** A restart does not reset it.
- **A session sets its whole limit aside** until it ends. Under a daily limit of the same size, nothing is left for answers meanwhile.
- **Tasks do not count.** They use your subscription, and nobody tells Pulse how much.
- **Prices are in `system.toml`.** If one is too low there, you spend more than your limit, and Pulse cannot notice.

What was spent is in `cache`, in the `spent-*.json` files and for sessions in `session.json`. A damaged one counts as fully used for 24 hours. For a limit per month, set one in the Claude Console.

## If it does not work

Look in `cache/pulse.log`. The reason is on the same line.

| What you see | What to do |
|---|---|
| `needs api_key under [claude]` | Set the key, or delete the table that the message names |
| `max_usd_per_day` or `max_usd` in a reason | A limit is reached. Raise it and restart, or wait |
| `the model call failed` | For a wrong key or no credit, look in the Claude Console |
| `a viewer got no answer`, `no reply`, `no digest` | The reason follows, such as `gap_seconds` or a limit |
