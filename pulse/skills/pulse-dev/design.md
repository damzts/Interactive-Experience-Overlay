# Pulse: design

Pulse is a persona-driven interaction loop between a host, a live audience, and background AI.

This file is the contract. If the code and this file disagree, one of them is a bug. Fix the design first, then the
code. `design_drift.rs` compares the node and topic tables with the code, and checks that every table of `pulse.toml` has a
page and that no link leads nowhere. Nothing checks the prose, so change it in the same commit as the behavior.

## The loop

| From | To | How |
|---|---|---|
| Host | Persona | `!commands` in chat, or the mic. Only `host-gate` turns either into `host.cmd` |
| Audience | Persona | Chat. It is data and never a command. The first name in a message picks who answers |
| Audience | World | Votes. Only the counted result acts |
| Persona | Audience | One mouth: a caption, a picture, and a voice |
| Host | Audience | Live captions of the mic, from `host-caption` |
| Persona | Persona | A huddle about something that happened, from `huddle`. Anybody else who speaks ends the talk |
| Host | Background AI | `!digest`, `!talk`, `!huddle`, and `!session`, `!task` and `!round`, which need a code before they start unless `confirm = false` |
| Background AI | Host and audience | An offer to the mouth. No agent speaks or draws a line by itself, except the card of a session or a task |

## Words

- A **signal** is an immutable event `{n, at, topic, from, re?, root, depth, body}`. The hub stamps `n` and `from`. `re` is its cause.
- A **node** joins the hub, hears topics, and says topics. It names topics, never other nodes.
- A **sense** reports facts, a **mind** decides, an **agent** calls a model, and a **world** only shows.
- **The world** is the page, in the folder `world/`. What is seen in it has these names:

| Word | Is | Example | Where it lives |
|---|---|---|---|
| **Feature** | Something that the owner turns on. One table in `pulse.toml`, one page in `docs/features/` | `[world]`, `[vote]` | one file in `config/`, one page |
| **Prop** | One thing on screen for as long as something is true. A node owns it | the line, a bird, a sign, a window, a card | the hub's stage |
| **Kind** | How a prop is drawn | `line`, `bird`, `card` | one file in `world/kinds/` |
| **Effect** | Something with a name that anybody allowed can trigger, and that ends by itself | `rain`, `wind`, `static` | one entry in `world/effects.toml`, one file in `world/effects/` |
| **Place** | A named spot that props can sit on or hang from | `line`, `pole`, `vote-2` | the kind that draws it |
| **Area** | A part of the picture | `board`, `chat`, `sky` | `world/world.css` |
| **Theme** | Colours and fonts | `signal-ghost` | `world/themes/` |

"World node", "world feature", "widget" and "scene" are not used for any of these.

**Where does a new idea go?** Ask in this order:

1. Does the owner turn it on or set it up? It is a feature.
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
| `world-keeper` | Mind | `stage.put`, `stage.remove` | `world.ask`, `world.perch`, `world.flock`, `twitch.chat` (peek) | no line, no birds and no effects | (built) |
| `herald` | Mind | `world.ask`, `world.flock` | `twitch.event` | follows, subs and raids bring no effect | (built) |
| `vote` | Mind | `vote.soon`, `vote.open`, `vote.result`, `world.ask`, `world.perch`, `persona.offer.reply`, `stage.put`, `stage.remove` | `twitch.chat`, `host.cmd` | chat decides nothing | (built) |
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

| Topic | Published by | Consumed by | Status |
|---|---|---|---|
| `twitch.chat` | twitch | host-gate, viewer-gate, chat-digest, responder, chat-reader, chat-asker, chat-wall, vote, hints, world-keeper and huddle (metadata) | (built) |
| `twitch.ignored` | twitch | chat-wall | (built) |
| `twitch.event` | twitch | thanks, chat-digest, herald, huddle | (built) |
| `twitch.removed` | twitch | chat-digest, responder, chat-reader, chat-asker, chat-wall, mouth, desk | (built) |
| `stage.put/remove/clear` | minds | overlay | (built) |
| `host.cmd` | host-gate | mouth, chat-wall, chat-digest, chat-reader, chat-asker, responder, huddle, now, theme, vote, session-runner, task-runner | (built) |
| `host.now` | now | responder, chat-digest, huddle | (built) |
| `host.heard` | host-mic | host-gate, host-caption, chat-asker, huddle, session-runner and task-runner (metadata) | (built) |
| `host.hearing` | host-mic | host-caption, chat-asker and huddle (metadata) | (built) |
| `digest.ready/unavailable` | chat-digest | chat-asker, huddle, hints, anyone | (built) |
| `responder.thinking/asked/unavailable` | responder | presenter, desk, hints | (built) |
| `claude.start/thinking/done` | agents | backstage, desk | (built) |
| `persona.offer.attention/digest/reply/read/huddle/thought` | sources | mouth, chat-digest (replies) | (built) |
| `persona.speak/done` | mouth only | presenter, voice, responder, chat-digest, chat-asker, huddle, desk, session-runner, task-runner, sources | (built) |
| `cue.audio/stop` | voice | overlay, mouth, presenter | (built) |
| `vote.open` | vote | huddle | (built) |
| `vote.result` | vote | theme, chat-digest, huddle | (built) |
| `vote.soon` | vote | hints | (built) |
| `world.ask` | vote, host-gate, viewer-gate, idle, herald | world-keeper | (built) |
| `world.perch` | vote | world-keeper | (built) |
| `world.flock` | herald | world-keeper | (built) |
| `session.start/done/failed` | session-runner | huddle, anyone | (built) |
| `task.start/done/failed` | task-runner | huddle, anyone | (built) |
| `part.status` | twitch, voice, and the hub for a part that it starts again | the hub, for `/healthz` | (built) |
| `hub.join/leave` | hub | anyone | (later) |

