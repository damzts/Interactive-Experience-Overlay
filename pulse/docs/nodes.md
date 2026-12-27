# List of nodes and topics

This page is made from the code, so nobody has to keep it up to date.

## Nodes

No node needs another one to run. Saying something that nobody hears is valid. "Peek" means that a node learns that something happened, but not what.
The page in OBS is not in the table. It hears all of `stage` and `cue`, and says nothing.

<!-- made from the code: nodes -->

| Node | What it is | Hears | Says |
|---|---|---|---|
| `backstage` | Tells viewers what Claude does for the stream: that it works and on what, and what was used so far | `claude.start`, `claude.thinking`, `claude.done` | `stage.put`, `stage.remove` |
| `cast` | Says who can be called, so that viewers see it also while nobody talks | none | `stage.put` |
| `chat-digest` | Sums up what chat wrote when the host asks, and keeps the memory of the streams | `twitch.chat`, `twitch.event`, `twitch.removed`, `vote.result`, `do.talk`, `do.forget`, `do.remember`, `do.tidy`, `do.digest`, `host.now`, `persona.offer.reply`, `persona.speak` | `digest.ready`, `digest.unavailable`, `persona.offer.digest`, `claude.start`, `claude.thinking`, `claude.done` |
| `chat-reader` | Picks the chat line that a persona may read aloud | `twitch.chat`, `twitch.removed`, `do.read`, `persona.offer.reply`, `persona.speak`, `persona.done` | `persona.offer.read`, `stage.put` |
| `chat-wall` | Shows the newest lines of chat for a few seconds | `twitch.chat`, `twitch.ignored`, `twitch.removed`, `do.clear` | `stage.put`, `stage.remove`, `stage.clear` |
| `crowd` | Counts who is writing in chat, so that a rule can wait until enough are there | `twitch.chat` | `stage.put` |
| `demo` | `pulse --demo`: stands in for all that is outside, so that the overlay can be seen without a stream | none | `twitch.chat`, `twitch.event`, `responder.thinking`, `responder.asked`, `persona.offer.reply`, `persona.offer.digest`, `persona.offer.attention`, `claude.start`, `claude.thinking`, `claude.done`, `session.start`, `session.done`, `session.failed`, `stage.put` |
| `desk` | Opens one window with the viewer's question that a persona is working on | `responder.asked`, `responder.unavailable`, `claude.thinking`, `claude.done`, `persona.speak`, `persona.done`, `twitch.removed` | `stage.put`, `stage.remove` |
| `evening` | Counts what stays of an evening: subs and gifts, followers, raids, finished jobs and decided votes | `twitch.event`, `session.done` (peek), `task.done` (peek), `vote.result` (peek) | `stage.put` |
| `flow` | Tells who says something on the hub, and how much, for a picture of the hub itself | `**` (peek) | `stage.put` |
| `herald` | Asks for the effects of what happens on Twitch | `twitch.event` | `world.ask`, `stage.put` |
| `hints` | Tells viewers what they can do, one card at a time | `do.hint`, `vote.soon`, `responder.unavailable` | `stage.put` |
| `host-caption` | Shows the host's words while they are being said, so viewers can follow both sides | `host.heard`, `host.hearing` | `stage.put` |
| `host-gate` | Turns what the host types into a `do.*` topic for each command, and what the host says to a persona into talk | `twitch.chat`, `host.heard` | `do.*`, `world.ask` |
| `host-mic` | Hears the host's mic, through a program that any recognizer can be fitted into | none | `host.heard`, `host.hearing` |
| `idle` | Says a line of the phrasebook when the host or a rule asks for one | `persona.speak`, `do.idle` | `persona.offer.thought`, `world.ask` |
| `mouth` | Decides which line is said next, one at a time | `persona.offer.*`, `do.*`, `persona.speak`, `cue.audio`, `twitch.removed` | `persona.speak`, `persona.done`, `stage.put` |
| `now` | Keeps what is on, as the host tells it: `!now Elden Ring` | `do.now` | `host.now`, `persona.offer.attention`, `stage.put`, `stage.remove` |
| `presenter` | Shows who is on stage: whoever talks, with a caption, and before that whoever thinks about an answer | `responder.thinking`, `responder.unavailable`, `persona.speak`, `persona.done`, `cue.audio` | `stage.put`, `stage.remove` |
| `responder` | Answers the host, and a viewer who speaks to a persona by name, as the one who was named | `twitch.chat`, `twitch.removed`, `do.talk`, `do.forget`, `host.now`, `persona.speak` | `persona.offer.reply`, `responder.thinking`, `responder.asked`, `responder.unavailable`, `claude.start`, `claude.thinking`, `claude.done` |
| `rules` | Says something or uses a command when it hears something, as each `[[when]]` of `pulse.toml` tells it | what they name | what they name |
| `session-runner` | Hands a job to one of the host's own agents, on the API key: a session | `do.session`, `do.cancel`, `do.forget` | `persona.offer.attention`, `session.start`, `session.done`, `session.failed`, `session.merged`, `stage.put`, `claude.done` |
| `task-runner` | Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task | `do.task`, `do.round`, `do.cancel`, `do.forget` | `persona.offer.attention`, `task.start`, `task.done`, `task.failed`, `task.merged`, `stage.put` |
| `thanks` | Thanks people for subs, gifts, raids and new followers | `twitch.event`, `persona.done` | `persona.offer.attention` |
| `theme` | Sets the look of the overlay | `do.theme`, `vote.result` | `stage.put` |
| `twitch` | Twitch sense: reads a channel's chat anonymously and says `twitch.chat` to the hub, and `twitch.event` for subs, gifts and raids, and `twitch.removed` for what a moderator took away | none | `twitch.chat`, `twitch.ignored`, `twitch.event`, `twitch.removed`, `part.status` |
| `viewer-gate` | Lets viewers bring an effect that the owner opened to them | `twitch.chat` | `world.ask` |
| `voice` | Turns a line into a sound file with a program the host chooses | `persona.speak`, `persona.done` | `cue.audio`, `cue.stop`, `part.status` |
| `vote` | Chat decides something small together | `twitch.chat`, `do.vote` | `vote.soon`, `vote.open`, `vote.result`, `world.ask`, `persona.offer.reply`, `stage.put` |
| `world-keeper` | Keeps what is true of the world, and for how long: how lively chat is, and the effects that others ask for | `world.ask`, `twitch.chat` (peek) | `stage.put`, `stage.remove` |

