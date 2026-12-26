# When something breaks

A stream goes on for hours, and nobody watches the program. So every part must be able to fail alone.

| What happens | What the hub does |
|---|---|
| A node crashes or hangs | Starts a new one, after a wait that grows |
| A node cannot start when the hub starts | Stops and says why. You are still there to fix it |
| A page falls behind | Gives it a fresh copy of what is true |
| A program of yours ends | Starts it again like a node, if its pass has a `run`. What it put on screen goes, unless its pass has `keeps` |
| Another program falls behind | Closes its connection. It joins again and is told that it missed something |
| A node says too much | Slows down that one, never the listeners |
| A connection drops for a moment | Repeats what was missed, but never sound. If it cannot repeat all of it, it says so |
| Twitch, a voice or another service is away | Reports it once when it stops and once when it is back |

## The thinking behind it

**Be strict at the start and forgiving later.** A mistake in the settings stops the start, because you are there to read it. An hour later, the same strictness would end your stream.

**A new node starts fresh.** It hears only what comes from then on, because an old signal may be what broke it.

**Late is worse than never.** Lines, clips and effects that come too late are dropped. A joke about something that happened a minute ago is not a joke.

**Do not guess.** If Pulse cannot reach GitHub, it does not say that the job failed. If a file with the money that was spent is damaged, it counts as all spent.

**Say it once.** A connection that is away for an hour is one line in the log, not a thousand.

**Nothing stays stuck on screen.** What waits for another part has a time limit.

After a restart the hub knows nothing of the stream before. What must survive is in files.