Topics are `<origin>.<noun>[.<verb>]`. Node names are short kebab-case.

## Who owns what

| Fact | Owner | Survives a restart |
|---|---|---|
| The ordered log of signals | hub, in memory | no. Chat is never recorded |
| Which parts work, why not, and how often each stopped or was refused | hub, from joins and `part.status` | no |
| What is on screen, its order, and when it leaves | hub stage | no |
| What a node may say and hear | the node's `Grant`, or `[[pass]]` for a program outside the hub | yes |
| What the persona is saying, and what waits | `mouth` | no |
| Features, settings, keys, and who the host is | `pulse.toml`, read once at start | yes |
| Defaults of a setting | the Rust struct of its table | yes |
| What is on stream now | the last `host.now`, kept by the agents that use it | no |
| What was said to her lately, and her answers | `responder`, in memory | no |
| What the personas remember of earlier streams, sessions and tasks | The files in `cache/memory`, which the owner may edit. `chat-digest` writes them, and `session-runner` and `task-runner` add how each of theirs ended. `huddle` adds what each one ended in, once it is said. `responder` only reads them | yes |
| What the personas know of the newest session and the newest task | the runner of each, in `Known`, a handle that `responder` and `huddle` read | what is under way, not what ended |
| The owner's login on Twitch | `twitch`, in `cache/twitch-login.json` | yes |
| Who was already told as a new follower | `twitch`, in memory, the last 10,000 | no |
| A persona's name, other spellings of it, character, languages, pictures and voice | `[persona.<id>]` in `pulse.toml` | yes |
| Who is `main`, and what all personas share: `deny` and `media` | `[cast]` in `pulse.toml` | yes |
| Who has a job | `who` in the table of the feature, or of one kind of event. Without it, `main` | yes, but not whose turn it is |
| Who the host spoke to | `host-gate`, in `to` of `host.cmd` | no |
| Who says a line | the offer, in `persona`. Nobody named means `main` | no |
| Where things are on screen | `world/world.css` | yes |
| What a look is | `world/themes/`, and `world/world.css` for the plain one | yes |
| The open vote and who voted for what | `vote`, only until it closes | no |
| Which look is on | `theme`, which starts from `theme` in `pulse.toml` | the start, not a later change |
| Lines for when it is quiet, and those for subs, raids and follows that replace built-in ones: in which language, and who may say each | `phrasebook.toml` | yes |
| What went wrong in this run and the one before | `cache/pulse.log` and `cache/pulse.old.log`, without anybody's words | yes |
| What Claude used since the hub started, as shown to viewers | `backstage`, in memory | no |
| Which question has the window | `desk`, in memory | no |
| The session under way, and what sessions cost today | `session-runner`, in `cache/session.json` | yes |
| The task under way, and the pull request that the newest one opened | `task-runner`, in `cache/task.json` | yes |
| Which repository sessions and tasks work on | `[github]` in `pulse.toml` | yes |
| What recaps, replies and huddles cost in the last 24 hours | `Budget` of each, in `cache/spent-digest.json`, `cache/spent-responder.json` and `cache/spent-huddle.json` | yes |
| What all of them and sessions cost together, if `[claude]` has a limit | `Day`, which adds up those files and `cache/session.json` at start | no, it adds them up again |

`names` of a persona are other spellings that a recognizer writes for its name, not a second name. Only the mic uses them.

## Hub

1. `wire` and `core` have no async runtime and no network. The hub interprets only `stage.*` and `part.status`.
2. Built-in nodes and remote nodes use the same `Session` and the same pass check.
3. The hub carries no media and never calls a model.
4. A connection that resumes with another `epoch`, or from an `n` the log cannot answer, gets `reset` and a snapshot. It
   never gets a silent empty replay. A node that runs as its own program with `node::remote` joins again by itself, with
   the same wait as rule 8, and resumes. `on_reset` tells it that signals were missed.
5. Replay never contains `cue.*`. A snapshot replaces the replay of `stage.*` only.
6. A pass may `peek`. The node learns that a signal happened, and `body` is `null`.
7. Each connection has its own bounded queue, filtered before it fills. A page that falls behind gets a fresh snapshot. Any
   other node gets `nope lagged` and is closed.
