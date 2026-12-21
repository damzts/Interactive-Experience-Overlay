# Pulse: design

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

| Node | Role | Publishes | Subscribes | If absent |
|---|---|---|---|---|
| `twitch` | Sense | `twitch.chat` | Twitch | no chat |
| `host-gate` | Mind | `host.cmd` | `twitch.chat`, `host.heard` | no commands |
| `chat-digest` | Agent | `digest.ready`, offer (`digest`) | `twitch.chat`, `host.cmd` | no summaries |
| `responder` | Agent | offer (`reply`) | `twitch.chat` | persona doesn't answer chat |
| `chat-reader` | Mind | offer (`read`) | `twitch.chat`, `host.cmd` | persona doesn't read chat |
| `mouth` | Mind | `persona.*.speak`, `persona.*.done` | `persona.*.offer` | persona is mute |
| `presenter` | Mind | `stage.put` (avatar, caption) | `persona.*.speak` | audio only |
| `voice` | Mind | `cue.audio` | `persona.*.speak` | captions only |
| `ambiance` | Mind | offer (`thought`), `stage.put` (`amb-*`) | speak/done, chat and errand metadata | still world |
| `lens` | Mind | `stage.put` (`lens-*`) | metadata of any topic | static world |
| `errand-runner` | Agent | `errand.<id>.*` | `host.cmd`, `attention.resolve` | no errands |
| `doorman` | Mind | `attention.*`, offer (`attention`) | `errand.*.need`, `host.cmd` | errands wait |
| `chat-wall`, `reaper` | Mind | `stage.put`, `stage.remove` | `twitch.chat`, `stage.put` | no wall / no expiry |
| `overlay` | Face | none | `stage.**`, `cue.audio` | nothing visible |
| `host-mic` | Sense | `host.heard` | microphone | host types instead |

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

**Errands.** An errand is a long-running job the persona delegates to a detached Claude
session, modelled as an asynchronous task with a request-for-attention callback.

1. `!errand <goal>` produces `host.cmd`; only the host can start one.
2. `errand-runner` publishes `errand.<id>.start` and periodic `progress`.
3. When blocked it publishes `errand.<id>.need {why, options?}`.
4. The **doorman** is the single arbiter of these requests: it queues, de-duplicates,
   and interrupts at most one at a time, never mid-line. It publishes
   `attention.request` and offers a short, generic `attention` line ("the coding agent
   needs you"). Detail stays in the session on the host's screen, because anything the
   persona says is public.
5. The host resolves in the session or with `!approve` / `!deny`; the doorman publishes
   `attention.resolve` and the errand continues, ending with `errand.<id>.done`.

Today the runner is a stub that fakes steps 2, 3 and 6 with timers to exercise the
round trip. Only the `errand.<id>.*` topics are contract; supervision is the runner's
own business.

## 6. Topic map

| Topic | Published by | Consumed by |
|---|---|---|
| `twitch.chat` | twitch | host-gate, chat-digest, responder, chat-reader, chat-wall, ambiance and lens (metadata) |
| `stage.put/remove/clear` | minds | overlay |
| `host.cmd` | host-gate | chat-digest, chat-reader, errand-runner, doorman |
| `host.heard` | host-mic | host-gate |
| `digest.ready/unavailable` | chat-digest | anyone |
| `persona.<id>.offer` | sources | mouth |
| `persona.<id>.speak/done` | mouth only | presenter, voice, ambiance, sources |
| `cue.audio` | voice | overlay |
| `errand.<id>.start/progress/need/done` | errand-runner | doorman, ambiance (metadata) |
| `attention.request/resolve` | doorman | errand-runner |
| `hub.join/leave` | hub | anyone |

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
