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
| `http://127.0.0.1:7777/?area=board` | errands | 614 x 389 |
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
| `[mic]` | Listens to you, shows your words to viewers, and passes on what you say to her | run `setup-whisper.ps1` for good recognition |
| `[digest]` | Recaps chat, on a timer or on `!digest` | a key under `[claude]`, **costs money** |
| `[responder]` | Answers you, and viewers who say "ene" | a key under `[claude]`, **costs money** |
| `[errand]` | Hands a job on your GitHub repository to one of your Claude agents | a key and a GitHub token, **costs money** |
| `[recorder]` | Keeps every signal in `recordings/`, chat included | nothing |

If something is missing or misspelled, the hub does not start and says what to fix.

## What you can tell her

Type these in your chat, or say them without the `!`. With an open mic, start with her name: "Ene, clear chat".

| Type | Say | Effect |
|---|---|---|
| `!say <text>` | "say ..." | She says it |
| `!shush` | "shush" | She stops |
| `!clear` | "clear chat" | Wipes the chat lines |
| `!read` | "read chat" | Reads a recent message |
| `!digest` | "chat recap" | Recaps chat |
| `!talk <text>` | anything else | She answers |
| `!errand <goal>` | "errand ..." | Picks an agent, prepares the job and prints a code |
| `!errand <agent> <goal>` | "errand coder, ..." | The same, with the agent you name |
| `!confirm <code>` | "confirm 1 2 3 4" | Starts it |
| `!answer <text>` | "tell the agent ..." | Answers its question |
| `!cancel` | "cancel errand" | Stops it |

## Your mic

`[mic] record` picks how she listens:

- `listen.ps1` keeps the mic open, whichever window has the focus. Your words appear above hers on the
  overlay while you speak, and a word can still change until you pause. She only acts on a line that starts or ends with one of `names`.
- `record.ps1` has no open mic, only a key to hold (`-Key`). Leave out `names`.

`listen.ps1` has two keys. Change them in the `record` line, then restart the hub:

| Setting | At first | Does |
|---|---|---|
| `"-HoldKey", "F9"` | F9 | Hold it to talk to her without saying her name, also while the mic is closed |
| `"-OpenKey", "F10"` | F10 | Opens or closes the mic, with a high or a low beep |

A key is a name like `F9`, `M`, `5`, `Ctrl+Shift+M`, `Mouse4` or `Mouse5`, and `""` is no key. The open key no longer
reaches other programs, so do not pick a letter you type. Add `"-Closed"` to start with the mic closed.
Windows hides the hold key while a program run as administrator has the focus, OBS included.

The mic is open even while you are muted in OBS. Close it with its key to stop the captions. Wear
headphones, or her voice is captioned as yours. `captions = false` turns your captions off.

`whisper-server.ps1` in `server` keeps the recognizer loaded, which is what makes the captions live. It uses 4 threads
of the processor while you speak. Add `"-Threads", "8"` for speed or `"2"` if a game suffers. `"-Language"`
set to the one you speak most, like `"es"` or `"en"`, is faster than `"auto"`. With `"es"`, English was still
written in English when tried.

If she does not react to her name, look for `mic heard` in the hub's window and add that spelling to `names`.

## Errands

1. On GitHub, make a fine-grained token for your repository only, with **Contents**, **Pull requests** and
   **Issues** set to read and write. Put it in `pulse.toml` under `[errand]` with `repo` and `base`.
2. Protect your main branches on GitHub. The token can push, and only the agent's instructions keep it
   on its own `errand/...` branch.
3. Give it at least one agent, `[errand.agents.<name>]`. `pulse.example.toml` has a coder, a reviewer and a writer.
4. Restart the hub and say what you want done. Ene tells you who takes it, asks you what they ask, and says the
   result. A card at the top right shows where it stands.

**Agents.** `description` decides which jobs an agent gets, so write it like a job title with its limits.
`instructions` say how to work. `skills` are folders next to `pulse.toml` with a `SKILL.md` in them. To teach an
agent something new, write a folder like `skills/pulse-dev` and add it to the list.

**Cost.** Each errand stops at `max_usd`, and all of them together at `max_usd_per_day` in any 24 hours. Both can
end a little over, by one request. The hub's window prints what each one cost. A cheaper `model`, a lower `effort`
and a lower `max_usd` can be set for each agent.

**What viewers get.** The job, one sentence for each question, and one for the result. Links are left out, and
nothing with a phrase from `deny` is shown or said. Set `on_stream = false` to keep all of it in the hub's window.

The code and the full reports are printed in the hub's window, so keep that window off stream. The agent
runs in Anthropic's cloud and cannot see your PC.

## For developers

See `HANDOFF.md`. `DESIGN.md` is the contract and `docs/CHECKS.md` lists what to check on a stream.
