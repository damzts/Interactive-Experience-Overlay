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
| `looking on GitHub failed` | Check that `github_token` has not expired and is for this repository |
