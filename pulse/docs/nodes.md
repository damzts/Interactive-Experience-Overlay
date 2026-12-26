# List of nodes and topics

This page is made from the code, so nobody has to keep it up to date.

## Nodes

No node needs another one to run. Saying something that nobody hears is valid. "Peek" means that a node learns that something happened, but not what.
The page in OBS is not in the table. It hears all of `stage` and `cue`, and says nothing.

<!-- made from the code: nodes -->

| Node | What it is | Hears | Says |
|---|---|---|---|
| `backstage` | Tells viewers what Claude does for the stream: that it works and on what, and what was used so far | `claude.start`, `claude.thinking`, `claude.done` | `stage.put`, `stage.remove` |
| `chat-asker` | Passes on the questions that chat left open | `digest.ready`, `twitch.chat`, `twitch.removed`, `host.cmd`, `persona.speak`, `persona.done`, `host.heard` (peek), `host.hearing` (peek) | `persona.offer.thought`, `persona.offer.attention` |
| `chat-digest` | Sums up what chat wrote, aloud and as open questions, and keeps the memory of the streams | `twitch.chat`, `twitch.event`, `twitch.removed`, `vote.result`, `host.cmd`, `host.now`, `persona.offer.reply`, `persona.speak` | `digest.ready`, `digest.unavailable`, `persona.offer.digest`, `claude.start`, `claude.thinking`, `claude.done` |
| `chat-reader` | Picks the chat line that a persona may read aloud | `twitch.chat`, `twitch.removed`, `host.cmd`, `persona.speak`, `persona.done` | `persona.offer.read` |
| `chat-wall` | Shows the newest lines of chat for a few seconds | `twitch.chat`, `twitch.ignored`, `twitch.removed`, `host.cmd` | `stage.put`, `stage.remove`, `stage.clear` |
| `demo` | `pulse --demo`: stands in for all that is outside, so that the overlay can be seen without a stream | none | `twitch.chat`, `twitch.event`, `responder.thinking`, `responder.asked`, `persona.offer.reply`, `persona.offer.digest`, `persona.offer.attention`, `claude.start`, `claude.thinking`, `claude.done`, `session.*`, `stage.put` |
| `desk` | Opens one window with the viewer's question that a persona is working on | `responder.asked`, `responder.unavailable`, `claude.thinking`, `claude.done`, `persona.speak`, `persona.done`, `twitch.removed` | `stage.put`, `stage.remove` |
| `evening` | Counts what stays of an evening: subs and gifts, followers, raids, finished jobs and decided votes | `twitch.event`, `session.done` (peek), `task.done` (peek), `vote.result` (peek) | `stage.put` |
| `flow` | Tells who says something on the hub, and how much, for a picture of the hub itself | `**` (peek) | `stage.put` |
| `herald` | Asks for the effects of what happens on Twitch | `twitch.event` | `world.ask`, `stage.put` |
| `hints` | Tells viewers what they can do, one card at a time | `twitch.chat`, `vote.soon`, `responder.unavailable`, `digest.unavailable` | `stage.put` |
| `host-caption` | Shows the host's words while they are being said, so viewers can follow both sides | `host.heard`, `host.hearing` | `stage.put` |
| `host-gate` | Turns what the host types or says into `host.cmd` | `twitch.chat`, `host.heard` | `host.cmd`, `world.ask` |
| `host-mic` | Hears the host's mic, through programs that any recognizer can be fitted into | none | `host.heard`, `host.hearing` |
| `huddle` | The personas put their heads together about something that happened, aloud, and it ends in an idea or a question for the host, or in a bet, which Pulse checks later | `digest.ready`, `vote.open`, `vote.result`, `session.done`, `session.failed`, `task.done`, `task.failed`, `twitch.event`, `twitch.removed`, `host.cmd`, `host.now`, `persona.speak`, `persona.done`, `host.heard` (peek), `host.hearing` (peek), `twitch.chat` (peek) | `persona.offer.huddle`, `claude.done` |
| `idle` | Says a line of the phrasebook when it has been quiet for long enough | `persona.speak`, `persona.done` | `persona.offer.thought`, `world.ask` |
| `mouth` | Decides which line is said next, one at a time | `persona.offer.*`, `host.cmd`, `persona.speak`, `cue.audio`, `twitch.removed` | `persona.speak`, `persona.done` |
| `now` | Keeps what is on, as the host tells it: `!now Elden Ring` | `host.cmd` | `host.now`, `persona.offer.attention`, `stage.put`, `stage.remove` |
| `presenter` | Shows who is on stage: whoever talks, with a caption, and before that whoever thinks about an answer | `responder.thinking`, `responder.unavailable`, `persona.speak`, `persona.done`, `cue.audio` | `stage.put`, `stage.remove` |
| `responder` | Answers the host, and a viewer who speaks to a persona by name, as the one who was named | `twitch.chat`, `twitch.removed`, `host.cmd`, `host.now`, `persona.speak` | `persona.offer.reply`, `responder.thinking`, `responder.asked`, `responder.unavailable`, `claude.start`, `claude.thinking`, `claude.done` |
| `rules` | Says something when it hears something, as each `[[when]]` of `pulse.toml` tells it | what they name | what they name |
| `session-runner` | Hands a job to one of the host's own agents, on the API key: a session | `host.cmd`, `persona.speak`, `host.heard` (peek) | `persona.offer.attention`, `session.*`, `stage.put`, `claude.done` |
| `task-runner` | Hands a job to a routine on claude.ai, which runs on the owner's Claude subscription: a task | `host.cmd`, `persona.speak`, `host.heard` (peek) | `persona.offer.attention`, `task.*`, `stage.put` |
| `thanks` | Thanks people for subs, gifts, raids and new followers | `twitch.event`, `persona.done` | `persona.offer.attention` |
| `theme` | Sets the look of the overlay | `host.cmd`, `vote.result` | `stage.put` |
| `twitch` | Twitch sense: reads a channel's chat anonymously and says `twitch.chat` to the hub, and `twitch.event` for subs, gifts and raids, and `twitch.removed` for what a moderator took away | none | `twitch.**`, `part.status` |
| `viewer-gate` | Lets viewers bring an effect that the owner opened to them | `twitch.chat` | `world.ask` |
| `voice` | Turns a line into a sound file with a program the host chooses | `persona.speak`, `persona.done` | `cue.audio`, `cue.stop`, `part.status` |
| `vote` | Chat decides something small together | `twitch.chat`, `host.cmd` | `vote.soon`, `vote.open`, `vote.result`, `world.ask`, `persona.offer.reply`, `stage.put` |
| `world-keeper` | Keeps what is true of the world, and for how long: how lively chat is, and the effects that others ask for | `world.ask`, `twitch.chat` (peek) | `stage.put`, `stage.remove` |

