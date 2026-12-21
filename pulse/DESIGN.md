# Pulse: design

Status legend: **built** = exists in `crates/`; **designed** = specified here, no code yet;
**sketch** = direction only, details deliberately open.

## 1. Intention

The **host** is one person talking to a live audience. Pulse is the host's
**crew**: independent helpers that sense the audience, think, and speak back, so
the host can stay present on stream.

- **One shared view.** Whatever the host sees and hears from the crew, the audience
  sees and hears. There is no private channel.
- The crew is a **persona** the audience can see, hear and react to.
- The host talks to the crew through **Twitch chat** (voice later).
- Any helper, human-written or AI, joins through one shared communication layer.
- Every helper is **optional**. Removing one never breaks another.

One sentence: *a persona-driven interaction loop between a live audience, a host, and
background AI work, carried by one signal bus.*

## The Wired (guiding concept)

Inspired by the Wired in *Serial Experiments Lain*: a shared virtual world where
minds meet, talk and leave traces. When Pulse runs it should feel like a **living
world with its own traffic**, not a dashboard of features.

| World idea | In Pulse |
|---|---|
| The Wired itself | The running system: hub plus everything connected. Product language only; code keeps `hub`. |
| Its medium | The **hub**: every message, thought and event flows through it. |
| Residents | **Nodes**: senses, minds, agents. Each has a presence. |
| A window into the world | The **overlay**: a *viewport*, not the world. It renders what the world is doing. |
| The audience | **Inhabitants too.** Their chat enters the world as signals; they are in it, not outside watching. |
| The world's memory | The signal log: what happened, in order. |
| What is manifest right now | The **stage**. |
| The most visible resident | The **persona**. |

What this changes in the design:

1. **The overlay observes; it does not own anything.** It is one possible projection
   of the world. A second viewport (a different layout, a debug view) is just another
   face, and nothing else changes. (Already true: the stage is a projection of signals.)
2. **Presence is first-class.** Nodes arriving and leaving (`hub.join`, `hub.leave`)
   are visible events. An idle world still shows life: residents drifting, the persona
   idling, traffic pulses between them.
3. **Traffic is the visual material.** The conversation between senses, minds and
   agents *is* the content of the overlay, not only the persona's spoken lines.
4. **Thoughts are heard and seen.** Each persona has a **phrasebook**: phrases the host
   writes to express its personality. The world surfaces them as thoughts: the
   persona's lines at their quietest. Thoughts are pre-written, never generated live,
   so they cannot leak or misbehave. The **ambiance** node picks and times them, then
   offers them to the persona's mouth like any other source (section 7).
5. **Time matters.** Things fade and decay (ttl, recency), so the world has a past,
   not just a present. Viewers do not leave traces; only residents do.
6. **A Lens translates traffic into visuals.** Because everything on stream is public
   (principle 7), the overlay never receives raw traffic. A **lens** Mind hears
   signal *metadata* only (topic, sender, rate, never body content) and says abstract
   `stage.put` props: pulses, trails, presences. Raw content is shown only when a node
   deliberately says it on a public topic. This lets the world look alive without
   leaking anything.

Aesthetic direction (a brief, not a spec): layered translucent windows, text fragments,
signal static and glitch, a quiet hum, soft retro-network feel. The persona sits inside
this world, not on top of it.

Tension to hold: the more the overlay reveals of the traffic, the more a mistake could
expose. The lens rule (metadata only, content opt-in) is the guard.

---

## 2. Cast

| Who | What they are |
|---|---|
| **Host** | The one human. Commands the crew through their own chat messages. |
| **Audience** | Chat only. Inhabitants of the world through their messages; they cannot touch the overlay or leave traces. Untrusted input. |
| **Persona** | One identity for now: name, voice, avatar, personality. Speaks to everyone. |
| **Agent** | A node that thinks with a model. A persona is the voice and face it speaks through. |
| **Errand** | A job the persona sends to a detached Claude session; it asks for the host's attention when stuck. (Was called "swarm".) |

