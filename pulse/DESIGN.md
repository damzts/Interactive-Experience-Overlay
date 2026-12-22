# Pulse: design

Status legend: `(built)` exists in `crates/` or `face/`; `(planned M#)` is scheduled in
`PLAN.md`; `(later)` is direction only. `DESIGN.v2.md` is the contract for the first
build; where the two differ, it wins.

## 1. Concept

Pulse is a **persona-driven interaction loop** between a live audience, a host and
background AI work, built as an **event-driven system on a single message bus**.

The host is one person streaming. Pulse gives them a crew: independent, optional
components that sense the audience, reason about it, and answer through one on-screen
character, the **persona**. What the crew says and shows is public; there is no
private channel.

The guiding metaphor is *the Wired* from *Serial Experiments Lain*: a shared world
whose inhabitants (components, and the audience through their chat) leave traffic and
traces. The product should feel like a living network, not a dashboard.

| World | System |
|---|---|
| The world | The running system: hub plus every connected node |
| Its medium | The **hub**, a pub/sub bus with an ordered log |
| Residents | **Nodes**: processes that publish and subscribe |
| A window onto it | The **overlay**, a read-only *view* of derived state |
| Its memory | The signal log (an append-only event log) |
| What is on screen now | The **stage**, a materialized view of the log |
| The most visible resident | The **persona** |

## 2. Architecture

### Bus and nodes

The **hub** is a topic-based publish/subscribe broker. A **signal** is an immutable
event: `{n, at, topic, from, re?, body}`. `n` is a global sequence number, `from` is
stamped by the hub (never self-reported), and `re` points to the signal being replied
to, so any conversation is a causal chain you can follow in the log.

A **node** is any client that connects, declares what it subscribes to, and publishes.
Nodes follow the **actor model**: no shared memory, no imports between them, only
messages. Their coupling is the topic name and the body schema in `pulse-wire`.

Nodes have one of three roles:

- **Sense**: translates the outside world into facts (`twitch.chat`).
- **Mind**: consumes facts, publishes decisions or state changes. Some Minds call a
  model; those are called **agents**.
- **Face**: renders state and publishes nothing (the overlay).

Facts and intents are kept separate: senses say what happened, minds say what should
happen, faces only display.

### Capabilities

Each node holds a **pass**: an allow-list of topics it may publish and subscribe to,
enforced by the hub. This is capability-based security. Trust is granted at one place
only: the **host gate** is the sole publisher of `host.cmd`, and it emits one only when
the Twitch-verified sender matches the host's login. Chat from anyone else is data,
never a command.

### State

State has exactly one owner each, and nothing is mirrored:

| State | Owner |
|---|---|
| What is visible (props) | the **stage** |
| What the persona says | the **mouth** |
| Pending requests for the host's attention | the **doorman** |

The stage is a *projection* of `stage.put/remove/clear` signals: props are persistent
and may carry a TTL; a **cue** (`cue.audio`) is a one-shot event that late joiners miss.
Because the overlay only projects, a second view (alternate layout, debug view) is just
another subscriber.

### Absence is normal

Publishing to a topic nobody subscribes to is valid. Every node is optional and
degrades gracefully, which keeps the system loosely coupled and independently testable.

| Node | Role | Publishes | Subscribes | If absent | Status |
|---|---|---|---|---|---|
| `twitch` | Sense | `twitch.**` | none | no chat | (built) |
| `host-gate` | Mind | `host.cmd` | `twitch.chat`, `host.heard` | no commands | (built) |
| `chat-digest` | Agent | `digest.ready`, `digest.unavailable`, `persona.offer.digest` | `twitch.chat`, `host.cmd` | no summaries | (built) |
| `responder` | Agent | `persona.offer.reply`, `responder.unavailable` | `twitch.chat`, `host.cmd` | persona doesn't answer chat | (built) |
| `chat-reader` | Mind | `persona.offer.read` | `twitch.chat`, `host.cmd`, `persona.speak`, `persona.done` | persona doesn't read chat | (built) |
| `idle` | Mind | `persona.offer.thought` | `persona.speak`, `persona.done` | silent when quiet | (built) |
| `recorder` | Sense | none | `**` | no replay | (built) |
| `mouth` | Mind | `persona.speak`, `persona.done` | `persona.offer.*`, `host.cmd`, `persona.speak`, `cue.audio` | persona is mute | (built) |
| `presenter` | Mind | `stage.put`, `stage.remove` | `persona.speak`, `persona.done`, `cue.audio` | audio only | (built) |
| `voice` | Mind | `cue.audio`, `cue.stop` | `persona.speak`, `persona.done` | captions only | (built) |
| `ambiance` | Mind | `stage.put` | `persona.speak`, `persona.done`, `twitch.chat` (peek) | still world | (built) |
| `lens` | Mind | `stage.put` | `twitch.chat` (peek) | static world | (built) |
| `errand-runner` | Agent | `persona.offer.attention`, `errand.*` | `host.cmd` | no errands | (built) |
| `doorman` | Mind | `attention.*`, offer (`attention`) | `errand.*.need`, `host.cmd` | one errand at a time | (later) |
| `chat-wall` | Mind | `stage.put`, `stage.remove`, `stage.clear` | `twitch.chat`, `host.cmd` | no wall | (built) |
| `overlay` | Face | none | `stage.**`, `cue.audio` | nothing visible | (built) |
| `host-mic` | Sense | `host.heard` | none | host types instead | (built) |

