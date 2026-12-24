# Tasks

`[task]` hands a job on your GitHub repository to Claude on your Claude subscription (Pro, Max, Ultra, Team or Enterprise). You
say what you want done. A persona says when it starts and what came of it, and a card at the top right shows the job.
With [the wires](world.md#the-wires) a small tag on the pole says that it is under way, until it comes back with its result.

Claude never asks you anything. It decides, and says in the pull request what it chose. For jobs on your API key, by your own
agents, there are [sessions](session.md). You can have both. One task runs at a time, beside any sessions.

## What runs it

`task-runner` hears your commands, and what the personas say, to know their words from yours. It prints a code in the hub's window. When you repeat it, it fires a routine that you made
once on claude.ai, and then looks on GitHub for what came of it. With `confirm = false` it starts at once. One task runs at a time.
If it opened a pull request, you can ask for [more rounds](#more-rounds) on it.
The commands are in [the list](../commands.md#commands).

## What it needs

[A persona](persona.md), [your GitHub repository](../github.md), and a routine on claude.ai. It needs no API key.

## Set it up

You do this once. Claude now calls a routine a **scheduled task**, also when it has no schedule.

1. Set up [`[github]`](../github.md#set-it-up). Pulse looks on GitHub for the result, so it needs `github_token`.
2. Connect GitHub to Claude at [claude.ai/connect-github](https://claude.ai/connect-github). Then
   [install the Claude GitHub App](https://github.com/apps/claude/installations/select_target) on the account that has the
   repository: choose **Only select repositories** and add it. Without this Claude can read a public repository, but not push
   to it.
3. Copy the routine's prompt. In PowerShell, from the `pulse` folder: `Get-Content -Raw task-routine.md | Set-Clipboard`
   Each time that this file changes, paste it into your routine again. The id and the token stay the same.
4. At [claude.ai/code/routines](https://claude.ai/code/routines), click **New task** and fill it in. What you do not see is
   under **Advanced settings**:
   - **Prompt:** paste it, all of it.
   - **Repository:** the one in `repo`.
   - **Model:** the one that all your tasks will use.
   - **Connectors:** remove them all. Tasks need none.
   - **Trigger:** API, and no schedule.
5. Generate the trigger's token. It is shown only once. Put it in `pulse.toml` with the id from the trigger's address:

   ```toml
   [task]
   routine = "trig_..."
   routine_token = "..."
   ```

6. Close the hub, run `cargo run --release -p pulse-hub -- --check`, and look for `[task] routine`. It cannot tell whether
   the token is accepted.
7. Start the hub and try something small, like "new task, fix one typo in the README".

"New task, do issue 127" gives Claude the text of that issue, if you wrote it. See [Do an issue](../github.md#do-an-issue).

### More rounds

Say "on the task, make it smaller", or type `!round make it smaller`. Claude goes on with the pull request that your newest
task opened: it adds commits to the same branch, and changes the title and the text. You can do this as often as you like, until
that pull request is merged or closed. Then ask for a new task.

Each round is a run of its own on your plan, so it needs its code like a task does, and it knows only what is in the pull
request and what you say now. "On the task" always means the newest one. Once a new task runs, change an older pull request by
hand. A task that opened an issue has no more rounds.

A task made from an [idea of your personas](huddle.md#do-that-one) always waits for its code, also with `confirm = false`.

## Settings

| Setting | Default | Does |
|---|---|---|
| `routine`, `routine_token` | none, you must set them | [The routine](#set-it-up) that does your tasks |
| `instructions` | none | How Claude should work. It goes with every task |
| `who` | `main` | Who tells you about tasks, like `["ene", "shintaro"]`. They take turns, and one task stays with one persona. See [who does what](persona.md#who-does-what) |
| `confirm` | `true` | `false` starts a task as soon as you ask for it, without a code. Then anybody whom an open mic hears can start one |
| `on_stream` | `true` | `false` keeps the job and the result in the hub's window |
| `full_report` | `true` | `false` keeps the text of the pull request or issue in the hub's window |
| `show_seconds` | `60` | The least time that the result stays on screen. A long text stays until it has been read |

A task has no agents. Whatever you say goes to Claude word for word, so `instructions` can hold the roles that you want:

```toml
[task]
instructions = """
Read the skill folder pulse/skills/pulse-dev first. Make the smallest change that does the job, with tests.
If I ask for a review, change nothing and open an issue with what you proved.
"""
```

Skills are read from the repository, so a folder that is only on your PC does nothing.

### Limits, cost and privacy

**Limits.** A task uses those of your plan. If one is reached, the task does not start. It never moves to your API key. But if you
turned on **usage credits** for your plan, it goes on with those and **costs money**, and no limit in `pulse.toml` stops it.

**To stop one**, open its page. The hub's window prints the link. `!cancel task` only stops following it.

**On GitHub** a task acts as you, not by `github_token`. That it opens only a pull request or an issue and never merges is only
an instruction, so [protect your main branches](../github.md#set-it-up).

**What viewers get.** The job, the title of what was opened, and its text, which scrolls by on the card. Pulse hides what looks
like a secret, as [with sessions](session.md#cost-and-privacy).

**What your personas know.** You can ask any of them about a task: what it is, how long it has taken, and what came of it. Nobody
can tell what it is doing at the moment or what it uses.

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `must be only the id` | Set `routine` to the `trig_...` part of the address, not all of it |
| She says that something is missing on GitHub | [Your GitHub repository](../github.md#if-it-does-not-work) says what to do |
| `firing the routine failed: 401` | The token is wrong. Generate a new one and paste it again |
| She says that she can't see how the task is going | It may go on all the same. The hub's window says why. She follows it again when GitHub can be read |
| The task's page on claude.ai says `403`, or that Claude has no GitHub access | Install the Claude GitHub App, as in [step 2](#set-it-up). If it is there, connect GitHub again |
| "There is no open task" | Your newest task opened no pull request, or it is merged or closed. Ask for a new task |
| Another round opens a second pull request | Your routine has an old prompt. [Paste it again](#set-it-up), as in step 3 |
| A persona says that the task failed after two hours | Nothing with the task's id was opened. Open the link in the hub's window to see why |

## Why

[What holds for sessions and tasks](../github.md#why) is on the page about your repository.

- **A routine**, because `claude --cloud` starts only from a terminal with a person at it. Claude on your own PC would see your files.
- **No agents.** A routine has one prompt and one model, so an agent would only be more words. `instructions` can say the same.
- **Two hours**, because nothing tells Pulse that a task failed. It is done when something with its id is on GitHub.
- **Only the first with that id counts.** Nobody but Claude knows the id before, and others may repeat it later.
