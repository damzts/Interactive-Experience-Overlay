# Jobs

You type what you want done in your chat, and Claude does it on your GitHub repository while you stream. The result is a pull request or an issue. Claude is told never to merge.
A job on your API key is a **session**, and one on your Claude subscription is a **task**.

| | Session | Task |
|---|---|---|
| Table | `[session]` | `[task]` |
| Paid by | your API key, with a limit in dollars | your Claude subscription, with the limits of your plan |
| Where | a cloud computer that Pulse sets up | a routine that you make on claude.ai |
| At once | any number, as far as your budget goes | any number, as far as your plan goes |
| Pulse knows | each step, and the cost | only that it began, and what is on GitHub in the end |

## Set up GitHub

`[github]` names the repository. Sessions and tasks both use it.

1. Make a fine-grained token for your repository only, with **Contents**, **Pull requests** and **Issues** set to read and write.
2. Put it in `pulse.toml`:

   ```toml
   [github]
   github_token = "github_pat_..."
   repo = "https://github.com/you/your_repo"
   base = "main"
   ```

3. **Protect your main branches on GitHub**, with rules that you cannot bypass either. That an agent stays on its own branch is only an instruction. The token can push, and a task acts as you.
4. Close the hub and run `--check`. It says whether the token works, and whether `base` exists and is protected.

## Set up sessions

1. Set your API key under `[claude]`.
2. Add `[session]` and at least one agent.
3. Restart the hub and type `!session coder fix the typo in the README`.

## Set up tasks

Claude now calls a routine a **scheduled task**, also when it has no schedule.