A **persona is data, not a process**: a config of identity and permissions. One persona
at launch, but its id stays in topic names so adding a second needs no protocol change.

## 3. Scope

**In (v1)**
1. Hub: ordered signals, passes, the stage. (**built**)
2. Twitch chat sense, read-only. (**built**)
3. Host gate: turns the host's own chat messages into commands. (designed)
4. Persona speech: caption and avatar on the overlay, local TTS audio. (designed)
5. Chat digest: sample chat, summarise with a small model, offered to the mouth. (designed)
6. Errand stub: fake errand proving one request-for-attention round trip. (designed)
7. Mouth: the single endpoint for all persona speech, with sources offering lines. (designed)
8. Ambiance: the self-running living world, including phrasebook thoughts. (designed)
9. Lens: abstract visuals from traffic metadata. (designed)

**Sketched, not built**
- Host voice input: local speech-to-text into the same command path.
- Real errands: a detached Claude session supervised by an agent.

**Out**
Stream-software control, scene switching, widget marketplace, desktop skin, video
rooms, accounts and cloud sync, an admin dashboard, private host channels, public-line
filters and approval steps (prompt-level guarding is the decision).

## 4. Principles (the independence contract)

1. **Topics are the only coupling.** Nodes never import each other. They share
   `pulse-wire` types and topic names, nothing else.
2. **Absence is normal.** Saying to a topic nobody hears is fine. Every node declares
   what it needs and what it does when that is missing.
3. **Questions and answers use `re`.** No hidden calls, no shared memory, no direct
   addressing. `tail` shows the whole loop.
4. **One owner per piece of state.** Visible state: the stage. Everything the persona
   says: the mouth. Pending attention requests: the doorman. Nothing is mirrored.
5. **Facts and intents stay apart.** Senses say what happened. Minds say what should
   happen. Faces say nothing: the audience acts only through chat.
6. **Trust is granted in one place.** Chat is untrusted. Only the **host gate** may say
   `host.cmd`, and it only does so for the host's verified Twitch login. Nothing else
   can command the crew, and passes enforce that.
7. **Public means public.** Everything the persona says goes on stream, so nothing
   sensitive may be put in a `persona.*.offer` signal. Details of coding work stay in
   the session itself on the host's screen; only a short "needs you" line is spoken.
8. **Budgets are explicit.** Every model-calling node has a rate and spend cap in its
   config and reports when throttled.

## 5. Vocabulary

| Word | Meaning |
|---|---|
| **Hub** | Carries signals, keeps the stage. (**built**) |
| **Node** | Anything connected, named by `who`. (**built**) |
| **Sense / Mind / Face** | Brings the world in / decides / presents. Faces are display only. (**built**) |
| **Signal, topic, say, hear, pass, re** | As before. (**built**) |
| **Stage, prop** | Persistent visual state. (**built**) |
| **Cue** | A one-shot, not remembered: play a clip, fire an effect. Late joiners miss old cues. (designed) |
| **Persona** | Identity config: name, voice, avatar, personality prompt, phrasebook. Used by sources, mouth, presenter and voice. (designed) |
| **Mouth** | The one node that decides what the persona says and when. Every source offers lines to it. (designed) |
| **Line** | One unit of persona speech: text, a kind, optionally a mood. (designed) |
| **Offer** | A source proposing a line: `persona.<id>.offer`. The mouth may speak it or drop it. (designed) |
| **Speak** | The mouth committing a line: `persona.<id>.speak`. Presenter and voice render it. (designed) |
| **Agent** | A Mind that uses a model. (designed) |
| **Host gate** | The Mind that turns the host's chat into `host.cmd`. (designed) |
| **Errand** | A detached background job the persona drives. (designed, stub) |
| **Doorman** | The one Mind that decides when an errand may interrupt. (designed) |
| **Lens** | A Mind that turns signal metadata into abstract visuals, never content. (designed) |
| **Ambiance** | The Mind that keeps the world alive on its own: randomized, automated. (designed) |
| **Phrasebook** | A persona's written phrases, tagged by mood. The source of thoughts. (designed) |
| **Thought** | A line of kind `thought`, from the phrasebook: spoken, lowest priority. (designed) |
| **Viewport** | A face seen as a window into the world, not the world itself. |

