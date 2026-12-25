# Pulse

Pulse puts characters on your stream who take part in it. They hear you, read your Twitch chat, answer both, and speak. Claude writes what
they answer, and can also do jobs on your GitHub repository while you stream. It runs on your PC, and OBS shows it as a web page over your
game.

**[Read the docs](https://damzts.github.io/Interactive-Experience-Overlay/)**, or the same pages [in this repository](docs/README.md).

## Try it

You need Rust. From this folder:

```
cargo run --release -p pulse-hub -- --demo
```

Then open `http://127.0.0.1:7777`. It shows made-up viewers, connects to nothing and needs no settings.

## Where to go next

| You want to | Read |
|---|---|
| run it on your stream | [Start](docs/use/start.md) |
| see what it can do | [Turn things on](docs/use/turn-on.md) |
| understand how it works | [The big picture](docs/concepts/big-picture.md) |
| change it | [Changing Pulse](docs/concepts/changing-pulse.md) |
