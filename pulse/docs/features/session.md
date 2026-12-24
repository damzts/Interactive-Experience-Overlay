# Sessions

`[session]` hands a job on your GitHub repository to one of your own Claude agents, which works in Anthropic's cloud. You say what
you want done, and forget about it. A persona tells you who takes it and says the result. A card at the top right shows the job.
With [the wires](world.md#the-wires) it is then packed and leaves over the pole, and a small tag there says what it is and where it stands
until it comes back with its result. A session runs on your API key and **costs money**.

The agent never asks you anything. It decides, and says in the pull request what it chose. For work on your Claude subscription,
there are [tasks](task.md). You can have both, and several sessions can run beside one task.

## What runs it

`session-runner` hears your commands, and what the personas say, to know their words from yours. It prints a code in the hub's window, and starts the job when you repeat it. With
`confirm = false` it starts at once. Two sessions can run at the same time, see [several at once](#several-at-once). The commands are in [the list](../commands.md#commands).

## What it needs

[A persona](persona.md), [an API key](../claude.md), and [your GitHub repository](../github.md).

## Set it up

1. Set up [`[github]`](../github.md#set-it-up) and [the API key](../claude.md#set-the-key).
2. Add `[session]`, with at least one agent, `[session.agents.<name>]`. `pulse.example.toml` has a coder, and there are
   [two more](#more-agents) below.
3. Restart the hub and say what you want done, like "session for the coder, fix the typo in the README".

"Job for the coder, ..." does the same. If you name nobody, as in "new session, fix the typo", a small call on the key chooses by
the descriptions. If none fits, she asks who should do it, and "the coder" is enough for an answer. She repeats what she
understood when it is ready and when it starts, so you can still cancel it.

**Issues.** "Session for the coder, do issue 127" gives the agent the text of that issue, if you wrote it. See
[Do an issue](../github.md#do-an-issue).

**Agents.** `description` decides which jobs an agent gets, so write it like a job title with its limits.
`instructions` say how to work. `skills` are folders next to `pulse.toml` with a `SKILL.md` in them. To teach an
agent something new, write a folder like `skills/pulse-dev` and add it to the list.

### Several at once

You need not wait for one session to hand over the next. `at_once` says how many may run, and each has its own card. From three
cards on, each is only its name and one line, so that they fit. If there is no room, a session that you confirmed
waits, and she says so. It starts by itself when another ends, also after a restart. Up to 4 can wait.

Money makes one wait too. A session sets its whole `max_usd` aside until it ends, and beside others the next one starts only if all of
its own is left. With 5 of 10 dollars a day, two run together only while nothing else was spent. Lower `max_usd` or raise
`max_usd_per_day` to have more at once.

**To stop one**, say "cancel the session". If there are several and she cannot know which one you mean, she names them and stops none. Say
"cancel the coder's job", or "cancel the session about the readme" if one agent has two. "Cancel all sessions" stops them all, also those that wait. A
session that you are still talking about goes first, so "cancel the session" drops that one and leaves those that run.

They do not know of each other. If two pull requests change the same lines, GitHub shows a conflict, and a
[task](task.md) can resolve it.

### More agents

```toml
[session.agents.reviewer]
description = "Looks for bugs, risks and causes. Changes nothing and reports in an issue."
instructions = "Only report. Prove each problem before you write it down."
skills = ["skills/pulse-dev", "skills/pulse-review"]
opens = ["issue"]
max_usd = 3.0

[session.agents.writer]
description = "Writes and corrects documentation, the README and other text. Does not change code."
instructions = "Write short, plain sentences. Check every claim against the code."
model = "sonnet"
max_usd = 1.0
```

## Settings

Under `[session]`:

| Setting | Default | Does |
|---|---|---|
| `who` | `main` | Who tells you about sessions, like `["ene", "shintaro"]`. They take turns, and one session stays with one persona. See [who does what](persona.md#who-does-what) |
| `confirm` | `true` | `false` starts a session as soon as you ask for it, [without a code](#without-a-code) |
| `model` | `"opus"` | `"opus"`, `"sonnet"` or `"haiku"` |
| `effort` | the model's own | `"low"`, `"medium"`, `"high"`, `"xhigh"` or `"max"`. More costs more |
| `at_once` | `2` | How many sessions may run at the same time, from 1 to 4. The others wait |
| `max_usd` | `5.0` | The most for one session |
| `max_usd_per_day` | `10.0` | The most for all of them in any 24 hours |
| `on_stream` | `true` | `false` keeps the job and the result in the hub's window |
| `full_report` | `true` | `false` keeps the agent's report in the hub's window |
| `show_seconds` | `60` | The least time that the result stays on screen. A long report stays until it has been read |

Under each `[session.agents.<name>]`, where the name is one word in small letters:

| Setting | Default | Does |
|---|---|---|
| `description` | none, you must set it | Decides which jobs the agent gets |
| `instructions` | none | How it should work |
| `skills` | `[]` | Folders with a `SKILL.md`, or `pdf`, `docx`, `xlsx` and `pptx` |
| `opens` | `["pull_request", "issue"]` | What it may open on GitHub |
| `model`, `effort`, `max_usd` | those of `[session]` | The same, for this agent only |

### Without a code

With `confirm = false` you say "job for the coder, fix the typo in the README", and the coder starts. She says what she
understood, and the card shows it. If it is wrong, say "cancel the session". What was spent until then is spent.

An [idea of your personas](huddle.md#do-that-one) is different. It may come from chat, so it always waits for its code. The same
goes for words that the mic hears just after a persona said them, because your speakers may have said them and not you. If she asks
for a code for words of your own, confirm it or type the command.

Only you can start one, as before, and `max_usd` and `max_usd_per_day` still hold. With an open mic, anybody whom it hears can
start one, so think of a guest or a loud speaker in the room.

With "do issue 127" nobody reads the issue before the start. That is why only [an issue that is all yours](../github.md#do-an-issue)
is taken. She says its title, so cancel if it is the wrong one.

### Cost and privacy

**Cost.** Each session stops at `max_usd`, and all of them together at `max_usd_per_day` in any 24 hours. Both can end a little
over, by one request. A [limit for all that uses the key](../claude.md#limits) holds too. The hub's window prints what each one cost. A cheaper `model`, a lower `effort` and a lower `max_usd` can
be set for each agent.

**What viewers get.** The job, one sentence for the result, and the agent's whole report, which scrolls by on the card. Pulse
hides what looks like a key, a password, an email or network address, a phone number or a user's folder. It leaves out links and
every line with a phrase from `deny`. It goes by how things look, so it can miss one, and it cannot know that an ordinary word is
a secret. Add such words to `deny`. Set `full_report = false` to keep the report in the hub's window, or `on_stream = false` to
keep all of it there.

**What your personas know.** While a session runs, you can ask any of them how it is going. They know the job, the step it is on,
how long it has taken and what it has cost so far. Anybody in chat can ask too. After it ends they know the report, until another
session starts or ends, a restart or `!forget`.

The code and the full reports are printed in the hub's window, so keep that window off stream. The agent
runs in Anthropic's cloud and cannot see your PC.

## If it does not work

| What you see | What to do |
|---|---|
| Nothing starts when you say it | Say "session" and the agent's name, like "session coder, ...". Without a name, "session" is an ordinary word |
| She says that something is missing on GitHub | [Your GitHub repository](../github.md#if-it-does-not-work) says what to do |
| She says that she can't see how the session is going | It may go on all the same. The hub's window says why. She follows it again when it can be read, and `!cancel session` stops it |
| `The session failed` after an update of Pulse | An agent from before the update may have waited for an answer. Agents do not ask any more, so start it again |

## Why

[What holds for sessions and tasks](../github.md#why) is on the page about your repository.

- **"Session" alone is no command**, because it is an ordinary word on a stream. "Encargo" is seldom said by chance. "Session" may be misheard
  by two letters, but only when an agent's name follows.
- **A start without an answer** may have worked, so Pulse looks for the session by its title. If it finds none, the whole limit counts. The
  same goes for one that it cannot follow after a restart.
- **Agents are made once** in your account and used again. If a start is refused, Pulse looks whether one was deleted and makes it again.
- **The kind of step** on the card is one of a fixed list of words. Names of tools, commands and files come only from the report.
- **A day is the last 24 hours**, so no time zone is needed.
