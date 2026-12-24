# All features

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, then restart the hub.
`pulse.example.toml` has every table to copy, and each page has its settings.

| Feature | Table | What it does | Needs |
|---|---|---|---|
| [Reading your chat](twitch.md) | `[twitch]` | Connects to your channel | your channel's name |
| [Chat on screen](chat.md) | `[chat]` | Shows the newest messages | `[twitch]` |
| [Your personas](persona.md) | `[persona.<id>]`, `[cast]` | One or several characters with captions and pictures, who does what, and your commands | nothing |
| [Voices](voice.md) | `[persona.<id>.voice]` | They speak aloud | `setup-voice.ps1`, or `setup-nemo.ps1` for an NVIDIA card |
| [Your mic](mic.md) | `[mic]` | Hears you, and shows your words to viewers | `setup-whisper.ps1`, or `setup-nemo.ps1` |
| [Reading chat aloud](reader.md) | `[reader]` | Reads messages aloud when nobody is talking | `[twitch]` |
| [Talking when it is quiet](idle.md) | `[idle]` | Says a line that you wrote | `phrasebook.toml` |
| [Thanking people](events.md) | `[events]` | Reacts to subs, gift subs, raids and new followers | `[twitch]`, `phrasebook.toml` |
| [Votes](vote.md) | `[vote]` | Chat votes on the weather or the theme | `[twitch]` |
| [Hints for viewers](hints.md) | `[hints]` | Tells viewers what they can do, and when a vote is coming | `[twitch]`, and something that viewers can use |
| [Answering](responder.md) | `[responder]` | Answers you, and viewers who say a name | an API key, **costs money** |
| [Recaps, chat's questions and memory](digest.md) | `[digest]` | Sums up chat, asks you what chat wants to know, and remembers earlier streams | an API key, **costs money** |
| [They put their heads together](huddle.md) | `[huddle]` | Your personas talk over what happened, and it ends in an idea or a question for you, or in a bet | two personas, `[digest]` and an API key, **costs money** |
| [Sessions](session.md) | `[session]` | Hands a job on your GitHub repository to one of your own Claude agents | `[github]` and an API key, **costs money** |
| [Tasks](task.md) | `[task]` | Hands a job on your GitHub repository to Claude on your subscription | `[github]` and a Claude subscription |
| [What Claude does, on screen](backstage.md) | `[backstage]` | Shows what Claude is thinking about and what it used | `[responder]`, `[digest]`, `[huddle]` or `[session]` |
| [A window for a viewer's question](desk.md) | `[desk]` | Shows the question while a persona thinks and answers | `[responder]` |

All of them except `[twitch]`, `[chat]`, `[vote]`, `[hints]` and `[backstage]` also need a persona.

What all of this looks like is in [`world.toml`](world.md): the components on screen, such as a telephone line where each
message lands as a bird, effects such as rain, and the theme.

Four more parts of `pulse.toml` turn nothing on by themselves:

| Setting | What it is for |
|---|---|
| `bind`, `origins` | [The address of the overlay](overlay.md#settings) |
| `[host]` | [Who can give commands](commands.md#who-can-command) |
| `[claude]` | [The API key, and what Claude costs](claude.md) |
| `[github]` | [The repository of sessions and tasks](github.md) |
