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
| `http://127.0.0.1:7777/?area=board` | errands, what Claude thinks about, and what it used | 614 x 389 |
| `http://127.0.0.1:7777/?area=desk` | the window with a viewer's question | 634 x 281 |
| `http://127.0.0.1:7777/?area=world` | motes and pulses | the whole canvas |

## What you can turn on

Each feature is a table in `pulse.toml`. Add the table to turn it on, delete it to turn it off, then
restart the hub. `pulse.example.toml` shows every setting.

| Table | What it does | Needs |
|---|---|---|
| `[twitch]` | Reads your chat | your channel's name |
| `[chat]` | Shows chat on screen, and only the newest lines when it is too fast to read | `[twitch]` |
| `[persona]` | Ene: your commands, her captions and picture | nothing |
| `[cast.<name>]` | More characters beside her, who answer when they are called | `[responder]` to answer. Without it they only say what you tell them to |
| `[voice]` | She speaks aloud | nothing, or `setup-voice.ps1` for a natural voice |
| `[reader]` | She reads chat when she is free | nothing |
| `[idle]` | She says something when it is quiet | `phrasebook.toml` |
| `[events]` | She thanks people for subs, gift subs and raids. A burst gets one line | `[twitch]` and `phrasebook.toml`, where you can write your own lines |
| `[ambiance]`, `[lens]` | Motes on screen and a pulse for each message | nothing |
| `[vote]` | Chat votes on the weather or the theme, now and then or on `!vote` | nothing. For the weather, `[ambiance]` |
| `[mic]` | Listens to you, shows your words to viewers, and passes on what you say to her | run `setup-whisper.ps1` for good recognition |
| `[digest]` | Recaps chat, on a timer or on `!digest`, and asks you what chat wants to know | a key under `[claude]`, **costs money** |
| `[responder]` | Answers you, and viewers who say her name or a guest's | a key under `[claude]`, **costs money** |
| `[banter]` | Your characters talk to each other when it is quiet | a table under `[cast]` and a key under `[claude]`, **costs money** |
| `[errand]` | Hands a job on your GitHub repository to one of your Claude agents | a GitHub token, and a key, which **costs money**, or a routine on your Claude subscription |
| `[backstage]` | Shows viewers what Claude is thinking about, and its calls, tokens and cost since the hub started | one of the three above, or it shows nothing |
| `[desk]` | Opens a window with a viewer's question while she thinks and answers. Her cursor picks the message in chat. `cooldown_seconds` makes windows rarer, and she still answers | `[responder]` |

If something is missing or misspelled, the hub does not start and says what to fix.

Before a stream, `cargo run --release -p pulse-hub -- --check` looks for everything your tables need: pictures, phrasebook,
programs, scripts, keys and the port. It prints a line for each, and what to do if one is broken. It starts nothing and
spends nothing, so it cannot tell whether a key is accepted or a channel exists.
Close the hub first, or it says that the port is taken.

## How it looks

Put this line at the top of `pulse.toml`, above the first `[table]`, and restart the hub:

`theme = "signal-ghost"`

| Theme | Looks like |
|---|---|
| `plain` | white text and dark cards, the default |
| `signal-ghost` | neon on near-black, like Serial Experiments Lain |
| `amber-terminal` | an old amber monitor |
| `frutiger-aero` | glass, sky and water |

`!theme amber-terminal` changes it while you are live, until the hub restarts. It changes every Browser Source at once.
Chat keeps the colours that viewers chose for themselves.

## Votes

With `[vote]` on, chat is asked by itself every 15 minutes, if at least three people wrote in the last five. A card at the
top right shows the answers and the count. To vote, a viewer types `!1`, `!2` and so on, and nothing else. Each viewer
counts once, and the last vote stands. With fewer than three voters nothing changes, and a tie is drawn by lot.

The weather is how the motes behave: calm, busy or glitch. The winner lasts three minutes. A winning theme stays until
the next vote or your `!theme`. If chat must not change your look, set `about = ["weather"]`.

## Why she was silent

`cache/pulse.log` has the reasons and warnings of this run, and `cache/pulse.old.log` those of the one before. They say why
a message got no answer or a line was dropped. No chat, no names and nothing you said is in them.

If something seems dead during a stream, open `http://127.0.0.1:7777/healthz` on the same PC. Under `parts`, `down` says
what is wrong with Twitch, her voice, the mic or any other part, and `stops` how often it happened. Viewers never see it.

