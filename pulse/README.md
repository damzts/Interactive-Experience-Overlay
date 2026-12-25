# Pulse

**A hub where programs join, information flows between them, and you see it.**

```
  programs join          information flows          you see it

  chat ─────────┐                                ┌─▶ a web page
  a sensor ─────┼────────▶     HUB     ──────────┤
  your script ──┘        ▲             │         └─▶ any program that listens
                         └─────────────┘
```

- **Anything that opens a WebSocket can join**, in any language. It says what it knows and hears what it asked for.
- **No program has to know another.** Add one, or take one away, and the rest goes on.
- **The page shows what is true now.** How that looks is a folder of plain CSS and JavaScript, and nothing has to be built.
- **You decide who may say and hear what.** It all runs on your PC.

It turns out that this works very well for streaming: the page is transparent, so OBS shows it over your game. That is why Pulse comes with
Twitch chat, votes, effects, and characters who listen and talk. They are optional, and they join the same hub under the same rules.

**[Read the docs](https://damzts.github.io/Interactive-Experience-Overlay/)**, or the same pages [in this repository](docs/README.md).

## Try it

You need Rust. From this folder:

```
cargo run --release -p pulse-hub -- --demo
```

Then open `http://127.0.0.1:7777`. It shows a made-up stream, connects to nothing and needs no settings.

## Where to go next

| You want to | Read |
|---|---|
| connect something of your own | [Connect a program](docs/use/connect.md) |
| run it on your stream | [Start](docs/use/start.md) |
| see what comes with it | [Turn things on](docs/use/turn-on.md) |
| understand how it works | [The big picture](docs/concepts/big-picture.md) |
| change it | [Changing Pulse](docs/concepts/changing-pulse.md) |