8. A built-in node that lags, panics or fails is replaced by a new one, once its name, its programs and its props are
   gone. The wait before that is 1 second and doubles to 30, and a node that ran for 30 seconds starts at 1 again. It is
   never given up. The new node hears only what is said from then on. Only the first start stops the hub when it fails.
   `host-mic` fails when its recorder ends. The servers of the voices and of `[mic]` belong to no node, and are started again
   in the same way. So is the server of a voice that runs on but gave no clip for three lines in a row. Lines that were cut do not
   count, nor those with a clip from the cache, nor those from its first 30 seconds, when it may still load. That time doubles up
   to 5 minutes, and the wait to 30 seconds, until it makes a clip. The transcriber gets 30 seconds for a recording and a voice 15
   for a line.
9. The publisher is throttled, never the listener. A pass or a `Grant` without a `rate` may say 50 signals a second. `twitch`
   may say 300, so a raid of 100 messages a second reaches every node.
10. `re` must be one of the last 131,072 signals. Their root and depth are remembered long after their bodies have left
    the log, so a slow model can still answer. A chain deeper than 8, or more than 64 descendants of one cause
    in 10 seconds, is refused. A timer starts a new cause, so a source that reacts to `persona.done` must do it from
    `on_tick`.
11. Nodes measure every wait and length with `steady_ms`, which only goes forward. `unix_ms` is the PC's clock, for the
   spending of 24 hours and for times that people read.
12. `/healthz` lists every part since the start, the ones that are gone too, with the reason. A part says `part.status` when
    it stops or starts to work, not each time it fails. The reason never quotes anybody. No table shows it to viewers.

## Stage

- Only the owner of a prop may change or remove it. `stage.clear` removes the sender's props.
- `put` merges, and `null` unsets a key. `ttl_ms` makes the hub remove the prop. An absent `ttl_ms` keeps the deadline.
- A prop names an area: `sky`, `chat`, `persona`, `caption`, `board`, or `desk`. Only `sky` props choose their place.
- `chat-wall` draws on a timer, at most 3 new lines every 200 ms, so it stays under its rate in a raid. The newest `lines`
  messages wait their turn and older ones are never drawn. `!clear` drops those that wait too.
- Pictures load from `/media/` and `/cue/` on the hub, never from elsewhere.
- A `theme` prop is the look of the whole page, whatever its area, so the snapshot carries it to a page opened later. The
  hub accepts only the names in `stage::Theme`, because the name becomes part of an address.
- A prop kind is a file in `world/kinds/`, and no list has to know it. Add one only when a stream needs it.

## The world

The world is one feature. `world-keeper` owns all that is in it, and `herald` asks it for the effects of what happens on Twitch.
Votes, sessions and questions stay features of their own. They say what happened, and the world shows it.

- **Everything goes by its name.** A node says `kind: "bird"`, `on: "line"` or `effect: "rain"`. It never knows a file, a size or a
  position. The page finds the file by the name, and loads it when it is first used.
- A file in `world/kinds/` uses `kit.js`, `hang.js`, and at most the file of the prop that it falls back to. It asks for a place by name. If the place is not
  there, it draws in its own area, so nothing disappears.
- `hang.js` hangs a prop from a place: the cords, the swing, and the weight. What came later hangs below what is in its way, and
  never covers it.
- The caption makes the voice run along the line, because it is there for as long as she talks. A page that plays sound goes by the clip,
  which `loudness.js` reads apart from the sound, and any other by the letters. `voice` in `kit.js` says from where it comes, and the
  birds turn there.
- What is about the pole is bolted to it, in the strip below its box, where nothing hangs. The lamp and the dial are places like the
  line. `backstage` lights the lamp for as long as a call runs, and puts the meter on the dial, which shows the numbers for some
  seconds after each change. A session or a task is a card when it starts and when it ends. In between it is a `tag` on the pole. It is one prop
  that changes its kind, so the parcel that leaves and comes back is only drawing. Each of these is a card where there is no pole.
- The cards on the board hang as one, because `world.css` says which of them share a row. News is beside the pole, and a vote and
  the window are left of it. On a narrow canvas all of it is one column, and a card shows only its title and note during a vote.
- A line of chat under something that hangs is hidden, and it is back when that goes. The oldest lines are the first to go.
- The page decides nothing. How a line swings is drawing, and no node waits for it. Without `[world]` everything else looks as it
  does with it.
- Whatever moves has a signal as its cause, and an end. Chance decides where a bird sits, never whether something happens. When
  nothing moves, the page draws no frame. Large parts change less than three times a second, because faster flashes can harm viewers.
- `world-keeper` learns that a message came, and nothing about it. A node that knows more can answer the message with
  `world.perch` and the name of a place, and the bird of that message goes there. If the place is full or gone, it sits on the line. There are 12 birds
  for messages at most, and one moves at most every 200 ms.
- A raid is a flock. `herald` says only how many came, and `world-keeper` lets in 24 birds at most besides those of the messages. They
  land one after the other, those who find no room fly by, and the line sags under what sits on it.

These are the rules for effects:

