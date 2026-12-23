# Errands

`[errand]` hands a job on your GitHub repository to one of your own Claude agents, which works in Anthropic's cloud. You say what
you want done. A persona tells you who takes it, asks you what the agent asks, and says the result. A card at the top right
shows where it stands. With a key it **costs money**.

## What runs it

`errand-runner` hears only your commands. It prints a code in the hub's window, and starts the job when you repeat it. With
`confirm = false` it starts at once. One job runs at a time. The commands are in [the list](../commands.md#commands).

## What it needs

[A persona](persona.md), a GitHub token, and either [an API key](../claude.md) or a routine on your Claude subscription.

## Set it up

1. On GitHub, make a fine-grained token for your repository only, with **Contents**, **Pull requests** and
   **Issues** set to read and write. Put it in `pulse.toml` under `[errand]` with `repo` and `base`.
2. Protect your main branches on GitHub. The token can push, and only the agent's instructions keep it
   on its own `errand/...` branch.
3. Give it at least one agent, `[errand.agents.<name>]`. `pulse.example.toml` has a coder, a reviewer and a writer.
4. Choose [what errands run on](#key-or-subscription).
5. Restart the hub and say what you want done, like "job for the coder, fix the typo in the README".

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
your plan's limit is reached the errand does not start, and it never moves to the key by itself. But if you turned on **usage
credits** for your plan, it goes on with those and **costs money**, and no limit in `pulse.toml` stops it. Recaps, answers and
banter always need the key.

### Set up the subscription

You do this once. It makes a routine on claude.ai, which Pulse fires for each errand. Claude now calls a routine a
**scheduled task**, also when it has no schedule.

1. Do steps 1 to 3 of [the setup](#set-it-up) first. Pulse looks on GitHub for the result, so it still needs `github_token`.
2. Connect GitHub to Claude at [claude.ai/connect-github](https://claude.ai/connect-github).
3. Copy the routine's prompt. In PowerShell, from the `pulse` folder: `Get-Content -Raw errand-routine.md | Set-Clipboard`
4. At [claude.ai/code/routines](https://claude.ai/code/routines), click **New task** and fill it in. What you do not see is
   under **Advanced settings**:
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

## Settings

Under `[errand]`:

| Setting | Default | Does |
|---|---|---|
| `github_token` | none | A token for this repository only. Without it the hub runs, and `!errand` says what is missing |
| `who` | `main` | Who tells you about errands, like `["ene", "shintaro"]`. They take turns, and one errand stays with one persona. See [who does what](persona.md#who-does-what) |
| `repo` | none, you must set it | Like `"https://github.com/you/your_repo"` |
| `base` | none, you must set it | The branch that agents start from and open pull requests into |
| `routine`, `routine_token` | none | [The routine](#set-up-the-subscription) that does errands on your subscription |
| `runs_on` | `"subscription"` with a routine, or else `"key"` | What errands run on |
| `confirm` | `true` | `false` starts an errand as soon as you ask for it, [without a code](#without-a-code) |
| `model` | `"opus"` | `"opus"`, `"sonnet"` or `"haiku"`. Only for a key |
| `effort` | the model's own | `"low"`, `"medium"`, `"high"`, `"xhigh"` or `"max"`. More costs more. Only for a key |
| `max_usd` | `5.0` | The most for one errand. Only for a key |
| `max_usd_per_day` | `10.0` | The most for all of them in any 24 hours. Only for a key |
| `on_stream` | `true` | `false` keeps the job, the questions and the result in the hub's window |
| `full_report` | `true` | `false` keeps the agent's report in the hub's window |
| `show_seconds` | `60` | The least time that the result stays on screen. A long report stays until it has been read |

Under each `[errand.agents.<name>]`, where the name is one word in small letters:

| Setting | Default | Does |
|---|---|---|
| `description` | none, you must set it | Decides which jobs the agent gets |
| `instructions` | none | How it should work |
| `skills` | `[]` | Folders with a `SKILL.md`, or `pdf`, `docx`, `xlsx` and `pptx` |
| `opens` | `["pull_request", "issue"]` | What it may open on GitHub |
| `runs_on`, `model`, `effort`, `max_usd` | those of `[errand]` | The same, for this agent only |

### Without a code

With `confirm = false` you say "job for the coder, fix the typo in the README", and the coder starts. The card shows what was
understood. If it is wrong, say "cancel the job". What was spent until then is spent.

Only you can start one, as before, and `max_usd` and `max_usd_per_day` still hold. On your subscription there is no such limit.
With an open mic, anybody whom it hears can start one, so think of a guest or a loud speaker in the room.

### Cost and privacy

**Cost with a key.** Each errand stops at `max_usd`, and all of them together at `max_usd_per_day` in any 24 hours. Both can
end a little over, by one request. The hub's window prints what each one cost. A cheaper `model`, a lower `effort`
and a lower `max_usd` can be set for each agent.

**What viewers get.** The job, one sentence for each question, one for the result, and the agent's whole report, which
scrolls by on the card. Pulse hides what looks like a key, a password, an email or network address, a phone number or a
user's folder. It leaves out links and every line with a phrase from `deny`. It goes by how things look, so it can miss
one, and it cannot know that an ordinary word is a secret. Add such words to `deny`. Set `full_report = false` to keep the
report in the hub's window, or `on_stream = false` to keep all of it there.

**What your personas know.** While an errand runs, you can ask any of them how it is going. They know the job, the step it is
on, how long it has taken and, with a key, what it has cost so far. Anybody in chat can ask too. On a subscription nobody can
tell the step or the cost. After it ends they know the report, until the next errand, a restart or `!forget`.

The code and the full reports are printed in the hub's window, so keep that window off stream. The agent
runs in Anthropic's cloud and cannot see your PC.

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `must be only the id` | Set `routine` to the `trig_...` part of the address, not all of it |
| She talks about somebody called Aaron | Recognizers often write "Aaron" for "errand". Say "job for the coder, ..." |
| `firing the routine failed: 401` | The token is wrong. Generate a new one and paste it again |
| She says that she can't see how the errand is going | It may go on all the same. The hub's window says why. She follows it again when it can be read, and `!cancel` lets go of it |
| `looking on GitHub failed` | Check that `github_token` has not expired and is for this repository |
| A persona says that the errand failed after two hours | Nothing with the errand's id was opened. Open the link in the hub's window to see why |
