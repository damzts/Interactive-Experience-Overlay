# What is true now

News is over once it is told. But a page that opens in the middle of a stream has to know what is true **now**. So Pulse keeps two things apart: what happened, and what is.

```
 a node:       "a vote is open: rain 9, wind 5"
                        │
 the stage:    keeps it for as long as it is true
                        │
 the page:     wires → signs with birds      vote card → rows in a card
```

## The stage

The stage is the hub's list of what is true on screen, such as the open vote or the current caption.

- Only the node that put something there can change or remove it.
- What waits for another part has a time limit, so it goes away if that part stops.
- A page that connects gets the whole stage first, and then the changes.

## Facts, not looks

A fact is a state and never a story of how it came to be. A vote is its question and counts, not each vote that came in.

**A node never says how something looks or where it is.** The page decides that. So one fact can have several looks, a new look needs no change in the logic, and if nothing draws a fact, nothing breaks. A test refuses words about looks
in facts.

**Whatever moves has a cause and an end.** Chance decides only small things, such as where a bird sits.

## One owner for each thing

If two places could disagree, one of them is a bug.

| What | Owner | Survives a restart |
|---|---|---|
| What is true on screen | the stage | no |
| What is being said, and what waits | the mouth | no |
| Features, personas, keys, who the host is | `pulse.toml` | yes |
| What is on the canvas, and the rules of effects | `world.toml` | yes |
| Limits, sizes and prices | `system.toml` | yes |
| What the personas remember | the text files in `cache/memory` | yes |
| What was spent | the budget of each feature, in `cache` | yes |

Pulse never writes to your settings. That is why `!theme` ends with the hub: the file says how a stream starts.