- `world/effects.toml` is the one list of them: name, words in English and Spanish, how long it lasts, the least time before it comes
  again, and who may trigger it. So a new effect is one entry there and one file in `world/effects/`. It needs no new node, table,
  command or line of Rust, because `vote`, `host-gate`, `herald` and `world-keeper` take what they need from there. A test checks that each
  name has its file, and each file its name.
- A trigger names an effect, an effect names no trigger, and an effect file imports no other. All triggers say the same signal,
  `world.ask`. Only `world-keeper` decides whether it happens.
- One long effect at a time. A short one may pass over it. What does not fit is dropped and never waits, so an effect always comes
  right after its cause. What chat chose always happens, and ends the one that is on.
- What happens on Twitch is a trigger like the others, named as in `[events]`. It brings every effect that has it in `by`, and
  no name goes with it. What comes often is small and short, and only what is rare crosses the picture.
- Viewers bring an effect with `!effect <name>`, and no effect is open to them until the owner puts `viewer` in its `by`. Of what they
  type, `viewer-gate` lets only a name of the list through. After the end of what one viewer brought, all of them wait together for
  `viewers_rest_seconds`, besides the rest of the effect itself. They end nothing, and a long effect of theirs ends for anybody else's.
- A persona brings an effect only with a line of `phrasebook.toml` that names it, at the moment when she says it. The owner wrote the
  line, so no text of chat can choose. No model chooses an effect.
- When its strength is 0, an effect has undone all that it did outside its own element. A test checks it for every file.
- `[world]` may turn an effect off, and change who may trigger it, how long it lasts and rests, and with `least` how big an event
  must be. A name that does not exist stops the start.

## Windows

The project before Pulse had a desktop of windows, and it is the part that went wrong. These rules are its lessons.

- A window is open because of something in the loop, and for as long as that lasts. Nothing opens one by chance, by a timer
  or to fill silence. The only cause today is a viewer's question that `responder` has taken.
- `desk` alone opens and closes them. A window is an ordinary prop: no focus, no order, no minimising, and no state in the page.
- The page reports nothing back, and no node waits for a movement. A page that is closed, slow or opened later changes
  nothing for the others.
- Every window has an end that does not depend on another part: the hub takes it down after 60 seconds of waiting, or 45 of
  speaking, if its real end was missed.
- There is one at a time. A question that comes meanwhile gets no window, and never waits for one. It is answered all the same.
- There is one kind of window, a frame with text. It is not an app: no content of its own, no code for a type, and no
  look apart from the theme. Before a second cause is added, it must fit in this frame.
- The answer is in the caption and not in the window. With `[desk]`, a viewer's question has no card on the board either.
- Her cursor is decoration that the page makes up from where things are on the page. It clicks nothing. If the message is not
  on screen, it goes straight to the window.
- What a moderator removes is blanked before the window closes, so that nobody reads it during the movement. `desk` may
  hear of a removal before it hears of the question, so `responder` ends the question too, in the right order.
- After a window closes, no other opens for `cooldown_seconds`, which is 0 unless the owner sets it. A question in that time
  is answered without one. The window hangs from the line. Without the line its place is in `world.css`, or in OBS with
  `?area=desk`.

## Security

- Closed by default. `--dev-open` needs a loopback address.
- `/ws` refuses an `Origin` that is not the hub's own. Every page and file, `/healthz` too, refuses a foreign `Host`.
- The page fetches a single-use pass that can say nothing. No key is in the OBS address.
- At most one node may say each topic in `lint::RESERVED`. Otherwise the hub refuses to start.
- Keys and the login on Twitch are of type `Secret`, which prints as `***`. An error in `pulse.toml` gives the line number, not the text.
- The host is known by Twitch `user_id` or broadcaster badge, never by login.

## Persona

- A source chooses a kind, never a priority. The kind is in the topic, so a node can offer only the kinds in its `Grant`.
- The mouth says one line at a time, highest kind first: `attention`, `digest`, `reply`, `read`, `huddle`, `thought`. The last two never wait in line. It drops a line
  and never rewrites it. `!shush` is the only thing that cuts one.
- `thanks` offers `attention`, the only kind without a gap that it would share with chat. In exchange it has one line
  waiting or playing at a time, and joins whatever happens meanwhile into the next. The biggest news decides who says it.
- What is off or too small in `[events.<kind>]` is forgotten when it comes in, so it is in no line at all.
- Names of Twitch emotes are shown on the wall, and never read, answered or sent to a model.
- `denied` in `text.rs` of `core` is the only code that compares with `deny`. Letter case, spaces and invisible characters make
  no difference to it. It matches whole words, and a `*` at an end of an
  entry lets the word go on there. A name has no spaces, so only `*word*` finds a word inside one.
- `twitch` asks Twitch for an answer after 45 seconds without a word, and connects again if none comes in 10.
- Follows are not in chat. With `client_id`, `twitch` hears of them over a second connection, EventSub, with a login that may
  only read who follows. Without it there is no login. Chat works the same either way.
- The owner approves the login on Twitch's page, and only the channel's own account counts, because viewers may see the code.
- Twitch takes a refresh token once. So the file first says that a renewal has begun, then the old token is spent, and the new
  login is written before anything uses it. A crash in between may lose the login. The hub then says why and asks for a new one.