A node names signals, never other nodes.

### Wire protocol

One WebSocket at `/ws`, JSON frames tagged by `t`.

- Node → hub: `join {v, who, key?, hear[], resume?, stage?}`, `say {topic, body, re?, ref?}`
- Hub → node: `ready`, `stage`, `signal`, `ack`, `nope {code, why}`

The hub guarantees: verified `from`; delivery filtered by subscription and pass; a stage
snapshot on join instead of replay; reply chains longer than 8 hops are refused (this
breaks agent-to-agent echo loops); slow consumers are dropped with `lagged` and may
rejoin with `resume`. `cue.*` is live-only, `hub.join`/`hub.leave` are emitted by the
hub, and a pass may grant **metadata-only** subscription, where the hub strips `body`
before delivery.

## 3. The persona and its single mouth

A **persona** is configuration, not a process: name, voice, avatar, personality prompt
and a **phrasebook** (host-written phrases tagged by mood). One persona exists today,
but its id is part of the topic names so more can be added without a protocol change.

Everything the persona says goes through one **mouth**, which works like a
**priority scheduler in front of a single output device**. Producers are decoupled from
rendering:

```
 sources ──offer──► MOUTH ──speak──► presenter ─► stage.put ─► overlay
 (ambiance, responder,   │         └► voice ─────► cue.audio ─► overlay
  chat-reader, digest,   └──done──► back to sources
  doorman)
```

- **Offer** `{text, kind, mood?}` is a proposal. Sources choose a *kind*, never a
  priority. The mouth may speak or drop it.
- **Speak** is the commit. **Done** `{line, outcome: spoken|dropped, why?}` is the
  acknowledgement, correlated with `re`, so a source can sequence or back off.
- **Kinds, highest priority first:** `attention`, `digest`, `reply`, `read`, `thought`.

The mouth owns all speech policy in one place: a single line at a time, never cut
mid-word; priority queueing by kind; a maximum age per kind, after which a line is
discarded; per-kind and per-source rate limits; de-duplication. `thought` lines are
*best-effort filler*: they play only in silence and are dropped rather than queued.

Renderers are independent consumers of `speak`. The **presenter** styles output by
kind (a thought is a drifting fragment, a reply a speech bubble) and chooses the avatar
state from the mood. The **voice** runs local TTS and publishes a cue; clips are cached
on disk by (voice, text), and the phrasebook is pre-rendered at start-up so thoughts
play with no synthesis latency. Captions appear before audio for dynamic lines.

Persona style is applied at the source (model sources use the persona prompt, the
phrasebook is already in voice); the mouth never rewrites text. New ways to speak are
therefore new sources, with no change to the mouth or renderers.

## 4. The living world

Two nodes make the world look alive without exposing anything.

**Ambiance** is the world's autonomous behaviour, so its randomness lives in one place.
It runs a slow, seeded cycle of **world mood** (calm, busy, glitchy) that sets how often
things happen. It picks phrases from the phrasebook, weighted by mood tag and with a
cooldown against repeats, and offers them as `thought` lines. It spawns ambient props
(`amb-*`, with TTL) and paces itself by watching `speak`/`done` and the *rate* of chat
and errand traffic. The seed is logged, so a moment can be replayed. Thoughts are
pre-written and never generated live, so they need no content filter.

**Lens** turns traffic into visuals. It subscribes to signal *metadata* only (topic,
sender, rate) and publishes abstract props: pulses, trails, presences. Because the hub
strips bodies for it, the lens cannot leak content even by mistake. Node
join and leave events are shown as arrivals and departures. Raw content reaches the
screen only when a node deliberately publishes it on a public topic.

Aesthetic: layered translucent windows, text fragments, static and glitch, a quiet
hum, a soft retro-network feel, with the persona inside the world rather than on top.

## 5. Behaviors

**Host commands.** The host types a `!command` in their own chat. `twitch` publishes
`twitch.chat` with the user set by Twitch. `host-gate` checks the login and prefix and
publishes `host.cmd {cmd, args}` with `re` to the chat signal. Voice input follows the
same path: `host-mic` runs local speech-to-text and publishes `host.heard`, which the
gate treats as host chat.

**Chat digest.** `chat-digest` keeps a ring buffer of recent chat. A configurable
trigger (`!digest`, a timer, or a message count, alone or combined) samples a window,
removes spam and duplicates, caps tokens, and calls a small model with chat embedded as
a delimited data block, never as instructions. It publishes `digest.ready {summary,
questions[], covers}` as a fact for anyone, and offers a persona-voiced `digest` line to
the mouth. Without a model key it publishes `digest.unavailable`.

**Replies and reading.** `responder` (model-backed) decides what is worth answering and
offers a `reply`. `chat-reader` (rule-based: `!read`, subscribers, every Nth message)
offers a `read`. They are unaware of each other; the mouth arbitrates.

