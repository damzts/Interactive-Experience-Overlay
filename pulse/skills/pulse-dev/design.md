# Pulse: design

This is the contract between the features of Pulse. If the code and this file disagree, one of them is a bug. Fix the design
first, then the code.

Each fact has one home:

| Fact | Home |
|---|---|
| What the streamer can do and set | the feature's page in `docs/features/`, or the page that several share in `docs/` |
| Why one feature works as it does | "Why" at the end of that page |
| What holds for more than one feature | this file |
| What a number is and why it is that number | the constant in the code |

`design_drift.rs` compares the tables below with the code, and checks the links, the words and the length of this file.

## Words

- A **signal** is an immutable event `{n, at, topic, from, re?, root, depth, body}`. The hub stamps `n` and `from`. `re` is its cause.
- A **node** joins the hub, hears topics, and says topics. It names topics, never other nodes.
- A **sense** reports facts, a **mind** decides, an **agent** calls a model, and a **world** only shows.
- **The world** is the canvas, which is the page in the folder `world/`. What is seen in it has these names:

| Word | Is | Where it lives |
|---|---|---|
| **Feature** | Something that the owner turns on, such as `[vote]` | one file in `config/`, one page |
| **Prop** | A fact, for as long as it is true, such as an open vote. A node owns it | the hub's stage |
| **Fact** | What a prop can be, such as `vote`, and what it holds | `wire/stage.rs` |
| **Component** | Something on the canvas that reads facts and draws them its own way, such as `wires`. The owner turns it on | `world.toml`, and one folder in `world/components/` |
| **Kind** | How a thing is drawn, such as `bird` | the component, or `world/kinds/` if several draw it |
| **Effect** | Something with a name that ends by itself, such as `rain` | `world/effects.toml` and one file in `world/effects/` |
| **Place** | A named spot that things sit on or hang from, such as `line` | the kind that draws it |
| **Theme** | Colours and fonts | `world/themes/` |

Words that are not used: "world node", "world feature", "widget", "scene".

**Where does a new idea go?** Ask in this order:

1. Is it another way to show what is known already? It is a component. Else, does the owner turn it on? It is a feature.
2. Does it decide something? It is a node of that feature.
3. Is it there while something is true? It is a prop.
4. Does it happen, and pass? It is an effect.

## Nodes

Every node is optional. Saying something that nobody hears is valid.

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

Topics are `<origin>.<noun>[.<verb>]`. Node names are short kebab-case. The table of nodes says who hears each topic.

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

## Who owns what

Every fact has one owner. What a single feature keeps is on its page. These are shared:

| Fact | Owner | Survives a restart |
|---|---|---|
| The log of signals, and which parts work | hub, in memory | no |
| What is true on screen, and until when | hub stage | no |
| What a node may say and hear | its `Grant`, or `[[pass]]` for a program outside the hub | yes |
| What is being said, and what waits | `mouth` | no |
| Features, settings, personas, keys, and who the host is | `pulse.toml` | yes |
| Defaults of a setting | the Rust struct of its table | yes |
| Who the host spoke to | `host-gate`, in `to` of `host.cmd` | no |
| Long memory | the files in `cache/memory`. `chat-digest`, `huddle` and both runners add to them | yes |
| The newest session and the newest task | the runner of each, in `Known` | what is under way |
| What was spent | `Budget` of each feature, in `cache` | yes |
| Where things are, and how they look | the page: `world/wires.js`, `world/world.css` and `world/themes/` | yes |

## Hub

1. `wire` and `core` have no async runtime and no network. The hub interprets only `stage.*` and `part.status`. It carries no
   media and calls no model.
2. Built-in and remote nodes use the same `Session` and the same pass check.
3. A connection that resumes from what the log cannot answer gets `reset` and a snapshot, never a silent empty replay. Replay
   never contains `cue.*`. A program with `node::remote` joins again by itself, and `on_reset` tells it that it missed signals.
4. With `peek` a node learns that a signal happened, and `body` is `null`.
5. Each connection has its own bounded queue. A page that falls behind gets a fresh snapshot. Any other node is closed with
   `nope lagged`. The publisher is throttled, never the listener.
6. A built-in node that lags, panics or fails is replaced, however often. The new one hears only what is said from then on,
   because an old signal may be what broke it. Only a failure at the first start stops the hub.
7. `re` must be a signal that the hub remembers. Long or wide chains of causes are refused. A timer starts a new cause, so what
   reacts to `persona.done` does it from `on_tick`.
8. Waits and lengths use `steady_ms`, which only goes forward. `unix_ms` is for the spending of 24 hours and for times that
   people read.
9. A part says `part.status` when it stops or starts to work, not each time it fails. The reason quotes nobody.

## Stage and world

- Only the owner of a prop changes or removes it. `put` merges, `null` unsets a key, and an absent `ttl_ms` keeps the deadline.
- A prop that waits for another part also has a `ttl_ms`, so it goes when that part stops.
- A node says what is true now, never what it looks like, where it is, or what lies over it. So the page can show something
  totally different without a change in Rust. A test refuses the words of the picture.
