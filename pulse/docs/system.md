# The system file

`system.toml`, beside `pulse.toml`, says how Pulse behaves inside: how many lines may wait to be said, how long Claude may take, what a
model costs. You need none of it to stream. What you like or not is in [`pulse.toml`](../README.md#features), and what is on screen is in
[`world.toml`](features/world.md).

## Change a value

1. Change the number in `system.toml`. The text beside it says what it does and what it may be.
2. Run `cargo run --release -p pulse-hub -- --check`. With a value that cannot work it names the value and what is allowed.
3. Restart the hub. Nothing has to be built.

`git checkout system.toml`, in this folder, brings back all the values that came with Pulse.

## When a price changes

Correct it under `[claude.price]`. Your spend limits are counted with these prices, so with a price that is too low you pay more than your
limit. Pulse cannot see that by itself. `[claude.price.fallback]` is the dearest model that may answer when Opus or Sonnet declines.

## More memory costs more

`[memory]` says how much goes with each request to Claude. Twice the room can cost up to twice as much for what is read. Your spend limits
still hold, so more memory can also mean fewer answers in a day.

The other pages of these docs name the values that Pulse comes with.

## What follows by itself

- A question stays on screen for the longest answer, 30 seconds of waiting for the mouth, and 10 more.
- The window of a question and the chat reader wait for the end of a line for as long as the longest clip may be.
- The card of a job stays for six looks, so it goes away by itself if Pulse stops.
- Votes and hints ask the same question, who is there, so both use `active_minutes` under `[chat]`.
- The hub remembers what led to what for as long as two requests to Claude take.

## If it does not work

| You see | Do this |
|---|---|
| `must be a whole number, 1 to 100` | Use a number in that range |
| `there is no ...` | The name is misspelled or in the wrong table. The message lists the names there are |
| `git pull` stops at `system.toml` | An update changed the file too. Note your values, run `git checkout system.toml` and `git pull`, and put them in again |

## Why

- **The file is the only place of these values.** Without the file, or for a value that it lacks, Pulse uses the copy it was built with.
- **It cannot change what keeps keys and private words off the stream**, or who may do what. A wrong number there would be a leak.
- **Some values only go up.** The lowest `signals_per_second`, `chain_length` and `chain_width` are what Pulse comes with, because
  less has not been tried.
