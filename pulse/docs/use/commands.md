# Commands

Type a command in your chat, or say it. With an open mic, start with a name: "Ene, clear chat". Only you can command.

| Type | Say | In Spanish | What happens |
|---|---|---|---|
| `!talk <text>` | anything else | anything else | A persona answers |
| `!say <text>` | "say ..." | "di ..." | A persona says it |
| `!shush` | "shush" | "cállate", "silencio", "deja de hablar" | Whoever is talking stops |
| `!clear` | "clear chat" | "limpia el chat" | Wipes the chat lines |
| `!read` | "read chat" | "lee el chat" | Reads a recent message |
| `!now <text>` | "now playing ..." | "ahora jugando a ..." | They know what is on, and `[components.now-card]` shows it. `!now` alone clears it |
| `!theme <name>` | "theme amber terminal" | "tema amber terminal" | Changes the look until the hub restarts |
| `!vote`, `!vote weather`, `!vote theme` | "start a vote", "vote on the theme" | "empieza una votación", "voten el tema" | Lets chat decide |
| `!effect <name>` | "make it rain" | "que llueva" | Brings an effect. Each has its own words |
| `!digest` | "chat recap" | "resumen del chat" | Recaps chat |
| `!remember <text>` | "remember that ..." | "recuerda que ..." | They keep it for all later streams |
| `!forget <day>` | "forget yesterday", "forget last Tuesday" | "olvida lo de ayer", "olvida el martes" | They forget that day, for good |
| `!forget` | "forget everything" | "olvida todo" | They forget all earlier streams, for good |
| `!tidy` | "tidy up your notes" | "ordena tus notas" | Tidies up their notes of today |
| `!huddle`, `!huddle <topic>` | "what do you all think", "what do you all think about ..." | "qué opinan", "qué opinan de ..." | They put their heads together |
| `!idea`, `!idea <agent>` | "do that one", "give that one to the coder" | "haz esa", "dale esa al coder" | Prepares their newest idea as a session |
| `!session <agent> <goal>` | "session coder, ...", "job for the coder, ..." | "sesión para el coder, ...", "encargo para el coder, ..." | Prepares a job on your API key |
| `!session <goal>` | "new session, ..." | "nueva sesión, ...", "encargo, ..." | The same, and Claude picks the agent |
| `!session <agent>` | "the coder" | "el coder" | Answers "Who should do it?" |
| `!task <goal>` | "new task, ..." | "nueva tarea, ..." | Prepares a job on your subscription |
| `!round <goal>` | "on the task, make it smaller" | "en la tarea, hazla más pequeña" | Prepares another round on the pull request of your newest task |
| `!confirm <code>` | "confirm 1 2 3 4" | "confirma 1 2 3 4" | Starts the job with this code, which the hub's window shows |
| `!cancel` | | | Stops all sessions, and stops following the task |
| `!cancel session` | "cancel the session" | "cancela la sesión" | Stops it. If several run, she asks which one |
| `!cancel <agent>` | "cancel the coder's job", "cancel the session about the readme" | "cancela la sesión del coder", "cancela la sesión sobre el readme" | Stops that session |
| `!cancel all sessions` | "cancel all sessions" | "cancela todas las sesiones" | Stops every session |
| `!cancel task` | "cancel the task" | "cancela la tarea" | Stops following it |

- **To pick who does it**, say the name: "Shintaro, read chat". When you type, only `!talk` takes a name: `!talk Shintaro, how are you?`.
- **Say only the command.** "Shush" is a command. "Shush, that was loud" is talk, and gets an answer.
- **A command whose feature is off** does nothing.
- **From another account**, put its Twitch user id, a number, in `user_id` under `[host]`.

**Viewers** have three things: a persona's name to get an answer, `!1` or `!2` in a vote, and `!effect <name>` for the effects that you open to them.
