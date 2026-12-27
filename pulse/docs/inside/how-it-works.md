# How it works

The four parts meet in the hub. It passes on what is said to whoever asked for it, checks who may say what, and keeps the list of what is true. It calls no model, plays no sound and draws nothing. Twitch, votes,
personas and Claude run in the same program, and join it under the same rules as a program of yours.

## News, and what is true now

Pulse keeps two things apart: what happened, and what is.

**A signal is one piece of news.** It has a topic, a body, a sender, a number, a time, and the signal that caused it, if there is one. Nobody can change it afterwards. The hub fills in the sender, so nobody can
pretend to be another.

**The stage is the list of what is true now**, such as the open vote or the current caption. A page that opens in the middle of a stream gets all of it first, and then the changes. Rules look at it with `if`. Only
the node that put something there can change or remove it.

**A node says what is true, and never how it looks.** "A vote is open, 9 to 5" can be a card or birds on a wire. So a new look needs no change in the logic, and if nothing draws a fact, nothing breaks.

## Nodes and passes

A node hears topics and says topics. It names topics and never other nodes. If one is off, its topics are silent, and that is a normal state. So a new feature hears what is already said, and nothing that exists has to change.

What it may hear and say is its pass, and the hub refuses the rest. For the most sensitive topics, such as your commands and what is said aloud, only one node has the right to say them.

The price is that no single place shows a whole story. To see one, follow the causes, which `--watch` prints. Causes also tell what to forget when a message is removed, and they stop loops: a chain that gets too long is cut off.

## One owner for each thing

If two places could disagree, one of them is a bug.

| What | Owner | Survives a restart |
|---|---|---|
| What is true on screen | the stage | no |
| What is being said, and what waits | the mouth | no |
| Features, personas, rules, keys | `pulse.toml` | yes |
| What is on the canvas, and the rules of effects | `world.toml` | yes |
| What Claude is told | `prompts.toml` | yes |
| Limits, sizes and prices | `system.toml` | yes |
| What the personas remember | the text files in `cache/memory` | yes |
| What was spent | the budget of each feature, in `cache` | yes |

Pulse writes to your settings only when you arrange a view in the editor. `!theme` ends with the hub: the file says how a stream starts.

## When something breaks

A stream goes on for hours, and nobody watches the program. So every part must be able to fail alone.

| What happens | What the hub does |
|---|---|
| A node cannot start when the hub starts | Stops and says why. You are still there to fix it |
| A node crashes or hangs later | Starts a new one, after a wait that grows. It hears only what comes from then on |
| A program of yours ends | Starts it again like a node, if its pass has a `run` |
| A page falls behind | Gives it a fresh copy of what is true |
| Another program falls behind | Closes its connection. It joins again and is told that it missed something |
| A node says too much | Slows down that one, never the listeners |

- **Late is worse than never.** Lines, clips and effects that come too late are dropped.
- **Do not guess.** If Pulse cannot reach GitHub, it does not say that the job failed.
- **Nothing stays stuck on screen.** What waits for another part has a time limit.

## The words

| Word | Means |
|---|---|
| **Signal**, **topic** | One piece of news, and its kind, such as `twitch.chat` |
| **Node** | Whatever joins the hub. Yours, or one that comes with Pulse |
| **Pass** | What a node may say and hear |
| **Feature** | Something that you turn on with a table in `pulse.toml`. It is one or more nodes |
| **Persona** | A character. It is data, and not a node |
| **Stage**, **prop**, **fact** | The list of what is true now, an entry in it, and what an entry can be |
| **World**, **component** | The canvas over your picture, and something on it that draws facts its own way |
| **Effect** | Something with a name that crosses the picture and ends by itself |
| **Session**, **task** | A job for Claude on your API key, and one on your subscription |

Words that are not used: "world node", "world feature", "widget", "scene".