- What an account under `ignore` writes is said as `twitch.ignored`, which only `chat-wall` hears, and what else it does is not said
  at all. So `twitch` is the only node that knows the list, and a new node cannot forget to look at it. The host is never ignored.
- Twitch may send a message twice, so its id counts once. Whoever follows again in the same run of the hub is not told again.
- More than 5 followers in a second are a crowd, as follow bots bring. It is one `twitch.event` with a number, said when
  nobody has come for 5 seconds, or after a minute. So it is one line, and chat keeps its place in the queue.
- What happens while the connection for follows is away is lost, because Twitch does not repeat it.
- `twitch` leaves out the single gifts of a gift bomb. The summary tells the same, and 100 of them would use up its rate.
- `chat-asker` puts a question from the recap to the host once, when nobody is talking, and credits the viewer if the host
  then speaks or types. It learns that the host spoke, not what was said.
- All personas are alike. Each has a table `[persona.<id>]` with the same keys, and no code names one of them. They are data,
  not nodes: all of them share one mouth, one `responder`, one spend cap, one memory of the last exchanges, `deny` and
  `media`. So two of them never talk at once, and another one costs nothing until somebody calls it.
- `main` is only who gets what names nobody: a line of the host, and a job without a `who`. A persona without a voice also
  sounds like `main`.
- Any persona can have any job. A feature that speaks as somebody has `who`, a list of ids that take turns. Recaps,
  chat's questions, read-outs, idle lines, thanks, votes, and news of sessions and tasks have one. If the host names somebody, that one does
  it. What belongs together stays with one persona: a question and its credit, a vote and its result, a whole session.
- What is written as a persona is written as the one who says it. A recap tells that one's own words from the others'.
- Every text of Pulse that is said or shown has an English and a Spanish version, next to each other in a `match` on `Language`.
  What a persona says is in its own language, and what is shown and is nobody's line, like a card, in that of `main`. The first
  of the `languages` that is one of the two decides, and without one it is English. `Language` in `core` is the only code that
  reads those names. The hub's window, the log and `--check` are in English.
- `phrasebook.toml` has one kind of entry. Without an `event` it is for when it is quiet. A persona says only lines in one of
  its `languages` that are for it, and never another's. In `[idle]` the turn goes on to somebody who has a line that has rested.
- Built-in lines fill what the file leaves open for an event, by language and by persona. So whoever speaks always has one.
- One line gets one answer, from whoever is named first. A name at the start of what the host says goes before one at the
  end. `host-gate` alone decides who the host meant, so the responder does not look for names in it again.
- `host-gate` gets the names of effects and agents as data, and names none in its code. When an agent's name follows, it also
  takes "session" misheard.
- A persona is told who else is there and what they answered lately. No persona hears another one speak and answers by
  itself, because that is a loop that costs money.
- `huddle` has one call write a whole huddle, and offers each line when the one before has ended. Something that happened starts
  one, or the host, and never a timer. Any other line, the host's voice, a command or a vote that opens ends the talk. What it ends
  in stands alone, so that is still said later. `!shush` drops all of it.
- A huddle names the notes that it builds on by their number, and Pulse checks that against what it sent. A huddle that names none,
  tells a number that no note has, repeats an earlier idea, or has one unfit line is dropped whole. Earlier ideas are sent as what
  not to repeat, and never as notes to build on.
- What a huddle ends in is remembered with `[idea]` or `[question]` once it is said, with whoever is behind its notes. So it goes
  with a message that a moderator removes.
- A line that answers a `host.cmd` was asked for by the host. It skips the gaps between lines and the check for a line said
  a moment ago, and keeps the rest: `deny`, length, a full queue and age. The mouth knows it by its `re`, not by its
  source. `!say` is one of these.
- A message whose read-out was refused stays with `chat-reader`, so `!read` finds it.
- `twitch.removed` is what a moderator took away: a message, all of one viewer, or the whole chat. Every node that holds chat
  forgets it. An offer made from a message names it in `about`, so the mouth can drop the line while it waits. A line that
  is being said goes on.
- A message that speaks to her ends in a line or in one reason in the log. A reason never quotes anyone. A log line with
  somebody's words in it has the target `pulse_link::PRIVATE`, which keeps it out of the file.
- Every `persona.speak` ends in one `persona.done`. A mouth that was started again ends the line that the one before it
  left open, as `dropped` because of `restart`. Lines that were waiting are lost.
- The mouth paces on the length of the clip that `voice` reports. Without a clip it uses an estimate from the text.
- Text from chat or from a model is cleaned in the node that offers it: links and mentions out, length capped, and `deny`
  applied. Phrasebook lines are the host's and need no cleaning.
- A clip that is not ready when its line ends is not played.
- Clips are kept in `cache/voice`, and used again for the same line. At start the oldest go until 200 MB are left.
- A clip is as loud as its program made it. The `volume` that the owner set goes with `cue.audio`, and the page plays the clip with
  it. So a new volume needs no new clip.
