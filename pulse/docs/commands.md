# What you can tell them

Type a command in your chat, or say it without the `!`. With an open mic, start with a name: "Ene, clear chat".

## Who can command

Only you. Pulse knows you by the broadcaster badge of your own channel. To command from another account, set its number:

| Setting | Default | Does |
|---|---|---|
| `user_id` under `[host]` | none | The Twitch user id, a number, of the account that may also command |

Commands need [a persona](features/persona.md). Saying them needs [`[mic]`](features/mic.md). A command whose feature is off
does nothing.

## Commands

| Type | Say | In Spanish | Effect | Needs |
|---|---|---|---|---|
| `!say <text>` | "say ..." | "di ..." | A persona says it | |
| `!shush` | "shush" | "cállate", "silencio", "deja de hablar" | Whoever is talking stops | |
| `!clear` | "clear chat" | "limpia el chat" | Wipes the chat lines | [`[chat]`](features/chat.md) |
| `!read` | "read chat" | "lee el chat" | Reads a recent message | [`[reader]`](features/reader.md) |
| `!theme <name>` | "theme amber terminal" | "tema amber terminal" | Changes [how the overlay looks](overlay.md#change-the-look) | |
| `!vote`, `!vote weather`, `!vote theme` | "start a vote", "vote on the theme" | "empieza una votación", "voten el tema" | Lets chat decide | [`[vote]`](features/vote.md) |
| `!effect <name>` | "make it rain" | "que llueva" | Brings [an effect](features/world.md#effects). Each has its own words | nothing |
| `!digest` | "chat recap" | "resumen del chat" | Recaps chat | [`[digest]`](features/digest.md) |
| `!forget` | "forget everything" | "olvida todo" | They forget all earlier streams, for good | [`[digest]`](features/digest.md) |
| `!forget <day>` | "forget yesterday", "forget last Tuesday" | "olvida lo de ayer", "olvida el martes" | They forget that one day, for good | `[digest]` |
| `!remember <text>` | "remember that ..." | "recuerda que ..." | They keep it for all later streams | `[digest]` |
| `!tidy` | "tidy up your notes" | "ordena tus notas" | [Tidies up their notes of today](features/digest.md#what-they-remember), which goes on after it | `[digest]` |
| `!talk <text>` | anything else | anything else | A persona answers | [`[responder]`](features/responder.md) |
| `!huddle`, `!huddle <topic>` | "what do you all think", "what do you all think about ..." | "qué opinan", "qué opinan de ..." | They put their heads together | [`[huddle]`](features/huddle.md) |
| `!now <text>` | "now playing ..." | "ahora jugando a ..." | They know what is on, and use it in replies and recaps. `!now` alone, or "now playing nothing", clears it | |
| `!session <agent> <goal>` | "session coder, ...", "session for the coder, ...", "job for the coder, ..." | "sesión para el coder, ...", "encargo para el coder, ..." | Prepares a job for that agent, on your API key, and prints a code. With `confirm = false` it starts at once | [`[session]`](features/session.md) |
| `!session <goal>` | "new session, ..." | "nueva sesión, ...", "encargo, ..." | The same, and Claude picks the agent | `[session]` |
| `!idea`, `!idea <agent>` | "do that one", "give that one to the coder" | "haz esa", "dale esa al coder" | Prepares their newest [idea](features/huddle.md#do-that-one) of today as a session. It always needs its code | `[huddle]` and `[session]` |
| `!task <goal>` | "new task, ..." | "nueva tarea, ..." | Prepares a job on your Claude subscription, and prints a code. With `confirm = false` it starts at once | [`[task]`](features/task.md) |
| `!round <goal>` | "on the task, make it smaller" | "en la tarea, hazla más pequeña" | Prepares [another round](features/task.md#more-rounds) on the pull request of your newest task | `[task]` |
| `!confirm <code>` | "confirm 1 2 3 4" | "confirma 1 2 3 4" | Starts the one with this code | `[session]` or `[task]` |
| `!session <agent>` | "the coder" | "el coder" | Answers "Who should do it?" | `[session]` |
| `!cancel session` | "cancel the session", "cancel the job" | "cancela la sesión", "cancela el encargo" | Stops it. If several run, she asks [which one](features/session.md#several-at-once) | `[session]` |
| `!cancel <agent>` | "cancel the coder's job", "cancel the session about the readme" | "cancela la sesión del coder", "cancela la sesión sobre el readme" | Stops that session | `[session]` |
| `!cancel all sessions` | "cancel all sessions" | "cancela todas las sesiones" | Stops every session | `[session]` |
| `!cancel task` | "cancel the task" | "cancela la tarea" | Stops following it | `[task]` |
| `!cancel` | | | All sessions and the task | `[session]` or `[task]` |

`!shush`, `!clear` and the others without a text work only if the phrase is all that you say. "Shush, that was loud" is talk, and
gets an answer.

With several [personas](features/persona.md), the one you name does it: "Shintaro, read chat". When you type, only `!talk` takes a
name: `!talk Shintaro, how are you?`. If you name nobody, a job goes to [whoever has it](features/persona.md#who-does-what), and
everything else to `main`.

Viewers have no commands, except `!effect <name>` for the effects that you
[open to them](features/world.md#open-an-effect-to-viewers). They say a name to get an answer, and type `!1` or `!2` in a [vote](features/vote.md).
