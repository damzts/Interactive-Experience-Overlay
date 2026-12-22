# Pulse

A stream overlay with a persona, Ene. Twitch chat comes in, she reacts, and OBS draws it from a web
page. It runs on your PC.

## Run it

You need Rust. From this folder:

1. Copy `pulse.example.toml` to `pulse.toml`.
2. In `pulse.toml`, set `channel` under `[twitch]` to your channel.
3. `cargo run --release -p pulse-hub`
4. In OBS add a Browser Source for `http://127.0.0.1:7777`, the size of your canvas.

`pulse.toml` holds your keys and is not committed.

To place Ene and the chat yourself, add one Browser Source for each part instead, then drag them in OBS:

| Address | Shows | Size on a 1080p canvas |
|---|---|---|
| `http://127.0.0.1:7777/?area=chat` | chat | 1075 x 713 |
| `http://127.0.0.1:7777/?area=persona` | Ene, and her voice | 461 x 626 |
| `http://127.0.0.1:7777/?area=caption` | what she says | 1267 x 194 |
| `http://127.0.0.1:7777/?area=world` | motes and pulses | the whole canvas |

## What you can turn on

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, then
restart the hub. `pulse.example.toml` shows every setting.

| Table | What it does | Needs |
|---|---|---|
| `[twitch]` | Reads your chat | your channel's name |
| `[chat]` | Shows chat on screen | `[twitch]` |
| `[persona]` | Ene: your commands, her captions and picture | nothing |
| `[voice]` | She speaks aloud | Windows speech |
| `[reader]` | She reads chat when she is free | nothing |
| `[idle]` | She says something when it is quiet | `phrasebook.toml` |
| `[ambiance]`, `[lens]` | Motes on screen and a pulse for each message | nothing |
| `[mic]` | Hold F9 to talk to her | run `setup-whisper.ps1` for good recognition |
| `[digest]` | Recaps chat, on a timer or on `!digest` | a key under `[claude]`, **costs money** |
| `[responder]` | Answers you, and viewers who say "ene" | a key under `[claude]`, **costs money** |
| `[errand]` | Hands a job on your GitHub repository to a Claude agent | a key and a GitHub token, **costs money** |
| `[recorder]` | Keeps every signal in `recordings/`, chat included | nothing |

If something is missing or misspelled, the hub does not start and says what to fix.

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
| `!errand <goal>` | "errand ..." | Prepares a job and prints a code |
| `!confirm <code>` | "confirm 1 2 3 4" | Starts it |
| `!answer <text>` | "tell the agent ..." | Answers its question |
| `!cancel` | "cancel errand" | Stops it |

## Errands

1. On GitHub, make a fine-grained token for your repository only, with **Contents**, **Pull requests** and
   **Issues** set to read and write. Put it in `pulse.toml` under `[errand]` with `repo` and `base`.
2. Protect your main branches on GitHub. The token can push, and only the agent's instructions keep it
   on its own `errand/...` branch.
3. Restart the hub and say what you want done.

The job's text and the code are printed in the hub's window, so keep that window off stream. The agent
runs in Anthropic's cloud and cannot see your PC. Each errand stops at `max_usd`.

## For developers

See `HANDOFF.md`. `DESIGN.md` is the contract and `docs/CHECKS.md` lists what to check on a stream.