<!-- end -->

## Topics

A topic is `<origin>.<noun>[.<verb>]`. The table leaves out `flow`, which knows of everything, and what your rules and programs hear and say.

<!-- made from the code: topics -->

| Topic | Said by | Heard by |
|---|---|---|
| `claude.done` | `chat-digest`, `demo`, `responder`, `session-runner` | `backstage`, `desk` |
| `claude.start` | `chat-digest`, `demo`, `responder` | `backstage` |
| `claude.thinking` | `chat-digest`, `demo`, `responder` | `backstage`, `desk` |
| `cue.audio` | `voice` | `mouth`, `presenter` |
| `cue.stop` | `voice` | none |
| `digest.ready` | `chat-digest` | none |
| `digest.unavailable` | `chat-digest` | none |
| `do.cancel` | `host-gate` | `mouth`, `session-runner`, `task-runner` |
| `do.clear` | `host-gate` | `chat-wall`, `mouth` |
| `do.digest` | `host-gate` | `chat-digest`, `mouth` |
| `do.forget` | `host-gate` | `chat-digest`, `mouth`, `responder`, `session-runner`, `task-runner` |
| `do.hint` | `host-gate` | `hints`, `mouth` |
| `do.idle` | `host-gate` | `idle`, `mouth` |
| `do.now` | `host-gate` | `mouth`, `now` |
| `do.read` | `host-gate` | `chat-reader`, `mouth` |
| `do.remember` | `host-gate` | `chat-digest`, `mouth` |
| `do.round` | `host-gate` | `mouth`, `task-runner` |
| `do.say` | `host-gate` | `mouth` |
| `do.session` | `host-gate` | `mouth`, `session-runner` |
| `do.shush` | `host-gate` | `mouth` |
| `do.talk` | `host-gate` | `chat-digest`, `mouth`, `responder` |
| `do.task` | `host-gate` | `mouth`, `task-runner` |
| `do.theme` | `host-gate` | `mouth`, `theme` |
| `do.tidy` | `host-gate` | `chat-digest`, `mouth` |
| `do.vote` | `host-gate` | `mouth`, `vote` |
| `host.heard` | `host-mic` | `host-caption`, `host-gate` |
| `host.hearing` | `host-mic` | `host-caption` |
| `host.now` | `now` | `chat-digest`, `responder` |
| `part.status` | `twitch`, `voice` | none |
| `persona.done` | `mouth` | `chat-reader`, `desk`, `presenter`, `thanks`, `voice` |
| `persona.offer.attention` | `demo`, `now`, `session-runner`, `task-runner`, `thanks` | `mouth` |
| `persona.offer.digest` | `chat-digest`, `demo` | `mouth` |
| `persona.offer.read` | `chat-reader` | `mouth` |
| `persona.offer.reply` | `demo`, `responder`, `vote` | `chat-digest`, `chat-reader`, `mouth` |
| `persona.offer.thought` | `idle` | `mouth` |
| `persona.speak` | `mouth` | `chat-digest`, `chat-reader`, `desk`, `idle`, `mouth`, `presenter`, `responder`, `voice` |
| `responder.asked` | `demo`, `responder` | `desk` |
| `responder.thinking` | `demo`, `responder` | `presenter` |
| `responder.unavailable` | `responder` | `desk`, `hints`, `presenter` |
| `session.done` | `demo`, `session-runner` | `evening` |
| `session.failed` | `demo`, `session-runner` | none |
| `session.merged` | `session-runner` | none |
| `session.start` | `demo`, `session-runner` | none |
| `stage.clear` | `chat-wall` | none |
| `stage.put` | `backstage`, `cast`, `chat-reader`, `chat-wall`, `crowd`, `demo`, `desk`, `evening`, `herald`, `hints`, `host-caption`, `mouth`, `now`, `presenter`, `session-runner`, `task-runner`, `theme`, `vote`, `world-keeper` | none |
| `stage.remove` | `backstage`, `chat-wall`, `desk`, `now`, `presenter`, `world-keeper` | none |
| `task.done` | `task-runner` | `evening` |
| `task.failed` | `task-runner` | none |
| `task.merged` | `task-runner` | none |
| `task.start` | `task-runner` | none |
| `twitch.chat` | `demo`, `twitch` | `chat-digest`, `chat-reader`, `chat-wall`, `crowd`, `host-gate`, `responder`, `viewer-gate`, `vote`, `world-keeper` |
| `twitch.event` | `demo`, `twitch` | `chat-digest`, `evening`, `herald`, `thanks` |
| `twitch.ignored` | `twitch` | `chat-wall` |
| `twitch.removed` | `twitch` | `chat-digest`, `chat-reader`, `chat-wall`, `desk`, `mouth`, `responder` |
| `vote.open` | `vote` | none |
| `vote.result` | `vote` | `chat-digest`, `evening`, `theme` |
| `vote.soon` | `vote` | `hints` |
| `world.ask` | `herald`, `host-gate`, `idle`, `viewer-gate`, `vote` | `world-keeper` |

<!-- end -->