**Errands.** An errand is a job the persona hands to a Claude agent in Anthropic's cloud
(Managed Agents), which works on a clone of one GitHub repository and opens a pull request
or an issue. It sees nothing of the streamer's computer.

1. `!errand <goal>` or saying "errand ..." produces `host.cmd`; only the host can.
2. `errand-runner` prints the goal and a four-digit code in its log, which is not on stream.
   Nothing is sent until the host repeats the code (`!confirm`), within five minutes and
   three tries.
3. It publishes `errand.start {id}`. When the agent needs a decision it publishes
   `errand.need {id}` and Ene says "The coding agent needs you". The question is in the log,
   because anything she says is public. `!answer <text>` replies.
4. It ends with `errand.done {id}` or `errand.failed {id}`. `!cancel` stops it.

One errand runs at a time, so no doorman is needed to queue requests. Limits: a spend cap
for each errand, no web access, only package registries and GitHub, and on GitHub only
pushing, opening pull requests and writing issues. It is not given the tools that read
issues, which strangers can write. Keeping it off the main branches is the job of branch
protection on GitHub; the instructions alone do not enforce it.

## 6. Topic map

| Topic | Published by | Consumed by | Status |
|---|---|---|---|
| `twitch.chat` | twitch | host-gate, chat-digest, responder, chat-reader, chat-wall, ambiance and lens (metadata) | (built) |
| `stage.put/remove/clear` | minds | overlay | (built) |
| `host.cmd` | host-gate | chat-digest, chat-reader, errand-runner, doorman | (built) |
| `host.heard` | host-mic | host-gate | (built) |
| `digest.ready/unavailable` | chat-digest | anyone | (built) |
| `responder.unavailable` | responder | anyone | (built) |
| `persona.offer.attention/digest/reply/read/thought` | sources | mouth | (built) |
| `persona.speak/done` | mouth only | presenter, voice, ambiance, sources | (built) |
| `cue.audio/stop` | voice | overlay, mouth, presenter | (built) |
| `errand.start/need/done/failed` | errand-runner | anyone | (built) |
| `attention.request/resolve` | doorman | anyone | (later) |
| `hub.join/leave` | hub | anyone | (later) |

Passes encode the rules: only `host-gate` may publish `host.cmd`; only the mouth may
publish `speak`/`done`; every source may publish `offer` and nothing else under
`persona.*`; the overlay subscribes and publishes nothing.

## 7. Conventions

Topics are `<origin>.<noun>[.<verb>]`. Node names are short kebab-case (`host-gate`).
Code uses the vocabulary directly: `sig`, `hub`, `pass`, `persona`, `cue`, `errand`.
Model-calling nodes carry their own rate and spend limits and report when throttled;
models are never called by the hub. TTS runs locally, audio reaches the overlay as a
hub-served file URL in `cue.audio` (the bus never carries audio bytes), and the hub
keeps its log and stage in memory.

## 8. Out of scope

Decided for the foundation (`DESIGN.v2.md` section 1): video, screen or camera capture,
WebRTC, stream-software control and scene switching, widget marketplace, desktop skin,
accounts, OAuth and cloud sync, an admin dashboard, auto-updater and installer, a
database, and private host channels. Voice, digest, ambiance, lens and errands are
later features, each a node behind the same contract.

## 9. Risks

| Risk | Design answer |
|---|---|
| Prompt injection through chat | Chat is data. Only `host-gate` makes commands, from the host's verified identity. Chat-derived public lines are filtered in their source node |
| Persona says something unsafe on stream | Source-side filter plus a mouth drop filter |
| Errand detail leaks on stream | The spoken line is generic; details stay in the session |
| Host account impersonation | Identity is the Twitch `user_id` or broadcaster badge, never the login alone |
| Cost runaway | Per-node spend caps and a throttled signal |
| Speech overlap and backlog | The mouth is the single owner: one line at a time, priority by kind, max age, cooldowns |
| Latency (chat to speech) | Captions appear before audio; the digest is bounded by its window |

## 10. Decided

1. One shared view: no private audio, no host console.
2. TTS runs locally.
3. One persona, with its id in the body, not the topic (`DESIGN.v2.md` section 8). This
   replaces the `persona.<id>.*` topic shape above.
4. The hub carries no media.
5. The hub owns stage expiry; there is no reaper node from M1.
6. Host input is Twitch chat filtered to the host's identity.
7. Errands are out of scope until confirmation and isolation exist.
8. Models are called by agent nodes, never by the hub.
9. Thoughts are host-written phrasebook lines, the lowest-priority line kind.
10. Viewers act only through chat; faces publish nothing.
11. Everything the persona says passes through the `mouth`.
12. Persistence is only the optional NDJSON recorder.

## 11. Open

1. Target OS of the streaming PC. Default: Windows streamer.
2. Voice commands from a mic. Default: allow-list `!shush`, `!clear` only.
3. Node supervision. Default: none in the hub; `pulse.toml` lists in-process nodes.
4. May `attention` cut the current line? Default: it waits.
