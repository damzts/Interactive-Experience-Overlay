# Jobs: sessions and tasks

You say what you want done, and Claude does it on your GitHub repository while you stream. The result is a pull request or an issue. Claude is told never to merge.

| | Session | Task |
|---|---|---|
| Table | `[session]` | `[task]` |
| Paid by | your API key, with a limit in dollars | your Claude subscription, with the limits of your plan |
| Who works | agents that you describe | a routine that you make on claude.ai |
| At once | several | one |
| Pulse knows | each step, and the cost | only that it began, and what is on GitHub in the end |

You can have both.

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
2. Add `[session]` and at least one agent. The example has a coder. Two more:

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

3. Restart the hub and say "session for the coder, fix the typo in the README".

`description` decides which jobs an agent gets if you name none. `instructions` say how to work. `skills` are folders with a `SKILL.md`.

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

5. Restart the hub and say "new task, fix one typo in the README".

When `task-routine.md` changes, paste it into your routine again.

## How a job goes

1. **You ask.** She repeats what she understood.
2. **You confirm** the code that the hub's window shows. Only you see that window, so a voice on your speakers or a guest cannot start a job.
3. **It runs.** Claude asks you nothing. It decides, and says in the pull request what it chose.
4. **She tells you the result**, and the report scrolls by on the card.

With `confirm = false` a job starts at once. Two things need a code all the same: an idea of your personas, and words that the mic heard just after a persona spoke. With an open mic, a guest could then start one
too.

If Pulse cannot see how a job is going, she says so and goes on looking. It may be fine.

## Do an issue

"Do issue 127" gives Claude the title and text of that issue. You can add to it: "do issue 127 and also add a test".

- **Only issues that are all yours count**: written by the account that owns the repository, and never edited by anybody else. An organization's issues never count. What you paste in counts as yours.
- Claude never gets the comments and can read no other issue. A very long issue is refused, not cut.
- It is read once, before the code. The hub's window shows exactly what Claude gets.

## More about sessions

**Several at once.** `at_once` says how many may run. The others wait and start by themselves. Money can make one wait too, because each session sets its whole `max_usd` aside until it ends. They do not know of each
other, so two can end in a conflict on GitHub.

**To stop one**, say "cancel the session". If she cannot know which one, she names them and stops none. What was spent is spent.

**Cost.** A session can end a little over its limit, by one request.

**What your personas know.** You and anybody in chat can ask how it is going. They know the job, the step, the time and the cost.

## More about tasks

**Another round.** "On the task, make it smaller" goes on with the pull request of your newest task, until it is merged or closed. Each round knows only what is in the pull request and what you say now.

**Your instructions.** `instructions` goes with every task. Skills are read from the repository, so a folder that is only on your PC does nothing.

**Cost.** If a limit of your plan is reached, the task does not start. If you turned on **usage credits** for your plan, it goes on with those and costs money, and no limit in `pulse.toml` stops it.

**To stop one**, open the link in the hub's window. `!cancel task` only stops following it.

**How Pulse finds the result.** Each task has a random id, which Claude writes in what it opens. If nothing with that id appears for a long time, the task counts as failed.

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
| Nothing starts when you say it | Say "session" with an agent's name, or "new session". Alone it is an ordinary word |
| `must be only the id` | Set `routine` to the `trig_...` part of the address |
| `firing the routine failed: 401` | Generate a new token and paste it |
| The task's page says `403`, or no GitHub access | Install the Claude GitHub App. If it is there, connect GitHub again |
| "There is no open task" | Your newest task opened no pull request, or it is merged or closed |
| Another round opens a second pull request | Your routine has an old prompt. Paste it again |