## What you can tell her

Type these in your chat, or say them without the `!`. With an open mic, start with her name: "Ene, clear chat".

| Type | Say | In Spanish | Effect |
|---|---|---|---|
| `!say <text>` | "say ..." | "di ..." | She says it |
| `!shush` | "shush" | "cállate", "silencio", "deja de hablar" | She stops |
| `!clear` | "clear chat" | "limpia el chat" | Wipes the chat lines |
| `!read` | "read chat" | "lee el chat" | Reads a recent message |
| `!theme <name>` | "theme amber terminal" | "tema amber terminal" | Changes how the overlay looks |
| `!vote`, `!vote weather`, `!vote theme` | "start a vote", "vote on the theme" | "empieza una votación", "voten el tema" | Lets chat decide |
| `!digest` | "chat recap" | "resumen del chat" | Recaps chat |
| `!forget` | "forget everything" | "olvida todo" | She forgets all earlier streams, for good |
| `!talk <text>` | anything else | anything else | She answers |
| `!banter`, `!banter <topic>` | "talk to each other", "talk to each other about ..." | "hablen entre ustedes", "hablen entre ustedes sobre ..." | They play a short scene |
| `!now <text>` | "now playing ..." | "ahora jugando a ..." | She knows what is on, and uses it in replies and recaps. `!now` alone, or "now playing nothing", clears it |
| `!errand <goal>` | "errand ..." | "encargo ..." | Picks an agent, prepares the job and prints a code |
| `!errand <agent> <goal>` | "errand coder, ..." | "encargo coder, ..." | The same, with the agent you name |
| `!confirm <code>` | "confirm 1 2 3 4" | "confirma 1 2 3 4" | Starts it |
| `!answer <text>` | "tell the agent ..." | "dile al agente ..." | Answers its question |
| `!cancel` | "cancel errand" | "cancela el encargo" | Stops it |

## Who she is

Set these under `[persona]` in `pulse.toml` and restart the hub:

| Setting | At first | Does |
|---|---|---|
| `name` | `"Ene"` | What she calls herself, and what viewers and you call her |
| `character` | a cheerful, slightly teasing companion | Her personality: how the replies, the recap and the scenes sound. It finishes "You are Ene, ...", and more sentences may follow |
| `languages` | `[]` | Like `["Spanish", "English"]`, best first. Empty is the language she is spoken to in |

`character` goes into every prompt that is written as her. For more than one line, use three quotes:

```toml
[persona]
character = """
a tired old robot who has seen every game before.
You answer dryly and in few words. You hate Mondays, and you never use exclamation marks.
"""
```

Lines from `phrasebook.toml` are said as you wrote them, so change those there.

Claude also picks her mood for each reply and recap, which picks the picture from `avatar`.

With `[responder]` she remembers the last few things said to her, for ten minutes or until the hub stops.

With `[digest]` too she remembers earlier streams: topics, running jokes and what you are working on, but no viewers and no
chat messages. It is one small file that you can read, `cache/memory.json`, and it never grows past a page or two. What you
told her is in it only while `[mic] captions` are on. `remember = false` under `[digest]` turns it off, and `!forget` empties
it.

All your personas share this memory, in answers and in banter. It also keeps how each errand ended, so you can ask any of
them "what did the coder do?" or "what do you think of it?". An errand with `on_stream = false` leaves nothing in it.

Her rules on links, insults and personal details are built in, so nothing you write in `character` removes them. With a new
name, also change `[mic] names` to spellings of it, and add `"-Prompt", "Hey Kaz, how are you?"` to a `whisper-server.ps1`
line, so that it is written correctly.

## More than one character

Add a table for each one under `[cast]`. The word after the dot is for you, and never shown:

```toml
[cast.shintaro]
name = "Shintaro"
character = "a bored genius who would rather be at home. You answer in few words, and you are kinder than you sound."
names = ["shin taro", "chintaro"]     # other spellings that your mic's recognizer writes
avatar = { neutral = "shintaro/Shintaro_2.webp" }
```

- **You** call one by name: "Shintaro, what do you think?", or `!talk Shintaro, what do you think?`. "Shintaro, say hello"
  makes him say it. While you hold the key, a line without a name is for Ene.
- **Viewers** do the same in chat. If a message has two names, the first one answers.
- **Each other**: they know who else is there and what was said in the last ten minutes, so "Konoha, is Shintaro right?"
  works. With `[banter]` they also talk among themselves.

