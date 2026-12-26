# Commands

Type a command in your chat. Only you can command. What you say into the mic is talk for a persona, and never a command.

| Type | What happens |
|---|---|
| `!talk <text>` | A persona answers |
| `!say <text>` | A persona says it |
| `!shush` | Whoever is talking stops |
| `!clear` | Wipes the chat lines |
| `!read` | Reads a recent message |
| `!now <text>` | They know what is on, and `[components.now-card]` shows it. `!now` alone clears it |
| `!theme <name>` | Changes the look until the hub restarts |
| `!vote`, `!vote weather`, `!vote theme` | Lets chat decide |
| `!effect <name>` | Brings an effect |
| `!digest` | Recaps chat |
| `!remember <text>` | They keep it for all later streams |
| `!forget <day>` | They forget that day, for good |
| `!forget` | They forget all earlier streams, for good |
| `!tidy` | Tidies up their notes of today |
| `!huddle`, `!huddle <topic>` | They put their heads together |
| `!idea`, `!idea <agent>` | Prepares their newest idea as a session |
| `!session <agent> <goal>` | Prepares a job on your API key |
| `!session <goal>` | The same, and Claude picks the agent |
| `!session <agent>` | Answers "Who should do it?" |
| `!task <goal>` | Prepares a job on your subscription |
| `!round <goal>` | Prepares another round on the pull request of your newest task |
| `!confirm <code>` | Starts the job with this code, which the hub's window shows |
| `!cancel` | Stops all sessions, and stops following the task |
| `!cancel session` | Stops it. If several run, she asks which one |
| `!cancel <agent>` | Stops that session |
| `!cancel all sessions` | Stops every session |
| `!cancel task` | Stops following it |

- **To pick who answers**, begin with the name: `!talk Shintaro, how are you?`.
- **A command whose feature is off** does nothing.
- **From another account**, put its Twitch user id, a number, in `user_id` under `[host]`.

**Viewers** have three things: a persona's name to get an answer, `!1` or `!2` in a vote, and `!effect <name>` for the effects that you open to them.
