# Commands

A command asks a part of Pulse to do something. You type it in your chat, and a rule can use most of them too. Only you can command. What you say into the mic is talk for a persona, and never a command.

| Type | What happens |
|---|---|
| `!talk <text>` | A persona answers |
| `!say <text>` | A persona says it |
| `!shush` | Whoever is talking stops |
| `!clear` | Wipes the chat lines |
| `!read` | Reads a recent message |
| `!idle` | A persona says a line of the phrasebook |
| `!hint` | Shows viewers one thing that they can do |
| `!now <text>` | They know what is on, and a component such as `deck-now` shows it. `!now` alone clears it |
| `!theme <name>` | Changes the look until the hub restarts |
| `!vote`, `!vote weather`, `!vote theme` | Lets chat decide |
| `!effect <name>` | Brings an effect |
| `!digest` | A persona recaps chat, and notes what is worth remembering |
| `!remember <text>` | They keep it for all later streams |
| `!forget <day>` | They forget that day, for good |
| `!forget` | They forget all earlier streams, for good |
| `!tidy` | Tidies up their notes of today |
| `!session <agent> <goal>` | Starts a job on your API key |
| `!session <goal>` | The same, and Claude picks the agent |
| `!task <goal>`, `!task <agent> <goal>` | Starts a job on your subscription |
| `!task +<name> <goal>` | Adds a text or skill from `[context]`. Also after an agent, and for `!session` and `!round` |
| `!round <goal>` | Starts another round on the pull request of the task that ended last. `!round #12 <goal>` names another one |
| `!cancel` | Stops all sessions, and stops following all tasks |
| `!cancel session` | Stops it. If several run, she asks which one, and `!cancel session about the readme` tells her |
| `!cancel <agent>` | Stops what that agent does |
| `!cancel all sessions` | Stops every session |
| `!cancel task` | Stops following it, in the same way |

- **To pick who answers**, begin with the name: `!talk Shintaro, how are you?`. `!talk Ene and Shintaro, how are you?` asks both at once.
- **A command whose feature is off** does nothing. Without a persona in `pulse.toml`, none of them does, because Pulse then does not listen for yours.
- **Your own programs can command too.** `!digest` is the topic `do.digest`, so a pass with it in `say` may ask for a recap. One that hears `do.lamp` gets your `!lamp`. Jobs, `!cancel` and `!forget` are only for you.
- **From another account**, put its Twitch user id, a number, in `user_id` under `[host]`.

**Viewers** have three things: a persona's name to get an answer, `!1` or `!2` in a vote, and `!effect <name>` for the effects that you open to them.
