# Pulse

A stream overlay with a persona, Ene. Twitch chat comes in, she reacts, and OBS draws it from a web
page. It runs on your PC.

## Run it

You need Rust. From this folder:

1. Copy `pulse.example.toml` to `pulse.toml`.
2. In `pulse.toml`, set `channel` under `[twitch]` to your channel and add `"twitch"` to `nodes`.
3. `cargo run --release -p pulse-hub`
4. In OBS add a Browser Source for `http://127.0.0.1:7777`, the size of your canvas.

`pulse.toml` holds your keys and is not committed.

## What you can turn on

Each is a name in `nodes`. The sections and passes it needs are in `pulse.example.toml`.

| Node | What it does | Needs |
|---|---|---|
| `voice` | Ene speaks aloud | Windows speech, `[voice]` |
| `chat-reader` | Reads chat when she is free | nothing |
| `idle` | Says something when it is quiet | `phrasebook.toml` |
| `ambiance`, `lens` | Motes on screen and a pulse per message | nothing |
| `chat-digest` | Recaps chat, on a timer or `!digest` | a key under `[claude]`, **costs money** |
| `responder` | Answers you, and viewers who say "ene" | a key under `[claude]`, **costs money** |
| `host-mic` | Hold F9 to talk to her | `[mic]`; run `setup-whisper.ps1` for good recognition |

## What you can tell her

Type these in your chat, or say them while holding F9 without the `!`.

| Type | Say | Effect |
|---|---|---|
| `!say <text>` | "say ..." | She says it |
| `!shush` | "shush" | She stops |
| `!clear` | "clear chat" | Wipes the chat lines |
| `!read` | "read chat" | Reads a recent message |
| `!digest` | "chat recap" | Recaps chat |
| `!talk <text>` | anything else | She answers |

## For developers

See `HANDOFF.md`. `DESIGN.v2.md` is the contract and `docs/CHECKS.md` lists what to check on a stream.