Naming: topics are `<origin>.<noun>[.<verb>]`; variables use the vocabulary words
(`sig`, `hub`, `pass`, `persona`, `cue`, `errand`); a node's `who` is a short kebab
name (`host-gate`, `chat-digest`, `voice`).

## 6. Nodes and how they degrade

Every row is optional. "Needs" lists signals it listens to; "Works without" says what
the rest of the system still does when the node is missing.

| Node | Role | Says | Needs | Works without |
|---|---|---|---|---|
| `twitch` | Sense | `twitch.chat` | Twitch | Everything else runs, just no chat. (**built**) |
| `chat-wall` | Mind | `stage.put` | `twitch.chat` | Overlay works. (**built**) |
| `reaper` | Mind | `stage.remove` | `stage.put` | Props with ttl never expire. (**built**) |
| `host-gate` | Mind | `host.cmd` | `twitch.chat`, `host.heard` | No commands; digest only on timer or count. |
| `chat-digest` | Agent | `digest.ready`, `persona.<id>.offer` (kind `digest`) | `twitch.chat`, `host.cmd` | Nothing depends on it. |
| `responder` | Agent | `persona.<id>.offer` (kind `reply`) | `twitch.chat` | Persona does not answer chat; everything else works. |
| `chat-reader` | Mind | `persona.<id>.offer` (kind `read`) | `twitch.chat` | Persona does not read chat aloud. |
| `mouth` | Mind | `persona.<id>.speak`, `persona.<id>.done` | `persona.*.offer` | Persona is mute; sources still run but nobody speaks. |
| `presenter` | Mind | `stage.put` (avatar, caption) | `persona.*.speak` | Speech is audio only. |
| `voice` | Mind | `cue.audio` | `persona.*.speak` | Speech is captions only. |
| `overlay` | Face | nothing | `stage.**`, `cue.audio` | Nothing visible or audible. (**built**; its click reporting is to be removed) |
| `ambiance` | Mind | `persona.<id>.offer` (kind `thought`), `stage.put` (`amb-*` props) | `persona.*.speak`, `twitch.chat` (meta-only), `errand.*` (meta-only) | World is still; persona and captions still work. |
| `lens` | Mind | `stage.put` (presences, pulses) | signal metadata of any topic | World looks static; persona and captions still work. |
| `errand-runner` | Agent | `errand.<id>.*` | `host.cmd`, `attention.resolve` | No errands. |
| `doorman` | Mind | `attention.request`, `attention.resolve`, `persona.<id>.offer` (kind `attention`) | `errand.*.need`, `host.cmd` | Errands cannot interrupt; they wait. |
| `host-mic` | Sense (sketch) | `host.heard` | microphone | Host uses chat. |

Dependency rule: no row may name another row, only signals.

## 7. Speech pipeline: one mouth, many sources

Anything that wants the persona to talk is a **source** that *offers* a line. The
**mouth** is the single place that decides what is actually spoken. Sources never talk
to the presenter or voice, and never to each other.

```
 sources (any number, all optional)            the one endpoint           renderers
 ┌─ ambiance      thought ─┐
 ├─ responder     reply   ─┤
 ├─ chat-reader   read    ─┼─► persona.<id>.offer ─► MOUTH ─► persona.<id>.speak ─┬─► presenter ─► stage.put ─► overlay draws
 ├─ chat-digest   digest  ─┤        {text, kind,        │      {line, text,       └─► voice ─► cue.audio ─► overlay plays
 └─ doorman       attention┘         mood?}             │       kind, mood?}
                                                        └─► persona.<id>.done {line, outcome}  (back to sources)
```

**Offer body:** `{text, kind, mood?}`. Sources pick the `kind`; they do not pick
priority. **Kinds**, highest priority first: `attention`, `digest`, `reply`, `read`,
`thought`.