<!-- end -->

## Topics

A topic is `<origin>.<noun>[.<verb>]`. The table leaves out `flow`, which knows of everything, and what your rules and programs hear and say.

<!-- made from the code: topics -->

| Topic | Said by | Heard by |
|---|---|---|
| `claude.done` | `chat-digest`, `demo`, `huddle`, `responder`, `session-runner` | `backstage`, `desk` |
| `claude.start` | `chat-digest`, `demo`, `responder` | `backstage` |
| `claude.thinking` | `chat-digest`, `demo`, `responder` | `backstage`, `desk` |
| `cue.audio` | `voice` | `mouth`, `presenter` |
| `cue.stop` | `voice` | none |
| `digest.ready` | `chat-digest` | `chat-asker`, `huddle` |
| `digest.unavailable` | `chat-digest` | `hints` |
| `host.cmd` | `host-gate` | `chat-asker`, `chat-digest`, `chat-reader`, `chat-wall`, `huddle`, `mouth`, `now`, `responder`, `session-runner`, `task-runner`, `theme`, `vote` |
| `host.heard` | `host-mic` | `chat-asker`, `host-caption`, `host-gate`, `huddle`, `session-runner`, `task-runner` |
| `host.hearing` | `host-mic` | `chat-asker`, `host-caption`, `huddle` |
| `host.now` | `now` | `chat-digest`, `huddle`, `responder` |
| `part.status` | `twitch`, `voice` | none |
| `persona.done` | `mouth` | `chat-asker`, `chat-reader`, `desk`, `huddle`, `idle`, `presenter`, `thanks`, `voice` |
| `persona.offer.attention` | `chat-asker`, `demo`, `now`, `session-runner`, `task-runner`, `thanks` | `mouth` |
| `persona.offer.digest` | `chat-digest`, `demo` | `mouth` |
| `persona.offer.huddle` | `huddle` | `mouth` |
| `persona.offer.read` | `chat-reader` | `mouth` |
| `persona.offer.reply` | `demo`, `responder`, `vote` | `chat-digest`, `mouth` |
| `persona.offer.thought` | `chat-asker`, `idle` | `mouth` |
| `persona.speak` | `mouth` | `chat-asker`, `chat-digest`, `chat-reader`, `desk`, `huddle`, `idle`, `mouth`, `presenter`, `responder`, `session-runner`, `task-runner`, `voice` |
| `responder.asked` | `demo`, `responder` | `desk` |
| `responder.thinking` | `demo`, `responder` | `presenter` |
| `responder.unavailable` | `responder` | `desk`, `hints`, `presenter` |
| `session.done` | `demo`, `session-runner` | `evening`, `huddle` |
| `session.failed` | `demo`, `session-runner` | `huddle` |
| `session.start` | `demo`, `session-runner` | none |
| `stage.clear` | `chat-wall` | none |
| `stage.put` | `backstage`, `chat-wall`, `demo`, `desk`, `evening`, `herald`, `hints`, `host-caption`, `now`, `presenter`, `session-runner`, `task-runner`, `theme`, `vote`, `world-keeper` | none |
| `stage.remove` | `backstage`, `chat-wall`, `desk`, `now`, `presenter`, `world-keeper` | none |
| `task.done` | `task-runner` | `evening`, `huddle` |
| `task.failed` | `task-runner` | `huddle` |
| `task.start` | `task-runner` | none |
| `twitch.chat` | `demo`, `twitch` | `chat-asker`, `chat-digest`, `chat-reader`, `chat-wall`, `hints`, `host-gate`, `huddle`, `responder`, `viewer-gate`, `vote`, `world-keeper` |
| `twitch.event` | `demo`, `twitch` | `chat-digest`, `evening`, `herald`, `huddle`, `thanks` |
| `twitch.ignored` | `twitch` | `chat-wall` |
| `twitch.removed` | `twitch` | `chat-asker`, `chat-digest`, `chat-reader`, `chat-wall`, `desk`, `huddle`, `mouth`, `responder` |
| `vote.open` | `vote` | `huddle` |
| `vote.result` | `vote` | `chat-digest`, `evening`, `huddle`, `theme` |
| `vote.soon` | `vote` | `hints` |
| `world.ask` | `herald`, `host-gate`, `idle`, `viewer-gate`, `vote` | `world-keeper` |

<!-- end -->