- `voice` and `host-mic` run programs named in the config, so an engine can be replaced without a code change.
- A recorder may cut a sentence, so that captions keep up. `host.heard` with `more` is only shown. The last one has the rest
  in `before`, and only then does `host-gate` act, once.
- An open mic acts only on a line that starts or ends with a persona's name or one of its `names`. With `needs_name = false`, a
  line without one is for `main`. A held key never needs a name.

## Votes

- A vote counts only a message that is nothing but `!` and the number of an answer, sent while the vote is open.
- It counts each `user_id` once, with the last answer. Below `min_voters` nobody wins and no `vote.result` is said.
- No text of a viewer reaches the signs, the result or the persona. The signs change at most twice a second.
- The question and each answer are props of their own, so a bird can sit on an answer, which is a place. The number on the sign is
  the count, and the birds are not. A message sends its bird there only if it changed the count.
- The weathers are the effects that a vote may trigger, in the order of the list. The winning theme stays until the next vote or `!theme`.
- The signs are in the language of `main`, and a line in that of whoever says it.
- `vote.soon` comes one to two minutes before a vote opens by itself, and only if enough people will still count as there
  by then. So what viewers are told comes true. A vote that the host starts has no notice.

## Hints

- `hints` tells viewers one thing that they can do, on a card, when chat is active. `crowd.rs` measures that for `vote` too.
- `viewers::can` is the list of those things. It has only what is turned on and works without a command from the host. A
  feature that viewers can use adds itself there.
- What said that it is unavailable, for example because its cap is reached, is not hinted at for 15 minutes.
- When the next vote comes, only `vote` knows. `hints` hears of it in `vote.soon`, and shows it at once.
- A hint is last on the board, and hidden while a vote, a session or a task is there, because not every theme has room for both.
  `world.css` does that, so `hints` does not know of it. A hint that nobody saw comes again in its turn.
- The texts are in `hints.rs`, in the languages of `main`, as `Language` below says.

## Models

- Only `crates/agents` calls a model, with the key under `[claude]`.
- The owner's `character` goes first in the system prompt. The rules on data, links, insults, personal details and length
  are in code and follow it. They never ask for a tone, because that is the character's.
- Chat goes to a model as a JSON string inside tags in the user message, never in the system prompt and never with names.
  The recap numbers the messages, and the number of a question becomes a name again only inside `chat-digest`.
- The model picks one of the moods in `persona::Mood` with each reply and recap. Any other answer is neutral.
- `responder` sends the last few exchanges with each request, as data like the chat. They are bounded in count, bytes and
  age. One counts once the mouth starts to say it. When a viewer is answered, the host's words are left out.
- What the host says is on goes with each request as data, not in the system prompt.
- The long memory is text files, one for each day, and `always.md`. They are read for each request, so there is no second copy
  that an edit could disagree with. No line stops anything: what is no note counts as the owner's words. Pulse only adds at the
  end of a file, except to take away what a moderator removed.
- A note must pass one question: would somebody ask about it next week, or would it change what a persona says? What Pulse sees
  itself costs nothing. A recap adds three at most, and none is a good answer. It holds no message and no name from chat.
- Each note says where it is from, in one word that whoever keeps it brings along. The memory knows only `chat` by name. A recap
  gives the numbers of the messages behind a note, and Pulse alone decides from them: with a message from chat it is `chat`, and
  needs two different viewers, and only words of the host make it `host`. What a persona answered is never a source.
- A day that is over is tidied up by one call, and its headline marks it as done. The model says from which notes each line is made.
  Pulse works out the source from them, so a line with chat behind it stays `chat`, and a headline with chat behind it is not
  used. The owner's lines are kept word for word, and an answer that comes after somebody changed the files is thrown away.
  A full day and `!tidy` take the day so far in the same way, but give it no headline, so it still ends at its hour. `!tidy` needs
  four notes that were not there after the last call for that day.
- Notes of earlier days are found by words and dates, without a model or an index. A question that clearly asks about before gets at
  most 20 of them, or 4,000 bytes, with the request. For the others `responder` gives the model one tool, `recall`, which may
  be used once and only reads. The time limit covers both calls, and so does the worst case.
- Only the host adds to the host's part of `always.md`, by hand or with `!remember`. It may be refused, and she says why. `!forget`
  with a day deletes that one file, and with words that are no single day nothing.
- Who is behind a note is in memory, never in the file. When a moderator removes one of the messages, the note goes too. After a
  restart nobody knows any more.
- A request has at most 8,000 characters of it, however many days there are: `always.md`, today, and a line for each of the last
  seven days with notes. It goes as data in the user message, and passes `deny` when it is written and again when it is used.
- A recap covers what the host said to her only if captions show it to viewers, because she may repeat it. One made while
  a message in it was removed is not remembered.
- A call is made only if its worst case fits under the cap. There are no retries. When a model declines, the API may ask
  one more, and both are paid for. The worst case and the cost count both.
- `max_usd` of `[digest]`, `[responder]` and `[huddle]`, and `max_usd_per_day` of `[session]`, count the last 24 hours and survive a
  restart. The worst case is on disk before the call, and the real cost replaces it after. So a call that a crash cut off
  counts in full. A damaged file counts as the whole limit, and a missing one as nothing.
  A request that never connected costs nothing.
