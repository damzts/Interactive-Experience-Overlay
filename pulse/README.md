# Pulse

Pulse puts a character on your stream who takes part in it. Ene hears you, reads your Twitch chat, answers both, and speaks. You
can have several characters, and any of them can do any of this. Claude writes what they answer, and can also do jobs on your
GitHub repository while you stream.

It runs on your PC. OBS shows it as a web page over your game.

## How it works

Four sides take part: you, your viewers, the characters, and Claude. A small program, the **hub**, passes what happens between
them.

```
 You      mic, !commands ──┐             ┌── caption, picture, voice ──┐
                           ├──▶  hub  ───┤                             ├──▶ web page ──▶ OBS
 Viewers  chat, votes ─────┘    │   ▲    └── chat, cards, birds ───────┘
                                ▼   │
                               Claude
```

| From | To | How |
|---|---|---|
| You | the characters | Your mic, or a `!command` in chat. Nobody else can give commands |
| Viewers | the characters | Chat. They say a name to get an answer |
| Viewers | the picture | Votes. Only the counted result does something |
| The characters | viewers | One line at a time, with a caption, a picture and a voice |
| You | viewers | Your words as captions |
| The characters | each other | A huddle about something that happened |
| You | Claude | Questions, recaps, and jobs on GitHub, which need a code before they start unless you turn that off |
| Claude | you and viewers | A character says what it wrote. It never speaks by itself |

Each feature is one or more **nodes**: small parts that hear some of what happens and say something back. For example, Vee writes
"Ene, what game is this?":

1. `twitch` reads the message and tells the hub.
2. `chat-wall` hears it and draws it on screen.
3. `responder` hears it too, sees Ene's name, and asks Claude for an answer.
4. `mouth` gets the answer. When nobody else is talking, it says it.
5. `presenter` shows the caption and Ene's picture, and `voice` makes the sound.

Any feature can be off, and the others go on without it.

## Run it

You need Rust. From this folder:

1. Copy `pulse.example.toml` to `pulse.toml`.
2. In `pulse.toml`, set `channel` under `[twitch]` to your channel.
3. `cargo run --release -p pulse-hub`
4. In OBS add a Browser Source for `http://127.0.0.1:7777`, the size of your canvas.

`pulse.toml` holds your keys and is not committed. `world.toml` says [what is on screen](docs/features/world.md).
`system.toml` has [limits and prices](docs/system.md) that you rarely need.

To see it first, `cargo run --release -p pulse-hub -- --demo` shows it with made-up viewers. It needs no `pulse.toml` and
[connects to nothing](docs/overlay.md#see-it-without-a-stream).

[The overlay](docs/overlay.md) explains sizes, themes, and how to place each component yourself.

## Features

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, then restart the hub.
`pulse.example.toml` has every table to copy, and each page has its settings.

| Feature | Table | What it does | Needs |
|---|---|---|---|
| [Reading your chat](docs/features/twitch.md) | `[twitch]` | Connects to your channel | your channel's name |
| [Chat on screen](docs/features/chat.md) | `[chat]` | Shows the newest messages | `[twitch]` |
| [Your personas](docs/features/persona.md) | `[persona.<id>]`, `[cast]` | One or several characters with captions and pictures, who does what, and your commands | nothing |
| [Voices](docs/features/voice.md) | `[persona.<id>.voice]` | They speak aloud | `setup-voice.ps1`, or `setup-nemo.ps1` for an NVIDIA card |
| [Your mic](docs/features/mic.md) | `[mic]` | Hears you, and shows your words to viewers | `setup-whisper.ps1`, or `setup-nemo.ps1` |
| [Reading chat aloud](docs/features/reader.md) | `[reader]` | Reads messages aloud when nobody is talking | `[twitch]` |
| [Talking when it is quiet](docs/features/idle.md) | `[idle]` | Says a line that you wrote | `phrasebook.toml` |
| [Thanking people](docs/features/events.md) | `[events]` | Reacts to subs, gift subs, raids and new followers | `[twitch]`, `phrasebook.toml` |
| [Votes](docs/features/vote.md) | `[vote]` | Chat votes on the weather or the theme | `[twitch]` |
| [Hints for viewers](docs/features/hints.md) | `[hints]` | Tells viewers what they can do, and when a vote is coming | `[twitch]`, and something that viewers can use |
| [Answering](docs/features/responder.md) | `[responder]` | Answers you, and viewers who say a name | an API key, **costs money** |
| [Recaps, chat's questions and memory](docs/features/digest.md) | `[digest]` | Sums up chat, asks you what chat wants to know, and remembers earlier streams | an API key, **costs money** |
| [They put their heads together](docs/features/huddle.md) | `[huddle]` | Your personas talk over what happened, and it ends in an idea or a question for you, or in a bet | two personas, `[digest]` and an API key, **costs money** |
| [Sessions](docs/features/session.md) | `[session]` | Hands a job on your GitHub repository to one of your own Claude agents | `[github]` and an API key, **costs money** |
| [Tasks](docs/features/task.md) | `[task]` | Hands a job on your GitHub repository to Claude on your subscription | `[github]` and a Claude subscription |
| [What Claude does, on screen](docs/features/backstage.md) | `[backstage]` | Shows what Claude is thinking about and what it used | `[responder]`, `[digest]`, `[huddle]` or `[session]` |
| [A window for a viewer's question](docs/features/desk.md) | `[desk]` | Shows the question while a persona thinks and answers | `[responder]` |

All of them except `[twitch]`, `[chat]`, `[vote]`, `[hints]` and `[backstage]` also need a persona.

What all of this looks like is in [`world.toml`](docs/features/world.md): the components on screen, such as a telephone line where each
message lands as a bird, effects such as rain, and the theme.

Four more parts of `pulse.toml` turn nothing on by themselves:

| Setting | What it is for |
|---|---|
| `bind`, `origins` | [The address of the overlay](docs/overlay.md#settings) |
| `[host]` | [Who can give commands](docs/commands.md#who-can-command) |
| `[claude]` | [The API key, and what Claude costs](docs/claude.md) |
| `[github]` | [The repository of sessions and tasks](docs/github.md) |

## What you can say to them

Everything that you can type or say is in [the list of commands](docs/commands.md), such as `!say`, `!shush` and `!digest`.

## When something is wrong

- **The hub does not start.** Something is missing or misspelled, and the last line in its window says what to fix.
- **Before a stream**, close the hub and run `cargo run --release -p pulse-hub -- --check`. It looks for everything that your
  tables need: pictures, phrasebook, programs, scripts, keys and the port. It prints a line for each, and what to do if one is
  broken. It starts nothing and spends nothing. It asks only GitHub, so it cannot tell whether another key is accepted or a
  channel exists.
- **Nobody spoke.** `cache/pulse.log` has the reasons and warnings of this run, and `cache/pulse.old.log` those of the one
  before. They say why a message got no answer or a line was dropped. No chat, no names and nothing you said is in them.
- **Something seems dead during a stream.** Open `http://127.0.0.1:7777/healthz` on the same PC. Under `parts`, `down` says what
  is wrong with Twitch, a voice, the mic or any other part, and `stops` how often it happened. Viewers never see it.
- **One feature does not work.** "If it does not work" on its page says what you may see and what to do.

## For developers

Start with `skills/pulse-dev/SKILL.md`. `skills/pulse-dev/design.md` has what holds for all features, and how to add one.
