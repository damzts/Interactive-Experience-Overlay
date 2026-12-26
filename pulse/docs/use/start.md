# Start

You need [Rust](https://rustup.rs), and OBS for a stream. The voices and the mic that come with Pulse need Windows. Run everything from the `pulse` folder.

## See it first

```
cargo run --release -p pulse-hub -- --demo
```

Open `http://127.0.0.1:7777` in a browser. Made-up viewers chat, vote and raid. It connects to nothing and costs nothing.

## Run it on your stream

1. Copy `pulse.example.toml` to `pulse.toml`.
2. In `pulse.toml`, set `channel` under `[twitch]` to your channel.
3. Run `cargo run --release -p pulse-hub`. This program is **the hub**. Its window tells you what goes on.
4. In OBS, add a **Browser** source with the URL `http://127.0.0.1:7777`, and the width and height of your canvas.

You now have chat on screen, votes, hints for viewers, and a persona who reads chat, thanks people and talks when it is quiet. She has captions
and no voice yet. It needs no key and costs nothing.

For anything else than a stream you need no channel and no OBS. [Connect a program](connect.md) of your own and show what it says in a browser.

## Before each stream

With the hub closed, run:

```
cargo run --release -p pulse-hub -- --check
```

It says what is missing, and what to do about it.
