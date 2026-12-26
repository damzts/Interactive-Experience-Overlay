# Pulse

**Pulse is a live hub on your own computer. Information comes in, rules and Claude react to it, and a world on screen shows it all happening.**

| Part | Think of | What it does |
|---|---|---|
| **Inputs** | a hub | Bring information in: Twitch chat, your voice, or any program that opens a WebSocket |
| **Rules** | a home assistant | When this happens, or while that is true, do something |
| **Claude** | an agent with a character sheet | Answers, recaps, remembers and does jobs, through personas that you write |
| **World** | a window on all of it | The overlay where you and your viewers see what is going on |

Each part is optional and none has to know another. It works well for streaming, because OBS can show the world over your game, but it needs no stream.

**[Read the docs](https://damzts.github.io/Interactive-Experience-Overlay/)**, or the same pages [in this repository](docs/README.md).

## Try it

You need Rust. From this folder:

```
cargo run --release -p pulse-hub -- --demo
```

Then open `http://127.0.0.1:7777`. It shows a made-up stream, connects to nothing and needs no settings.
[Start](docs/start.md) says how to run it on yours.