**The mouth owns all speech policy** (one place to tune):
- One line at a time. Never cut a line mid-word.
- Priority by kind. A higher kind waits behind the current line but jumps the queue.
- `thought` lines only fill silence: they never wait in line behind real speech and
  are dropped if they would be stale. They are still spoken aloud when they play.
- Max age per kind; stale lines are dropped.
- Rate limits and cooldowns per kind and per source, de-duplication of identical text.
- When a line finishes or is dropped it says `persona.<id>.done {line, outcome:
  "spoken"|"dropped", why?}`, so a source can sequence its next offer or back off.
  `line` is the `n` of the offer, linking everything with `re`.

**Renderers are downstream and independent:**
- **presenter** draws avatar and caption. Style follows `kind` (a thought looks like a
  fragment, a reply like a speech bubble) and `mood` picks the avatar state.
- **voice** synthesizes locally and says `cue.audio {persona, clip, line}`.
- **Voice cache.** Clips are cached on disk keyed by voice and text. At start-up the
  phrasebook is pre-rendered, so thoughts play with no synthesis delay. Dynamic lines
  (replies, digests) are synthesized on demand, with the caption showing first.
- **Stage** is state (avatar, caption). **Cue** is an event (the audio).

**Why this shape.** New ways to make the persona talk (a Haiku responder, a
chat-reader, a thought generator, an errand alert) are new sources, with no change
to the mouth, presenter, voice or each other. Moving them in and out cannot break speech.

**Persona rewriting.** Personality shaping happens in the source: model sources use the
persona's prompt, the phrasebook is already in voice. The mouth does not rewrite text.

## 7b. The living world (ambiance)

The world runs on its own, with no host or audience action. One node, **ambiance**,
owns this behaviour, so the world's randomness has a single place to tune.

- **Thoughts.** At random intervals it picks a phrase from the persona's phrasebook
  and *offers* it to the mouth as a line of kind `thought`. It does not speak or draw
  it itself. Selection is weighted by the phrase's mood tag and the current world
  mood, and never repeats within a cooldown. If the mouth is busy or the line goes
  stale, the mouth drops it and ambiance simply tries again later.
- **World mood.** A slow, randomized cycle (for example calm, busy, glitchy) within
  configured bounds. Mood sets how often thoughts and effects occur.
- **Ambient props.** Drifting residents, static, text fragments: `stage.put` with
  `amb-*` ids and a ttl. The lens owns `lens-*` ids, so visual ownership never overlaps.
- **Responding to activity, without reading it.** It hears chat and errand traffic
  as metadata only (rate, never text). Busy chat lifts world energy. It hears
  `persona.*.speak` and `persona.*.done` so it can pace thoughts to the mouth's
  activity; the mouth's own priority rules keep thoughts from talking over real speech.
- **Reproducible.** Randomness is seeded from config; the seed is logged, so a good
  moment can be replayed.

Removing ambiance leaves a still world; every other feature is unaffected.

The persona's phrasebook is part of persona data (authored by the host), not model
output, which is why thoughts are safe to show without a filter.

## 8. Flows

### 8.1 Host command path

1. Host types in their own Twitch chat, for example `!digest`.
2. `twitch` says `twitch.chat` (user = host login, set by Twitch, not by text).
3. `host-gate` compares the sender to the configured host login and the `!` prefix.
   Match: says `host.cmd {cmd, args}` with `re` pointing at the chat signal.
   No match: ignore. Chat from anyone else can never become a command.
4. Voice later: `host-mic` runs local speech-to-text and says `host.heard {text}`.
   `host-gate` treats it exactly like host chat (push-to-talk or wake word, **sketch**).

### 8.2 Chat digest

Triggers are configurable and can be combined:

| Trigger | Config |
|---|---|
| Command | host says `!digest` |
| Timer | every `T` seconds |
| Volume | every `N` new messages |

Window is configurable: last `N` messages or last `T` seconds, whichever applies.

