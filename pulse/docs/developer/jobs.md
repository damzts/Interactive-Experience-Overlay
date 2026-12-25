# Jobs: sessions and tasks

You say what you want done, and Claude does it on your GitHub repository while you stream. The result is always a pull request or an issue. Nothing is
ever merged for you.

## Two ways to run a job

| | Session | Task |
|---|---|---|
| Runs on | your API key | your Claude subscription |
| Who works | agents that you describe in `pulse.toml` | one routine that you made on claude.ai |
| How many | several at once | one at a time |
| Pulse knows | each step, and the cost | only that it began, and what is on GitHub in the end |
| Limit | in dollars, set by you | the limits of your plan |

They are **two features and not one with a switch**. One feature that hid where a job runs made both harder. Your word chooses, "session" or "task", and
a job never moves from one to the other.

## The life of a job

```
 you ask ─▶ she repeats it ─▶ you say the code ─▶ it runs ─▶ pull request or issue ─▶ she tells the result
                               (or no code)        card on screen
```

- **The code** is shown only in the hub's window, where only you see it. So a voice on your speakers or a guest cannot start a job. You can turn
  codes off. Two things need one all the same: an idea of the personas, because it may come from chat, and words that the mic heard just after a persona
  said them.
- **Claude never asks you anything.** Nothing waits for you while you stream. It decides, and says in the pull request what it chose.
- **Stopping is easier than starting.** `!cancel` alone stops everything, because something that goes on by mistake is worse than one more start.
- **A failed look says nothing about the job.** If Pulse cannot reach GitHub or Claude, it goes on trying and tells you after a while. It never says
  "failed" because of that.

## Sessions

- **Each session sets its whole limit aside** until it ends. So several can only run together if there is money for all of them. The others wait and
  start by themselves.
- **A start without an answer may have worked.** Pulse looks for the session by its title. If it finds none, the whole limit counts as spent.
- **Agents are made once** in your account and used again.
- **Sessions do not know of each other.** If two change the same lines, GitHub shows a conflict, and a task can resolve it.
- **"Session" alone is no command**, because it is an ordinary word on a stream. It needs an agent's name or "new".

## Tasks

A routine is used because it is the way to start work on a subscription without a person at a terminal. Claude on your own PC would see your files.

Nothing tells Pulse how a task is going. So each task has a random id, and Claude writes it in what it opens. When something with that id is on
GitHub, the task is done. Only the first one counts, because others could copy the id later. If none appears for a long time, it counts as failed.

**More rounds** go on with the same pull request, for as long as it is open.

## GitHub

- **Issues are written by strangers**, so Claude may read none by itself. If you say "do issue 127", Pulse reads it and passes on the text, but only if
  you wrote it and nobody else ever edited it. What GitHub does not tell counts as no.
- **An issue is read once, before the code.** So the hub's window shows exactly what Claude gets, and a later edit changes nothing.
- **A long issue is refused and not cut**, because the missing part could say what must not be done.
- **Only GitHub's own rules protect your main branch.** That Claude never merges is an instruction, and the token could do more. If the branch is not
  protected, Pulse warns and goes on, because not every plan has protection for private repositories.

## What viewers get to see

The job, one sentence for the result, and the report. Before that, Pulse hides what looks like a key, an address, a phone number or a user's folder, and drops
lines with forbidden words. It goes by patterns and hides when in doubt. A model could judge better, but it would be one more paid call that can also be
wrong. The step on the card is one of a fixed list of words, so no name of a file or a command gets on screen that way.
