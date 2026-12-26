# What personas say

Many features want a persona to say something. If each spoke by itself, they would talk over each other. So they only offer lines, and one part of Pulse, the mouth, says one at a time.

```
 answer ────┐
 thank-you ─┼─▶ offers ─▶ THE MOUTH ─▶ one line ─┬─▶ caption and picture
 recap ─────┤                                    └─▶ voice
 quiet line ┘
```

The most important one goes first:

1. news for you, and thanks
2. a recap
3. an answer, or the result of a vote
4. a chat message read aloud
5. a line because it is quiet

A line is dropped if it waited too long, repeats another, is too long, or has a word from `deny`. A line because it is quiet, or one of chat read aloud, is also dropped if it comes too soon after another. What you ask for skips the pauses and may repeat. Only `!shush` cuts a line that is being said.

`deny` takes whole words and phrases, so `"spic"` leaves "spicy" alone. A `*` at an end lets the word go on: `"*word*"` also finds it inside others.

## Lines without Claude

These ask no model and cost nothing.

**Reading chat aloud.** `[reader]` picks the newest message that is fit to say, on `!read` or by a rule. Links, mentions and emote names are left out. Commands, your own messages, long ones and those with a word
from `deny` are skipped.

**Talking when it is quiet.** `[idle]` says a line from `phrasebook.toml`, on `!idle` or by a rule. If the persona whose turn it is has no fresh line, the next one takes it.

```toml
[[line]]
text = "It is far too dry in here."
effect = "rain"
who = ["ene"]
```

Only `text` is needed. With `effect`, the line changes the world. That is safe because you wrote it: no model may choose an effect.

**Thanking people.** `[events]` reacts to subs, resubs, gifts, raids and new followers. Only one thank-you waits at a time, and what happens meanwhile joins it. So a busy minute is a few lines.

- A follower is thanked once until the hub restarts. Many at once are thanked as a number, because follow bots have names that are made to be read aloud.
- A name with a word from `deny` is not thanked. An anonymous giver is "someone".
- Each kind can have its own table, such as `[events.raid]`, to turn it off, choose who does it, or pass over small ones.
- Lines are built in. Yours replace them only for that event, language and `who`:

```toml
[[line]]
event = "raid"
text = "¡Una raid! ¡Es {name}, con {count} personas!"
language = "Spanish"
who = ["shintaro"]
```

A line of yours in a third language needs `who` and no `language`.

## Voices

`[persona.<id>.voice]` gives one a voice. A persona without it sounds like `main`.

| `engine` | Runs on | Setup | Good for |
|---|---|---|---|
| `"supertonic"` | the processor | `setup-voice.ps1` | every PC. Its licence asks you to say in your channel's description that the voice is machine-made |
| `"nemo"` | an NVIDIA card or the processor | `setup-nemo.ps1` | speed with a card. It can also hear you |

- **The sound comes from the page in OBS**, so it is mixed there. The caption is on time even if the clip is late, and a clip that is too late is not played.
- **Clips are kept** in `cache/voice` and used again. They can quote chat, so delete the folder if you do not want that.
- **Loudness:** no voice gets louder than it was made. Turn the loud one down with `volume`. If all are too quiet, raise the source in OBS.
- **To hear the voices of Supertonic**, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples`.

Any other engine fits if a program reads a line on stdin and writes a WAV file to `{out}`. Set that program as `command`. If its model loads slowly, keep it running with
`server`. This is what a voice of Supertonic stands for:

```toml
[persona.ene.voice]
server = ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", "neural-voice.ps1", "-Voice", "1", "-Port", "7791"]
command = ["curl.exe", "-sSf", "-m", "14", "--retry", "8", "--retry-connrefused", "--retry-delay", "1", "--data-binary", "@-", "-o", "{out}", "http://localhost:7791/"]
```

## If it does not work

| What you see | What to do |
|---|---|
| `a line was dropped`, `a line was not voiced` | The reason is on the same line |
| `nobody can hear her` | Turn on the source with everything in OBS, or the one with `?area=persona` |
| `run setup-voice.ps1` or `run setup-nemo.ps1` | The engine is not installed, or not for that `device`. Run it |
| `has no line that it may say` | Every line of the phrasebook is for somebody else or in another language. Add one |
| `the table [events] is gone from this file` | Your phrasebook is from an older Pulse. The message has the lines to put in its place |