1. `chat-digest` keeps a ring of recent `twitch.chat`.
2. On a trigger it samples: drops bot-like spam and duplicates, caps tokens, keeps
   names.
3. It calls the small model (for example Haiku). Chat is quoted inside a delimited
   data block, never as instructions.
4. It says `digest.ready {summary, questions[], covers:[n_from, n_to]}` with `re` to
   the trigger when there is one (a fact other nodes may use).
5. It also offers a line of kind `digest` to the mouth, written in the persona's
   voice and addressing the host and the audience ("chat is asking about X, host").
   The persona prompt comes from persona config.
6. The mouth schedules it; `presenter` and `voice` render it.

Without a model key, the digest says `digest.unavailable` and nothing else changes.

### 8.3 Persona answers the audience, or reads chat

Two independent sources, either or both:
- `responder` (agent, small model): decides what in chat is worth answering and how
  often, writes the answer in the persona's voice, offers it as kind `reply`.
- `chat-reader` (mind, no model): picks messages by simple rules (for example the
  host's `!read`, subscribers, or every Nth) and offers them as kind `read`.

The mouth arbitrates between them and everything else. Neither knows the other exists.

### 8.4 Errand (stub now, real later)

An **errand** is the persona handing a task to a detached Claude session and watching it.

1. Host says `!errand <goal>` → `host.cmd`.
2. `errand-runner` (the stub) says `errand.<id>.start` then `errand.<id>.progress` on a
   timer.
3. When it needs the host it says `errand.<id>.need {why, options?}`.
4. The **doorman** owns the queue of needs, speaks at most one at a time, never while
   the persona is mid-line, and de-duplicates. It says `attention.request` and offers
   a **short, generic** line of kind `attention` ("the coding agent needs you") to the
   mouth, which speaks it ahead of everything else. Details
   stay in the session on the host's screen.
5. The host answers in the session, or with a simple chat command like `!approve` /
   `!deny` (`host.cmd`). The doorman says `attention.resolve`; the errand continues.
6. `errand.<id>.done`.

The stub fakes steps 2, 3 and 6 with timers, to prove the round trip and the doorman.
The real runner would launch and supervise a headless Claude session. Only the
`errand.<id>.*` topics are contract; the supervision is the runner's private business.

Errands start only from `host.cmd`. The persona may suggest one on stream, but the
host starts it.

## 9. Topic map

| Topic | Said by | Heard by |
|---|---|---|
| `twitch.chat` (**built**) | twitch | host-gate, chat-digest, responder, chat-reader, chat-wall, ambiance (meta), lens (meta) |
| `stage.put/remove/clear` (**built**) | minds | overlay |
| `host.cmd` | host-gate | chat-digest, chat-reader, errand-runner, doorman |
| `host.heard` (sketch) | host-mic | host-gate |
| `digest.ready` / `digest.unavailable` | chat-digest | anyone |
| `persona.<id>.offer` | ambiance, responder, chat-reader, chat-digest, doorman | mouth |
| `persona.<id>.speak` | mouth | presenter, voice, ambiance |
| `persona.<id>.done` | mouth | sources, ambiance |
| `cue.audio` | voice | overlay |
| `errand.<id>.start/progress/need/done` | errand-runner | doorman, ambiance (meta) |
| `attention.request` / `attention.resolve` | doorman | errand-runner |
| `hub.join` / `hub.leave` | hub | anyone |

Pass rules that follow: only `host-gate` may say `host.cmd`; only `errand-runner` says
`errand.*`; **only the mouth may say `persona.*.speak` and `persona.*.done`**; every
source may say `persona.*.offer` but nothing else on `persona.*`; the overlay hears
`stage.**` and `cue.audio` and says nothing.
`hub.join` and `hub.leave` let nodes notice a counterpart appearing or leaving and
adapt, with no node hard-depending on another.

## 10. Protocol v1 (**built**)

One WebSocket at `/ws`, JSON frames tagged by `t`.

Node → hub: `join {v, who, key?, hear[], resume?, stage?}`, `say {topic, body, re?, ref?}`.
Hub → node: `ready`, `stage`, `signal {n, at, topic, from, re?, hops, body}`, `ack`, `nope {code, why}`.
Codes: `protocol version denied bad_topic bad_body loop lagged`.

Guarantees: `from` is verified; a node hears only what it asked for and its pass allows;
a stage snapshot suppresses replay; `re` chains over 8 hops are refused (this stops
agent-to-agent echo loops); slow nodes get `lagged` and rejoin with `resume`.

Implied changes (not built): `cue.*` is live-only and excluded from `resume` replay;
`hub.join` / `hub.leave` are said by the hub itself; a pass can grant **meta-only
hearing** (the hub strips `body` before delivery), which is how the lens is kept from
ever seeing content.

## 11. Risks

| Risk | Design answer |
|---|---|
| Prompt injection through chat | Chat is quoted data. Only `host-gate` makes commands, from the host's login. Personas hold no tool that changes passes. |
| Persona says something unsafe on stream | Decided: prompt-level guard only. Revisit if it fails in practice. |
| Errand detail leaks on stream | Principle 7: spoken line is generic; details stay in the session. |
| Host account impersonation | Twitch sets `user`; the gate trusts only that field, case-folded. |
| Cost runaway | Per-node caps and a `throttled` status signal. |
| Speech overlap and backlog | The mouth is the single owner: one line at a time, priority by kind, max age, cooldowns. |
| Latency (chat → summary → speech) | Captions appear before audio; digest is bounded by its window. |

## 12. Open: the communication hub

Five questions are pending with the host. Until answered, these **provisional defaults** apply and
nothing should be built on the alternatives:

| # | Question | Provisional default | Alternative |
|---|---|---|---|
| 1 | Who starts the nodes? | The hub launches and restarts nodes listed in one crew file; any node may also be started by hand and join the same way | Hub supervises nothing; host runs each node |
| 2 | Where may nodes run? | Localhost only, keys required in passes | Remote nodes with TLS |
| 3 | How does TTS audio reach the overlay? | `cue.audio` carries a file URL served by the hub; the bus never carries audio bytes | Bytes over the bus |
| 4 | Does the hub remember across restarts? | Memory only; the stage and log reset on restart | SQLite-backed log |
| 5 | Language of AI nodes? | Unknown. Publish topic bodies as JSON Schema generated from `pulse-wire`, so any language can join | Typed SDKs per language once known |

## 13. Decided

1. One shared view: no private audio, no host console, no lanes.
2. TTS runs locally.
3. One persona.
4. Prompt-level safety only; no filter or approval step.
5. Digest triggers: command, timer and volume, each configurable; configurable window.
6. Host input is Twitch chat filtered to the host's login; voice input is a sketch.
7. Errands (formerly "swarm") are a stub that proves one attention round trip.
8. Models are called by agent nodes, never by the hub.
9. Thoughts are written phrases from the persona's phrasebook (the host writes them),
   always spoken and shown. They are offered by the ambiance node as the lowest-priority line kind.
10. Viewers cannot leave traces or act on the overlay; the audience acts only through chat.
11. The living world's randomness and automation belong to the ambiance node.

12. **One mouth.** Everything the persona says passes through the `mouth` node.
    Sources (ambiance, responder, chat-reader, chat-digest, doorman) only offer lines;
    the mouth decides, and renderers (presenter, voice) only render.
13. Pre-rendered audio is a cache, not a separate recording system: TTS clips are
    cached by voice and text, and the phrasebook is warmed at start-up.
14. The phrasebook is fixed and host-authored; the persona does not propose phrases.

## 14. Open

1. **Priority order:** attention > digest > reply > read > thought. Right order?
2. **Interruption:** may `attention` cut the current line, or always wait for it?
   Design says wait.
3. **Digest vs persona voice:** the digest agent writes the persona-voiced line itself
   (fewer hops). Alternative: it only emits facts and a persona-writer rewrites them.
