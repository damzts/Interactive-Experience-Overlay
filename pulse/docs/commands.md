# What you can tell her

Type a command in your chat, or say it without the `!`. With an open mic, start with a name: "Ene, clear chat".

## Who can command

Only you. Pulse knows you by the broadcaster badge of your own channel. To command from another account, set its number:

| Setting | Default | Does |
|---|---|---|
| `user_id` under `[host]` | none | The Twitch user id, a number, of the account that may also command |

Commands need [`[persona]`](features/persona.md). Saying them needs [`[mic]`](features/mic.md). A command whose feature is off
does nothing.

## Commands

| Type | Say | In Spanish | Effect | Needs |
|---|---|---|---|---|
| `!say <text>` | "say ..." | "di ..." | She says it | |
| `!shush` | "shush" | "cállate", "silencio", "deja de hablar" | Whoever is talking stops | |
| `!clear` | "clear chat" | "limpia el chat" | Wipes the chat lines | [`[chat]`](features/chat.md) |
| `!read` | "read chat" | "lee el chat" | Reads a recent message | [`[reader]`](features/reader.md) |
| `!theme <name>` | "theme amber terminal" | "tema amber terminal" | Changes [how the overlay looks](overlay.md#change-the-look) | |
| `!vote`, `!vote weather`, `!vote theme` | "start a vote", "vote on the theme" | "empieza una votación", "voten el tema" | Lets chat decide | [`[vote]`](features/vote.md) |
| `!digest` | "chat recap" | "resumen del chat" | Recaps chat | [`[digest]`](features/digest.md) |
| `!forget` | "forget everything" | "olvida todo" | She forgets all earlier streams, for good | [`[digest]`](features/digest.md) |
| `!talk <text>` | anything else | anything else | She answers | [`[responder]`](features/responder.md) |
| `!banter`, `!banter <topic>` | "talk to each other", "talk to each other about ..." | "hablen entre ustedes", "hablen entre ustedes sobre ..." | They play a short scene | [`[banter]`](features/banter.md) |
| `!now <text>` | "now playing ..." | "ahora jugando a ..." | She knows what is on, and uses it in replies and recaps. `!now` alone, or "now playing nothing", clears it | |
| `!errand <goal>` | "errand ..." | "encargo ..." | Picks an agent, prepares the job and prints a code | [`[errand]`](features/errand.md) |
| `!errand <agent> <goal>` | "errand coder, ..." | "encargo coder, ..." | The same, with the agent you name | `[errand]` |
| `!confirm <code>` | "confirm 1 2 3 4" | "confirma 1 2 3 4" | Starts it | `[errand]` |
| `!answer <text>` | "tell the agent ..." | "dile al agente ..." | Answers its question | `[errand]` |
| `!cancel` | "cancel errand" | "cancela el encargo" | Stops it | `[errand]` |

`!shush`, `!clear` and the others without a text work only if the phrase is all that you say. "Shush, that was loud" is talk, and
she answers it.

To talk to [another character](features/cast.md), put the name first: `!talk Shintaro, how are you?`.

Viewers have no commands. They say a name to get an answer, and type `!1` or `!2` in a [vote](features/vote.md).