They take turns, so nobody talks over anybody, and `!shush` stops whoever is talking. They share the limits of
`[responder]`, so more characters do not cost more. `deny` and the built-in rules hold for all of them. Ene still does the
recaps, the reading, the idle lines and the thanks.

### When they talk to each other

`[banter]` lets them play a short scene of two to four lines, every 15 minutes at most, when it has been quiet for some
seconds and somebody wrote in chat lately. `!banter the last boss` asks for one now, about that. People come first: when you
speak, or one of them answers somebody or reads chat, the rest of the scene is dropped. They know what you set with `!now`.
Each scene is one request to Claude, under a `max_usd` of its own. They do not remember a scene when you ask them about it later.

A picture is on screen only while its character talks, and then fades out slowly.

`languages` works as it does for her. A character without `avatar` gets a drawn face. One without its own voice sounds like
Ene. For another voice, add `[cast.shintaro.voice]` with a `command`, as under `[voice]`. With `neural-voice.ps1`, give
each its own `server` with another `-Port`, and use that port in `command`. Each one loads the voice again, so watch your memory.

## Chat's questions

With `[digest]` on, she keeps the questions that chat left open. When nobody has talked for some seconds she passes one on:
"Chat wants to know: ...". Answer aloud or in chat, without saying her name, and she adds "That one was for Vee." She asks
each question once, at most one in 4 minutes (`ask_every_minutes`), and lets it go if you do not answer. `ask = false` under `[digest]` turns it off.

## Her voice

| | Windows speech, `voice.ps1` | Natural voice, `neural-voice.ps1` |
|---|---|---|
| Sounds like | a screen reader | a person |
| Languages | one for each voice | Spanish and English, chosen for each line |
| Needs | nothing | `setup-voice.ps1` once, 170 MB on disk and 400 MB of memory |
| Time to speak a line | 0.4 s | 0.2 to 0.5 s, on 4 threads of the processor |

**To switch between them**

1. For the natural voice, run `powershell -ExecutionPolicy Bypass -File setup-voice.ps1` once.
2. In `pulse.toml`, find `[voice]`. Only one voice may be on. A line with a `#` in front is off.
   - Natural voice: `server` and the `command` that starts with `curl.exe` on, the `command` with `voice.ps1` off.
   - Windows speech: the `command` with `voice.ps1` on, the other two off.
3. Restart the hub. For the natural voice its window says `the neural voice is ready`.

`pulse.example.toml` has all three lines to copy. If both `command` lines are on, the hub does not start.

**To change how she sounds**, edit these, or add them at the end of the list if they are not there, and restart the hub:

| Voice | Setting | Values |
|---|---|---|
| Natural, in `server` | `"-Voice", "1"` | 0 to 9. 0 to 4 are the higher ones |
| | `"-Pitch", "3"` | -12 to 12, higher is higher. Spanish gets hard to follow from 5 up |
| | `"-Robot", "0.6"` | 0 to 1, how much she sounds like a machine. 0 is a person |
| | `"-Speed", "1.05"` | 0.5 to 2, higher is faster |
| | `"-Steps", "3"` | 5 is cleaner and takes half as long again. With 2 she loses words |
| | `"-Language", "es"` | `es` or `en`, only for lines too short to tell |
| | `"-Threads", "4"` | 2 if a game stutters, which takes longer. 8 was slower than 4 when tried |
| Windows, in `command` | `"-Voice", "Microsoft Zira Desktop"` | `Microsoft Sabina Desktop` is Spanish, if Windows has it |
| | `"-Rate", "1"` | -10 to 10 |

To hear all ten natural voices, run `powershell -ExecutionPolicy Bypass -File neural-voice.ps1 -Samples cache/voice-samples` and
open that folder.

If she is silent, look in the hub's window for `a line was not voiced`. Her captions still show.

The natural voice is Supertonic 3. Its licence lets you earn money with it, but you must say that it is machine-made, so
write it in your channel's description.

Any other engine fits if a program can read a line on stdin and write a WAV file to `{out}`. If its model is slow to
load, start it with `server` and let `command` ask it.

## Your mic

`[mic] record` picks how she listens:

- `listen.ps1` keeps the mic open, whichever window has the focus. Your words appear above hers on the
  overlay while you speak, and a word can still change until you pause. She only acts on a line that starts or ends with her name
  or one of `names`, which are other spellings of it. Without `names` she acts on every line. A breath does not end
  what you tell her, a pause of 0.7 seconds does.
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

