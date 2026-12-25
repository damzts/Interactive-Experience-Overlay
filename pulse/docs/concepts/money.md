# Money

A program that spends your money while you look at something else needs one simple rule: **the worst case is set aside before the call.**

```
 what could it cost at most? ──▶ does that fit under every limit?
                                    │ no ──▶ no call
                                    │ yes
                                    ▼
              write that amount to disk ──▶ call ──▶ replace it with the real cost
```

## Why in this order

If the PC crashes in the middle of a call, the money already counts as spent. The other order would lose it, and a program that crashes and starts again could spend the same dollar many times.

It also means that a feature stops a little before its limit and not a little after. A session is the exception, because it is many calls: it can end over by one of them.

## What follows

- **There are two kinds of limit**: one for each feature, so that recaps cannot eat the answers, and one that you can set for all together.
- **A day is the last 24 hours.** There is no moment at which everything starts at zero, and no time zone to get wrong.
- **When in doubt, it is spent.** A damaged file or a lost call counts in full.
- **Nothing is tried again by itself**, because trying again is how a small bug becomes a large bill.
- **Only the features that call Claude can reach it.** No other part of the program knows how.
- **A name is needed.** You start with a persona's name on an open mic, and a viewer writes one. Without that, each sneeze and each message would cost something.

## What Pulse cannot know

It counts with the prices in `system.toml`. If one is too low there, you spend more than your limit, and Pulse cannot notice.

Tasks run on your subscription, and nobody tells Pulse what they used. That is why sessions and tasks are two features and not one with a switch: one that hid who pays made both harder to understand.