1. Connect GitHub at [claude.ai/connect-github](https://claude.ai/connect-github), and
   [install the Claude GitHub App](https://github.com/apps/claude/installations/select_target) for your repository. Without the app, Claude cannot push.
2. Copy the prompt from the `pulse` folder: `Get-Content -Raw task-routine.md | Set-Clipboard`
3. At [claude.ai/code/routines](https://claude.ai/code/routines), click **New task**. Paste the prompt, pick the repository and the model, remove all connectors, and set the trigger to **API** without a
   schedule. What you do not see is under **Advanced settings**.
4. Generate the trigger's token, which is shown once. Put it in `pulse.toml` with the id from the trigger's address:

   ```toml
   [task]
   routine = "trig_..."
   routine_token = "..."
   ```

5. Restart the hub and type `!task fix one typo in the README`.

When `task-routine.md` changes, paste it into your routine again.

## Agents

An agent is a way to work, with a name, in a table `[agents.<name>]`. A persona talks, and an agent works. The example has a coder. Two more:

```toml
[agents.reviewer]
description = "Looks for bugs, risks and causes. Changes nothing and reports in an issue."
instructions = "Only report. Prove each problem before you write it down."
skills = ["skills/pulse-dev", "skills/pulse-review"]
opens = ["issue"]
max_usd = 3.0

[agents.writer]
description = "Writes and corrects documentation, the README and other text. Does not change code."
instructions = "Write short, plain sentences. Check every claim against the code."
model = "sonnet"
max_usd = 1.0
```

`instructions` say how to work. `skills` are folders with a `SKILL.md`. A session needs an agent. If you name none, Claude picks the one whose `description` fits, and if none does, she
says who there is. A task needs none, and `!task` without a name uses none.

## Ask for a job

```
!session [agent] [+name ...] <goal>
!task    [agent] [+name ...] <goal>
!round   [agent] [+name ...] <goal>
```

`+name` adds something to this one job. You list what there is under `[context]`: a text file, like notes on your style, or a skill.

```toml
[context]
style = "notes/style.md"
review = "skills/pulse-review"
```

`!task coder +style rewrite the welcome page` gives your coder that file too. What an agent always needs goes in its own `context`. The names come before the goal. With one that is not on the list, nothing starts.

**These files leave your PC.** Pulse reads them when the job starts. It refuses `pulse.toml`, everything in `cache`, and any file that has one of your keys in it. `--check` says what is missing or
refused.

## How a job goes

1. **You ask**, and it starts at once. Ask for as many as you like, and none waits for another. Two can still end in a conflict on GitHub.
2. **She repeats** what she understood. If that is wrong, type `!cancel`.
3. **It runs.** Claude decides by itself, and says in the pull request what it chose.
4. **She tells you the result**, also after a restart, and the report scrolls by on the card. From then on all personas know it, and chat can ask.

## When it is merged

You merge on GitHub, and some minutes later she says that it landed. This needs `[digest]`. A [rule](../rules/rules.md) can celebrate it, with `hear = "task.merged"` or `"session.merged"`.

## Do an issue

`!task do issue 127` gives Claude the title and text of that issue. You can add to it: `!task do issue 127 and also add a test`.

- **Only issues that are all yours count**: written by the account that owns the repository, and never edited by anybody else. An organization's issues never count. What you paste in counts as yours.
- Claude never gets the comments and can read no other issue. A very long issue is refused, not cut.
- It is read once, when you ask.

## More about sessions

**Money.** A session can end a little over its limit, by one request. If its pull request is open by then, she says so. Each session sets its whole `max_usd` aside until it ends. Both `max_usd_per_day`, under `[session]` and `[claude]`, must leave room for one more. If not, it starts when others end. To run more at once, raise both, or lower
`max_usd` for an agent.

**To stop one**, type `!cancel session`. If it could be several, she asks which one.

## More about tasks

**Another round.** `!round make it smaller` goes on with the pull request of the task that ended last. `!round #12 make it smaller` names one, which has to be from a task. Each round
knows only the pull request and what you say now, so name the agent again. A second round on the same pull request starts when the first is over.

**Your instructions.** `instructions` under `[task]` goes with every task, with an agent or without. A routine cannot reach your PC, so Pulse writes the agent, its skills and the context into the task itself. A
task that gets too long that way is refused, not cut. `opens` is only an instruction there, and only text files of a skill can go.

**Cost.** If a limit of your plan is reached, the task does not start. If you turned on **usage credits** for your plan, it goes on with those and costs money, and no limit in `pulse.toml` stops it.

**To stop one**, open the link in the hub's window. `!cancel task` only stops following it.

**How Pulse finds the result.** Each task has a random id, which Claude writes in what it opens. If nothing with that id appears for a long time, the task counts as failed. If something comes within a day after that, she still tells you.

## What viewers see

The job, a sentence for the result, and the report. Pulse hides what looks like a key, a password, an address, a phone number or a user's folder, and drops lines with a word from `deny`. It goes by how things look, so it can miss
one. Add your own secret words to `deny`.

`full_report = false` keeps the report off stream, and `on_stream = false` keeps all of it off. The hub's window shows everything, so keep that window off stream.

## If it does not work

| What you see | What to do |
|---|---|
| `needs a table [github]` | Add it, as above |
| "GitHub does not accept the token" | Make a new one. The old one may have expired |
| "GitHub can't find the repository" | Correct `repo`, or give the token access to it |
| "The base branch is not on GitHub" | Correct `base`, or push that branch |
| "Careful, GitHub does not protect the base branch" | Protect it. The job starts all the same |
| "I won't pass on issue 127" | It is not all yours. Say what you want in your own words |
| "I can't read issue 127" | The hub's window says why. The token needs **Issues** |
| `must be only the id` | Set `routine` to the `trig_...` part of the address |
| `firing the routine failed: 401` | Generate a new token and paste it |
| The task's page says `403`, or no GitHub access | Install the Claude GitHub App. If it is there, connect GitHub again |
| "Nothing has that plus name" | Correct it, or add it under `[context]` |
| "I can't start that" | The hub's window names the file, or says that the task is too long |
| "There is no open task" | No task opened a pull request yet, or those are merged or closed |
| Another round opens a second pull request | Your routine has an old prompt. Paste it again |