### Key or subscription

Errands run on `api_key` under `[claude]`, or on your Claude subscription (Pro, Max, Ultra, Team or Enterprise). You can have
both, and the agent you name decides:

| In `pulse.toml` | Errands run on |
|---|---|
| only `api_key` | the key |
| only `routine` and `routine_token` | the subscription |
| both | the subscription, except agents with `runs_on = "key"` |

`runs_on` under `[errand]` changes the default for all agents. The hub's window says which one it is before you confirm. If
your plan's limit is reached the errand does not start, and it never moves to the key by itself. Recaps, answers and banter
always need the key.

### Set up the subscription

You do this once. It makes a routine on claude.ai, which Pulse fires for each errand.

1. Do the steps at the top of "Errands" first. `github_token` is still needed, because Pulse looks on GitHub for the result.
2. Connect GitHub to Claude at [claude.ai/connect-github](https://claude.ai/connect-github).
3. Copy the routine's prompt. In PowerShell, from this folder: `Get-Content -Raw errand-routine.md | Set-Clipboard`
4. At [claude.ai/code/routines](https://claude.ai/code/routines), make a routine:
   - **Prompt:** paste it, all of it.
   - **Repository:** the one in `repo`.
   - **Model:** the one that all these errands will use.
   - **Connectors:** remove them all. Errands need none.
   - **Trigger:** API, and no schedule.
5. Generate the trigger's token. It is shown only once. Put it in `pulse.toml` with the id from the trigger's address:

   ```toml
   [errand]
   routine = "trig_..."
   routine_token = "..."
   ```

6. Protect your main branches with rules that you cannot bypass either. On a subscription the agent acts on GitHub as you, not
   by `github_token`, so `opens` and "never merge" are only instructions to it.
7. Close the hub, run `cargo run --release -p pulse-hub -- --check`, and look for `[errand] routine`. It cannot tell whether
   the token is accepted.
8. Start the hub and try something small, like "errand writer, fix one typo in the README".

If `errand-routine.md` changes, paste it into the routine again.

**What is different on a subscription**

- It uses your plan's limits. `max_usd`, `max_usd_per_day`, `model` and `effort` do nothing.
- An agent does not ask you things. If it is stuck, it says so in the pull request or issue that it opens.
- `!cancel` only stops following it. Stop it on its page. The hub's window prints the link.
- Skills are read from the repository, so a folder that is only on your PC does nothing.
- Without a key, say which agent you want, as in "errand coder, ...". With one, a small call on the key can choose.

**If it does not work**

| What you see | What to do |
|---|---|
| The hub does not start, `must be only the id` | Set `routine` to the `trig_...` part of the address, not all of it |
| `firing the routine failed: 401` | The token is wrong. Generate a new one and paste it again |
| `looking on GitHub failed` | Check that `github_token` has not expired and is for this repository |
| She says that the errand failed after two hours | Nothing with the errand's id was opened. Open the link in the hub's window to see why |

### Cost and privacy

**Cost with a key.** Each errand stops at `max_usd`, and all of them together at `max_usd_per_day` in any 24 hours. Both can
end a little over, by one request. The hub's window prints what each one cost. A cheaper `model`, a lower `effort`
and a lower `max_usd` can be set for each agent.

**What viewers get.** The job, one sentence for each question, one for the result, and the agent's whole report, which
scrolls by on the card. Pulse hides what looks like a key, a password, an email or network address, a phone number or a
user's folder. It leaves out links and every line with a phrase from `deny`. It goes by how things look, so it can miss
one, and it cannot know that an ordinary word is a secret. Add such words to `deny`. Set `full_report = false` to keep the report in the hub's window, or
`on_stream = false` to keep all of it there.

**What your personas know.** While an errand runs, you can ask any of them how it is going. They know the job, the step it is
on, how long it has taken and, with a key, what it has cost so far. Anybody in chat can ask too. On a subscription nobody can
tell the step or the cost. After it ends they know the report, until the next errand, a restart or `!forget`.

The code and the full reports are printed in the hub's window, so keep that window off stream. The agent
runs in Anthropic's cloud and cannot see your PC.

## For developers

Start with `skills/pulse-dev/SKILL.md`. The contract is `skills/pulse-dev/design.md`, and `docs/pulse-rust-review.md` says what is still weak.
