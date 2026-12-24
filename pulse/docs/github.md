# Your GitHub repository

`[github]` in `pulse.toml` names the repository that [sessions](features/session.md) and [tasks](features/task.md) work on. The
table turns nothing on by itself.

## Set it up

1. On GitHub, make a fine-grained token for your repository only, with **Contents**, **Pull requests** and **Issues** set to
   read and write.
2. Put it in `pulse.toml`:

   ```toml
   [github]
   github_token = "github_pat_..."
   repo = "https://github.com/you/your_repo"
   base = "main"
   ```

3. Protect your main branches on GitHub, with rules that you cannot bypass either. Only the instructions of an agent keep it on
   its own branch: the token can push, and a task acts on GitHub as you.
4. Close the hub and run `cargo run --release -p pulse-hub -- --check`. The line `[github]` says whether the token is accepted, and
   whether `base` exists and is protected. It cannot tell whether you may bypass the rules, or whether the token may write.
5. Start the hub again. It looks for the same things before the first session and the first task, and she says what is missing.

## Do an issue

Say "session for the coder, do issue 127" or "new task, do issue 127", and Claude gets the title and the text of that issue. You can
add to it, as in "do issue 127 and also add a test". She says the title, so you hear whether she understood the number. The hub's
window prints the text that Claude gets.

- **Only your own issues count.** The account that owns the repository must have written it. If anybody else ever edited or renamed
  it, she refuses. Then say what you want in your own words, or put it in a new issue. If an organization owns the repository, no
  issue counts.
- What you paste into your issue counts as yours. So do issues that your own sessions and tasks opened, because they act as you.
- Claude never gets comments, and it cannot read any other issue. Pulse takes one issue at a time, of at most 16,000 characters.
- Viewers see and hear the number and the title, not the text. The pull request says `Closes #127` if it does all of it.

## Settings

| Setting | Default | Does |
|---|---|---|
| `github_token` | none | A token for this repository only. Without it the hub runs, and `!session` and `!task` say what is missing |
| `repo` | none, you must set it | Like `"https://github.com/you/your_repo"` |
| `base` | none, you must set it | The branch that work starts from, and that pull requests go into |

## If it does not work

| What you see | What to do |
|---|---|
| The hub does not start, `needs a table [github]` | Add the table as above |
| "GitHub does not accept the token" | Make a new one, as above. The old one may have expired |
| "GitHub can't find the repository" | Correct `repo`, or give the token access to that repository |
| "The base branch is not on GitHub" | Correct `base`, or push that branch |
| "Careful, GitHub does not protect the base branch" | [Protect it](#set-it-up). The job starts all the same |
| "I won't pass on issue 127" | It is not all yours. See [Do an issue](#do-an-issue) |
| "I can't read issue 127" | The hub's window says why. The token needs **Issues**, as [above](#set-it-up) |
| `looking on GitHub failed` | Check that `github_token` has not expired and is for this repository |

## Why

This holds for sessions and tasks alike.

- **Two features and not one.** One feature that hid where it ran made both harder. Your word chooses, and neither moves to the other.
- **Claude never asks**, so nothing waits for you while you stream. Only what it opened needs you.
- **The code.** It is printed where only you see it. An idea may come from chat, so a job made from one always needs its code. A code for one
  is no wrong try for the other.
- **`!cancel` alone stops all sessions and the task**, because something that goes on by mistake is worse than one more start.
- **Issues are strangers' text**, so Claude may read none. GitHub's ids decide whose an issue is. What GitHub does not tell counts as no.
  An issue that a helper edited stays refused, also after you edited it, because their words may still be in it.
- **A long issue is refused and not cut.** The part that is missing could say what must not be done.
- **The issue is read once**, before the code. So the hub's window shows exactly what Claude gets, and a later edit changes nothing.
- **An unprotected `base` only warns**, because not every plan has protection for private repositories. Classic protection counts, and
  so does a ruleset that asks for a pull request or restricts updates.
- **What viewers get goes through `private.rs`**, which hides by pattern. A model could judge better, but it would be one more paid call that
  can also be wrong. When in doubt it hides.
- **A failed look says nothing about the job**, so it never ends one. After six in a row a persona says that they cannot follow it.
