# Start here

Pulse runs on your PC, and OBS shows it as a web page over your game. You need [Rust](https://rustup.rs) and OBS. The voices and the mic
that come with Pulse need Windows.

## See it first

In the `pulse` folder, run:

```
cargo run --release -p pulse-hub -- --demo
```

Then open `http://127.0.0.1:7777` in a browser. Made-up viewers chat, vote and raid. It connects to nothing, costs nothing and needs no
settings. [More about the demo](overlay.md#see-it-without-a-stream).

## Run it on your stream

1. Copy `pulse.example.toml` to `pulse.toml`.
2. In `pulse.toml`, set `channel` under `[twitch]` to your channel.
3. Run `cargo run --release -p pulse-hub`. This program is **the hub**, and its window tells you what goes on.
4. In OBS, add a Browser Source for `http://127.0.0.1:7777`, the size of your canvas.

You now have chat on screen, votes, hints for viewers, and a persona who reads chat, thanks people and talks when it is quiet. She has
captions and no voice yet. It needs no key and costs nothing.

## The files that you change

| File | Says | Holds keys |
|---|---|---|
| `pulse.toml` | which [features](features.md) are on, and how they behave. It is not committed | yes |
| `world.toml` | [what is on screen](world.md) | no |
| `phrasebook.toml` | [the lines](idle.md) that personas say without Claude | no |
| `system.toml` | [limits and prices](system.md). You rarely need it | no |

After a change in any of them, restart the hub.

## Add one thing at a time

Each step works without the ones after it:

| Step | Add | You get |
|---|---|---|
| 1 | [your persona](persona.md) | Your own character and pictures in place of the ones that come with Pulse |
| 2 | [a voice](voice.md) | It speaks aloud |
| 3 | [your mic](mic.md) | You can talk to it |
| 4 | [an API key](claude.md) and [answering](responder.md) | It answers you and your viewers. From here on it costs money |
| 5 | [recaps and memory](digest.md) | It sums up chat and remembers earlier streams |
| 6 | a second persona and [huddles](huddle.md) | They talk with each other about your stream |
| 7 | [your GitHub repository](github.md), then [sessions](session.md) or [tasks](task.md) | Claude does work for you while you stream |

Before a stream, run `cargo run --release -p pulse-hub -- --check` with the hub closed. It looks for everything that your settings need
and says what is missing. If something is wrong later, see [When something is wrong](trouble.md).
