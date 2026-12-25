# The hub, nodes and signals

The hub is a switchboard. Nodes tell it what happened, and it passes that on to whoever asked for it. It understands almost nothing of
what it carries: it never calls a model, plays no sound and draws nothing. That is why it can be small and strict.

## A signal

A signal is one piece of news, and nobody can change it afterwards. It has a topic, a body, the node it is from, a number, a time, and, if
something caused it, the signal that did.

The hub fills in the number, the time and the sender itself. So no node can pretend to be another.

**Causes matter.** The hub can follow any line, card or effect back to what started it. That is used to answer the right question, to know
which line belongs to your command, and to stop loops: a chain that gets too long, or one cause that brings too much, is cut off. A timer
starts a new chain.

## A node

A node has a list of topics that it may hear and say, its **grant**. The hub refuses everything else. For the most sensitive topics, such as
your commands and what is said aloud, only one node may have the right to say them.

- A node names topics and never other nodes. If a node is off, its topics are silent, and that is a normal state.
- Some may only **peek** at a topic. They learn that something happened but not what. The birds need to know that a message came, not what
  it says.
- Nodes inside the hub and programs that connect from outside follow the same rules. Each outside program needs a pass in `pulse.toml`.
- What decides is kept apart from what sends and waits. So the rules of a feature can be tested without a hub, a clock or a network.

[The list of nodes and topics](nodes.md) has all of them. It is made from the code.

## The stage

Most signals are news: they happen and are over. But a page that opens in the middle of a stream has to know what is true **now**. That is the
stage: the hub's list of props, such as the open vote, the current caption and the theme.

- Only the node that made a prop can change or remove it.
- A prop can have a time limit. One that waits for another part always has one, so it goes away if that part stops.
- A page that connects gets the whole stage first, and then the changes.

## When something breaks

A stream goes on for hours with nobody watching the program, so every part must be able to fail alone.

| What happens | What the hub does |
|---|---|
| A node crashes or hangs | Starts a new one, after a wait that grows. The new one hears only what comes from then on, because an old signal may be what broke it |
| A node cannot start when the hub starts | Stops and says why. That is a mistake in the settings, and you are still there to fix it |
| A page falls behind | Gives it a fresh copy of the stage |
| Another program falls behind | Closes its connection. It joins again and is told that it missed something |
| A node says too much | Slows down that one, never the listeners |
| A connection drops for a moment | Repeats what was missed, from a short memory. Sound is never repeated. If that memory is too short, it says so in place of leaving a gap |
| An outside service is away, such as Twitch or a voice | The node reports it once when it stops and once when it is back. That is what `/healthz` shows |

The hub keeps signals in memory only. After a restart it knows nothing of the stream before. What must survive is in files, each with one
owner.

## Who owns what

Every fact has one owner. If two places could disagree, one of them is a bug.

| Fact | Owner | Survives a restart |
|---|---|---|
| Recent signals, and which parts work | the hub | no |
| What is true on screen, and until when | the stage | no |
| What a node may hear and say | its grant, or its pass for an outside program | yes |
| What is being said, and what waits | the mouth | no |
| Features, personas, keys, and who the host is | `pulse.toml` | yes |
| What is on the canvas, the theme, and the rules of effects | `world.toml` | yes |
| Limits, sizes and prices | `system.toml` | yes |
| What the personas remember | the text files in `cache/memory` | yes |
| Sessions and the task | the node that runs each | what is under way |
| What was spent | the budget of each feature, in `cache` | yes |
| How things look, and where they are by default | the page | yes |

## Time

Waits and lengths use a clock that only goes forward, because the clock of the PC can jump. The real time is used only for the spending of the
last 24 hours and for times that people read.

Nodes wait for news and do not look for it on a timer. Windows wakes a program only about every 16 ms, and that made every chat message
later than it had to be.