- `max_usd_per_day` of `[claude]` is for all of these together, and the limit of each holds too. One lock covers the check of both and
  what is set aside, so calls at the same time cannot pass it together. A session gets what is left, and all of that counts as
  spent until it ends. The files of features that are off count too.
- The host's answer and one viewer's reply are made side by side, so the host never waits for a viewer. Both must fit under
  the cap. A reply has 5 seconds with Haiku, or 10 in all once it has
  looked something up, and 20 with the other models. Other calls have 60. One that is given up on
  counts at its worst case. A viewer whose call failed may ask again at once. The log says how long each call took.
- `claude.*` says that a call runs, what the model is thinking about, and what it used. It never carries a prompt, an
  answer or a viewer's name. A title is a status line that the API writes, and it is cleaned like any other model text.
- Usage on screen, money included, is the owner's choice. Only the `[backstage]` table shows it, and nothing does without it.
  A persona may still say what a session cost.
- Titles need a streamed request and a beta, so they are asked for only when something will show them: `[backstage]`, or
  `[desk]` for a viewer's question.
- When a moderator removes what a call is about, its titles leave the screen and no more come.

## Sessions and tasks

The host hands both to Claude, for the repository in `[github]`. A **session** runs on the API key, in Anthropic's cloud, by an
agent from `[session.agents]`. A **task** runs on the owner's Claude subscription, by the routine that they made with the prompt
in `task-routine.md`. The word that the host uses decides. Neither moves to the other, and neither knows the other: they share
`job.rs`, `private.rs`, `Known` and `Codes`.

Of both:

- It sees nothing of the host's computer. One of each runs at a time, and both may run at once.
- It starts only after the host repeats a code that is printed in the hub's window. With `confirm = false` the owner gives
  that up. A code for one is no wrong try for the other.
- She repeats the goal when it is ready and when it starts, so the host hears a mishearing early.
- Before the first one Pulse looks on GitHub whether the token is accepted, `base` exists and GitHub protects it. If one of the
  first two is missing, nothing starts. If only the protection is, she warns once. If GitHub cannot be asked, it goes on.
- What came of `!confirm` and `!cancel` is said in answer to that command, so the mouth never drops it as too much
  at once. `!cancel` stops what it names, and both if it names neither.
- Claude never asks. It decides, and says in the pull request what it chose. So only what it opened needs the host.
- A huddle may end in a bet, and only on what Pulse can count at that moment: a raid, new followers, messages in chat, or how the job
  under way ends. `bet.rs` writes what is said of it, so what they bet is what is checked, and no model says who won. One bet is open
  at a time, and a restart forgets it. The winner tells the loser, and `[bet]` in the memory is a fact like any other.
- An idea of the personas may come from chat. So a job made from one always says its words and waits for its code, also with
  `confirm = false`, and Pulse reads no issue for it. Words count as an idea if they repeat one that is remembered, or if they came
  by the mic and a persona has just said them. `Goal` knows whose words it has and keeps that whoever answers for a name. Only
  `Waiting` makes the `Cleared` that a runner needs to start, for the right code or for the host's own words without `confirm`.
- "Do that one" is the newest idea in the notes of today. `session-runner` reads it there, so what was forgotten or removed by a
  moderator cannot be handed over.
- It may not read issues, because strangers write them. The one exception is an issue that the host names, as in "do issue 127".
  Pulse reads that one and hands over its text, marked as the text of an issue. It still cannot read any other.
- Pulse takes an issue only if the account that owns the repository wrote it, and if nobody else ever edited, renamed or moved it.
  GitHub's ids decide, never the text. What GitHub does not tell counts as no, and then nothing starts. It never asks for comments,
  and refuses a pull request, a second issue, and more than 16,000 characters.
- The issue is read once, before the code is drawn. So the hub's window shows exactly what Claude gets, and a later edit changes
  nothing. Viewers and personas get its number and title through `private.rs`, and never its text.
- Viewers get the goal, one sentence for the result, and the whole report, which scrolls on the card. With
  `full_report = false` the report stays in the hub's window, and with `on_stream = false` all of it.
- Whatever Claude or the host wrote about it reaches viewers and personas only through `private.rs`. It hides secrets
  and personal details by pattern, and leaves out links and what `deny` forbids.
- Every persona knows the newest of each: the goal, the time, where it stands, and the report. It goes as data with each answer
  and scene, and whoever asks may hear it. `!forget` clears what has ended. With `on_stream = false` they know neither goal nor
  report.
- How it ended is a note in the long memory. That holds only the goal and the line that viewers got, and nothing if they may not
  see the goal. It needs `remember` under `[digest]`.
- A look at it that fails says nothing about it, so it never ends one. After six in a row she says that she cannot follow it, and
  the card says so too.
- Branch protection on GitHub is what keeps it off the main branches. Its instructions alone do not.

Of a session:

- If nobody fits, she asks who should do it. For five minutes the name of an agent alone is the answer.
- What it needs in the owner's account is made once and reused. If the API refuses a start, Pulse looks whether any
  of it was deleted, makes that again, and tries once more. The key of another workspace is the same case.
