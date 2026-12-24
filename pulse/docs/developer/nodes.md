# List of nodes and topics

A test compares both tables with the running program, so they are always right. To understand them, read
[the hub, nodes and signals](signals.md) first.

## Nodes

Every node is optional. Saying something that nobody hears is valid. "Peek" means that a node learns that something happened, but not what.

| Node | Role | Publishes | Subscribes | If absent | Status |
|---|---|---|---|---|---|
| `twitch` | Sense | `twitch.**`, `part.status` | none | no chat | (built) |
| `host-gate` | Mind | `host.cmd`, `world.ask` | `twitch.chat`, `host.heard` | no commands | (built) |
| `viewer-gate` | Mind | `world.ask` | `twitch.chat` | viewers bring no effect | (built) |
| `now` | Mind | `host.now`, `persona.offer.attention` | `host.cmd` | she doesn't know what is on | (built) |
| `chat-digest` | Agent | `digest.ready`, `digest.unavailable`, `persona.offer.digest`, `claude.start`, `claude.thinking`, `claude.done` | `twitch.chat`, `twitch.event`, `twitch.removed`, `vote.result`, `host.cmd`, `host.now`, `persona.offer.reply`, `persona.speak` | no summaries | (built) |
| `chat-asker` | Mind | `persona.offer.thought`, `persona.offer.attention` | `digest.ready`, `twitch.chat`, `twitch.removed`, `host.cmd`, `persona.speak`, `persona.done`, `host.heard` (peek), `host.hearing` (peek) | the host doesn't hear chat's questions | (built) |
| `responder` | Agent | `persona.offer.reply`, `responder.thinking`, `responder.asked`, `responder.unavailable`, `claude.start`, `claude.thinking`, `claude.done` | `twitch.chat`, `twitch.removed`, `host.cmd`, `host.now`, `persona.speak` | persona doesn't answer chat | (built) |
| `huddle` | Agent | `persona.offer.huddle`, `claude.done` | `digest.ready`, `vote.open`, `vote.result`, `session.done`, `session.failed`, `task.done`, `task.failed`, `twitch.event`, `twitch.removed`, `host.cmd`, `host.now`, `persona.speak`, `persona.done`, `host.heard` (peek), `host.hearing` (peek), `twitch.chat` (peek) | they don't put their heads together | (built) |
| `chat-reader` | Mind | `persona.offer.read` | `twitch.chat`, `twitch.removed`, `host.cmd`, `persona.speak`, `persona.done` | persona doesn't read chat | (built) |
| `idle` | Mind | `persona.offer.thought`, `world.ask` | `persona.speak`, `persona.done` | silent when quiet | (built) |
| `thanks` | Mind | `persona.offer.attention` | `twitch.event`, `persona.done` | silent about subs, raids and follows | (built) |
| `mouth` | Mind | `persona.speak`, `persona.done` | `persona.offer.*`, `host.cmd`, `persona.speak`, `cue.audio`, `twitch.removed` | persona is mute | (built) |
| `presenter` | Mind | `stage.put`, `stage.remove` | `responder.thinking`, `responder.unavailable`, `persona.speak`, `persona.done`, `cue.audio` | audio only | (built) |
| `voice` | Mind | `cue.audio`, `cue.stop`, `part.status` | `persona.speak`, `persona.done` | captions only | (built) |
| `world-keeper` | Mind | `stage.put`, `stage.remove` | `world.ask`, `twitch.chat` (peek) | nothing moves with chat, and no effects | (built) |
| `herald` | Mind | `world.ask`, `stage.put` | `twitch.event` | follows, subs and raids bring no effect | (built) |
| `vote` | Mind | `vote.soon`, `vote.open`, `vote.result`, `world.ask`, `persona.offer.reply`, `stage.put` | `twitch.chat`, `host.cmd` | chat decides nothing | (built) |
| `hints` | Mind | `stage.put` | `twitch.chat`, `vote.soon`, `responder.unavailable`, `digest.unavailable` | viewers are not told what they can do | (built) |
| `theme` | Mind | `stage.put` | `host.cmd`, `vote.result` | the plain look | (built) |
| `session-runner` | Agent | `persona.offer.attention`, `session.*`, `stage.put`, `claude.done` | `host.cmd`, `persona.speak`, `host.heard` (peek) | no jobs on the key | (built) |
| `task-runner` | Agent | `persona.offer.attention`, `task.*`, `stage.put` | `host.cmd`, `persona.speak`, `host.heard` (peek) | no jobs on the subscription | (built) |
| `chat-wall` | Mind | `stage.put`, `stage.remove`, `stage.clear` | `twitch.chat`, `twitch.ignored`, `twitch.removed`, `host.cmd` | no wall | (built) |
| `backstage` | Mind | `stage.put`, `stage.remove` | `claude.start`, `claude.thinking`, `claude.done` | viewers do not see what Claude thinks about or uses | (built) |
| `desk` | Mind | `stage.put`, `stage.remove` | `responder.asked`, `responder.unavailable`, `claude.thinking`, `claude.done`, `persona.speak`, `persona.done`, `twitch.removed` | a viewer's question has no window | (built) |
| `overlay` | World | none | `stage.**`, `cue.**` | nothing visible | (built) |
| `host-mic` | Sense | `host.heard`, `host.hearing` | none | host types instead | (built) |
| `host-caption` | Mind | `stage.put` | `host.heard`, `host.hearing` | viewers only hear the host | (built) |
| `demo` | Sense | `twitch.chat`, `twitch.event`, `responder.thinking`, `responder.asked`, `persona.offer.reply`, `persona.offer.digest`, `persona.offer.attention`, `claude.start`, `claude.thinking`, `claude.done`, `session.*`, `stage.put` | none | nothing, it runs only with `--demo` | (built) |

## Topics

A topic is `<origin>.<noun>[.<verb>]`. The table of nodes says who hears each one.

| Topic | Published by | Status |
|---|---|---|
| `twitch.chat` | twitch | (built) |
| `twitch.ignored` | twitch | (built) |
| `twitch.event` | twitch | (built) |
| `twitch.removed` | twitch | (built) |
| `stage.put/remove/clear` | minds | (built) |
| `host.cmd` | host-gate | (built) |
| `host.now` | now | (built) |
| `host.heard` | host-mic | (built) |
| `host.hearing` | host-mic | (built) |
| `digest.ready/unavailable` | chat-digest | (built) |
| `responder.thinking/asked/unavailable` | responder | (built) |
| `claude.start/thinking/done` | agents | (built) |
| `persona.offer.attention/digest/reply/read/huddle/thought` | sources | (built) |
| `persona.speak/done` | mouth only | (built) |
| `cue.audio/stop` | voice | (built) |
| `vote.open` | vote | (built) |
| `vote.result` | vote | (built) |
| `vote.soon` | vote | (built) |
| `world.ask` | vote, host-gate, viewer-gate, idle, herald | (built) |
| `session.start/done/failed` | session-runner | (built) |
| `task.start/done/failed` | task-runner | (built) |
| `part.status` | twitch, voice, and the hub for a part that it starts again | (built) |
| `hub.join/leave` | hub | (later) |
