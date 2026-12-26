# Nodes and signals

The hub is a switchboard. Nodes tell it what happened, and it passes that on to whoever asked for it. It understands almost nothing of what it carries: it calls no model, plays no sound and draws nothing. That is why it can be
small and strict.

## A signal

A signal is one piece of news, and nobody can change it afterwards. It has a topic, a body, a sender, a number, a time, and the signal that caused it, if there is one.

The hub fills in the sender itself, so no node can pretend to be another.

**Causes matter.** They tell which line belongs to your command, and what to forget when a message is removed. They also stop loops: a chain that gets too long, or one cause that brings too much, is cut off.

## A node

A node has a list of topics that it may hear and say, its **grant**. The hub refuses everything else.

- **It names topics, never other nodes.** If a node is off, its topics are silent, and that is a normal state.
- **For the most sensitive topics only one node has the right to say them**, such as your commands and what is said aloud. A program can have topics for itself too, with `sole` in its pass.
- **Some may only peek.** They learn that something happened and not what. The birds need to know that a message came, not what it says.
- **Your own programs follow the same rules.** The grant of each is its pass in `pulse.toml`.
- **Your `[[when]]` rules are one node.** It may hear and say only what they name.

What decides is kept apart from what sends and waits. So the rules of a feature can be tested without a hub, a clock or a network.

## Why like this

The other way is that features call each other. Then the vote has to know the voice, the voice has to know the captions, and each new feature touches all the old ones. Here a new feature hears what is already said, and nothing
that exists has to change.

The price is that no single place shows a whole story. To see one, follow the causes, which `--watch` prints.