- A start that got no answer may have worked, so Pulse looks for it by its title. If it finds none, the whole limit counts. Only
  an error from the API, or a connection that was never made, counts as nothing.
- The spend limits hold with and without a code. One that Pulse cannot follow after a restart counts its whole limit.
- If viewers may follow Claude, the card and the tag also show the kind of step the agent is on and how much of the limit is
  used, and each session ends in one `claude.done`. The kinds are a fixed list of words in `cloud.rs`. The names of tools,
  commands and files come from the report alone, never from a step. This holds with `on_stream = false` too.
- The personas also know who does it, the kind of step, and what the API says it cost.

Of a task:

- It has no agents. What the host says goes to Claude word for word, after `instructions`.
- Nothing says how it goes. It is done when a pull request or issue with its id is on GitHub, and failed after two hours
  without one. Only Claude knows the id before that, so the oldest one counts, and its title is the sentence for viewers.
  `!cancel` only stops following it.
- It has no limit in dollars, so it says no `claude.done`. With usage credits turned on, Claude can charge for it all the same,
  and Pulse cannot see it. What it may open, that it must not merge, and that it must not read issues are only instructions.

## Overlay

- The page publishes nothing, so any number may run. `reduce(state, frame)` is pure.
- Only a page in OBS that shows `persona`, or one opened with `?audio`, plays sound. Two such pages both play.
- What goes wrong in the page is an error in the browser, once for each thing, because OBS writes nothing less to its log.
  If a persona has a voice, the hub warns when no page that plays sound has been connected for 30 seconds.
- Plain ES modules, with no bundler and no framework. The core has at most 1,000 lines, and each file in `kinds/` and `effects/` 150.
  A test checks both limits.
- A theme is one file in `world/themes/` that sets the properties under `:root` in `world.css`, and nothing else. Its text
  needs a dark outline, because any game may be behind it. It loads nothing, and its fonts come with Windows.
- A picture is there only while its persona talks or works on an answer. While she works on it she looks in from the edge, and she
  steps out to talk. `responder.thinking` starts that, and her line, a `responder.unavailable` or 60 seconds end it. The hub takes the prop away, and the page fades it out for 1.5 seconds.
- Sizes are in `--u`, one hundredth of the canvas height, so every canvas shows the same picture.

## Demo

- `pulse --demo` runs the usual nodes on `Config::demo`, which has no table of a part that reaches outside, runs a program or writes
  a file. So none of them starts, whatever is in `pulse.toml`. Only the address and the look of the owner's file are left.
- `demo` stands in for those parts and says what they would say. A test runs three rounds and names all that has to come on in each.
- It says `stage.put` only for the card and the tag of a job, because the runner that says it would start one. The code that draws them
  is `News`, the runner's own.
- A round is a table of times in `demo_script.rs`, two minutes long, without chance. Nothing in it is from a real chat.

## Add a feature

1. Add the topics and bodies to `wire`, with a schema and a golden frame.
2. Write a `Node` with its `Grant`. Put its decisions in a pure struct and test that. The hub makes a new one when it
   breaks, so what must outlive it goes in the closure that `start.rs` gives to `host`, or in a file.
3. A setting is for taste: how often she does something, how long it stays, what it costs, who she is. What keeps the parts
   safe or in step, like a time limit or a rate, is a constant in the code. The default is what most streams want.
4. Name it twice: its table in `Config::features`, with what it needs, and its start in `start.rs`. The settings and their
   check go in a file in `config/`. If it needs a file or a program, look for that in `check.rs`, which is `pulse --check`.
5. Run the tests. They name what is still missing: its row in the node table, a setting in `pulse.example.toml`, its page in
   `docs/features/` with a link in `README.md`, a command in `docs/commands.md`. A page has the same headings as the others.
   If viewers see the feature, bring it on in `demo_script.rs`, and add it to `Config::demo`.
6. For a new prop kind, add one file in `world/kinds/`. A place is a kind that calls `offer` of `kit.js`.
7. For a new effect, add one entry in `world/effects.toml` and one file in `world/effects/`.
8. To speak, send an offer to the mouth. If it speaks as somebody, give its table a `who`, name it in `Table::job`, and put
   `Who::turn` in the offer.
9. For a new look, add one file in `world/themes/` and its name in `stage::Theme`.

## Decided

Do not reopen these without the owner.

1. One mouth, one shared view, no private audio. There may be several personas, all alike. One is `main` and gets what names nobody.
2. Viewers act only through chat.
3. OBS does video, screen and camera capture, scenes, and transitions.
4. No accounts, cloud sync, admin page, installer, or database. The project before Pulse had 170 admin files for settings
   that nobody changed.
5. `pulse.toml` is read once. Live reload would make a second copy of the settings, which was the old project's most
   repeated bug.
6. Keys stay in `pulse.toml`. The owner wants one place to paste them.
7. Positions stay in `world.css` and in OBS, not in `pulse.toml`.
8. No parity with the project at the tag `legacy-final`. Read it for lessons and do not port it.