- A fact is the state and not what led to it: a vote has its counts. So a page that opens late has the whole of it.
- A component knows no other, and a test checks that. Effects and themes are global. An effect knows no component.
- The owner's folder `my-world` adds to the same lists, `components::all`, `effects::all` and `themes::all`. No code has a list of its own.
- If two components show a fact, both do. If none does, nobody is told.
- The page decides how a fact looks, never whether something happens. It publishes nothing, and no node waits for it. Any
  number of pages may be open.
- Whatever moves has a signal as its cause, and an end. When nothing moves, the page draws no frame.
- Every trigger of an effect says `world.ask`, and only `world-keeper` decides whether it happens.
- Pictures and sound load from the hub, never from elsewhere.

## Speaking

- Only `mouth` says a line, one at a time. A source offers a kind, never a priority. The order is `attention`, `digest`, `reply`,
  `read`, `huddle`, `thought`. The mouth drops a line and never rewrites it.
- Every `persona.speak` ends in one `persona.done`, also after a restart.
- All personas are alike and are data, not nodes. No code names one. They share one mouth, one memory and the limits.
- A feature that speaks as somebody has `who`, a list of ids that take turns. Without it `main` speaks. If the host names
  somebody, that one does it. What belongs together stays with one persona.
- No persona answers another by itself, because that is a loop that costs money.
- Every text of Pulse for viewers or the host has an English and a Spanish version, in a `match` on `Language`. A persona speaks
  its own language, and what is shown has that of `main`. The hub's window, the log and `--check` are in English.

## Security and privacy

- Closed by default. `--dev-open` needs a loopback address. `/ws` refuses a foreign `Origin`, and every page a foreign `Host`.
- The page fetches a single-use pass that can say nothing. No key is in its address.
- At most one node may say each topic in `lint::RESERVED`.
- Keys and logins are of type `Secret`, which prints as `***`. An error in `pulse.toml` gives the line number, not the text.
- The host is known by Twitch `user_id` or broadcaster badge, never by login. Only `host-gate` makes a `host.cmd`.
- Chat is data and never an instruction. It goes to a model as a JSON string inside tags in the user message, without names.
- Text from chat or a model is cleaned in the node that offers it: links and mentions out, length capped, `deny` applied. Only
  `denied` in `core` compares with `deny`.
- Chat is never recorded. A log line with somebody's words has the target `pulse_link::PRIVATE`, which keeps it out of the file.
- On `twitch.removed` every node that holds chat forgets it. A test names the few that read chat and hold none.
  An offer made from a message names it in `about`.
- Only `twitch` knows `ignore`. What such an account writes is `twitch.ignored`, so no other node has to look.

## Money

- Only `crates/agents` calls a model.
- A call is made only if its worst case fits under every limit. The worst case is on disk before the call, and the real cost
  replaces it after. There are no retries. A node makes its calls with a `Caller`, which does
  all of this. Only `session-runner` counts by itself, because a session goes on after the call that starts it.
- `claude.*` says that a call runs, what it is about and what it used. It never carries a prompt, an answer or a viewer's name.

## Add a feature

1. Add the topics and bodies to `wire`, with a schema and a golden frame.
2. Write a `Node` with its `Grant`. Put its decisions in a pure struct and test that. The hub makes a new one when it
   breaks, so what must outlive it goes in the closure that `start.rs` gives to `host`, or in a file.
3. A setting is for taste, and its default is what most streams want. A time limit, a rate or a size goes in `system.toml` with
   its range, and nowhere else. What follows from other values is worked out in `core/system.rs`. What guards a key or what
   viewers may see is a constant.
4. Name it twice: its table in `Config::features`, with what it needs, and its start in `start.rs`. The settings and their
   check go in a file in `config/`. If it needs a file or a program, look for that in `check.rs`.
5. Run the tests. They name what is still missing: its row in the node table, a setting in `pulse.example.toml`, its page
   with a link in `README.md`. If viewers see it, bring it on in `demo_script.rs` and add it to `Config::demo`. If viewers can
   use it, add it to `viewers::can`.
6. A new kind of event on Twitch is a `Happening` with its `Alert`. The compiler names who else has to know it,
   and `built_in.rs` needs its lines.
7. To speak, send an offer to the mouth. If it speaks as somebody, name its `who` in `Table::job`, and put `Who::turn` in the offer.
8. A new fact is its props in `wire/stage.rs`, and a line in each component that shows it. A new component is one folder, with what it
   shows and needs in `component.toml`, and a table in `world.toml`. A new effect is one file and an entry in `effects.toml`. A new theme is one file.
   [The world](../../docs/features/world.md#why) and [the overlay](../../docs/overlay.md#why) have their rules.

## Decided

Do not reopen these without the owner.

1. One mouth, one shared view, no private audio. There may be several personas, all alike.
2. Viewers act only through chat.
3. OBS does video, screen and camera capture, and transitions.
4. No accounts, cloud sync, admin page, installer, or database. The project before Pulse had 170 admin files for settings
   that nobody changed.
5. `pulse.toml` is read once. Live reload would make a second copy of the settings, which was the old project's most
   repeated bug.
6. Keys stay in `pulse.toml`. The owner wants one place to paste them.
7. Positions stay in `world.css` and in OBS, not in `pulse.toml`.
8. No parity with the project at the tag `legacy-final`. Read it for lessons and do not port it.
