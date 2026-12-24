# Hearing: Twitch, the mic and commands

Two senses bring in the outside: Twitch and your mic. Two gates decide what a word may do.

```
 Twitch chat ─┬─▶ host gate ───▶ command    (only from you)
              ├─▶ viewer gate ─▶ effect     (only those that you opened)
              └─▶ everybody else, as chat
 Your mic ──────▶ host gate ───▶ command, or talk for a persona
```

## Twitch

Pulse reads chat without a login, so it cannot write in chat. Only news of followers needs one.

- **It reports three things**: messages, events such as a sub or a raid, and what a moderator removed.
- **Each counts once.** Twitch may repeat a message, so its id decides. The single gifts of a big gift are left out, because the
  summary says the same.
- **Ignored accounts are stopped at the door.** What they write has a topic of its own, which only the chat lines on screen hear. So no other
  node has to know the list.
- **Silence is tested.** After a while without a word, Pulse asks Twitch for a sign of life and connects again if none comes.

**The login for followers** must be the channel's own. A moderator's would do for Twitch, but viewers may see the code on stream and one of them
could approve it. Twitch accepts each renewal once, so Pulse writes down that a renewal has begun before it asks. A crash in between may
lose the login, and then the hub asks for a new one.

## The mic

A program listens, finds your pauses, and asks a speech engine what you said. It prints that as text, and one node reads it.

- **It is a program and not part of the hub**, so any recognizer fits, and Pulse itself never holds the sound.
- **The engine is a server that stays running**, because loading a model takes seconds. It is started again when it ends, or when it gives no
  answer several times in a row. "I heard nothing" is an answer, so silence never restarts it.
- **You are captioned while you talk.** Those words can still change. A persona acts only on the finished sentence, once.
- **An open mic needs a name**, because each answer costs money and "say" is an ordinary word.
- **The mic stays on while a persona talks**, or it would lose what you say meanwhile.
- **If you close it halfway through a sentence, nothing happens.** Half a command is worse than none.

**Why there are two engines.** Whisper gets names and short commands right. NeMo is faster and good at long sentences, but it often misses the names
and short commands. On 24 December 2026, on an RTX 5070 with ten made-up recordings, NeMo took 15 to 60 ms and Whisper 120 to 190 ms.
None is the default, because each needs a setup script. The recognizer of Windows needed none, but it heard far worse, so it is gone.

**Names** are taught to both engines. What sounds like a name is accepted without a setting. The rest goes in `heard_as`. Teaching NeMo too
strongly makes it write names that nobody said.

## Commands

The **host gate** is the only node that can make a command. It takes your chat messages and your speech, and turns "clear chat", "limpia el
chat" and `!clear` into the same thing. Everything downstream hears the command and does not care how you gave it.

- **Who you are** comes from the broadcaster badge or your Twitch user id. A name can be taken by somebody else, so it never counts.
- **Phrases without a text must be all that you say.** "Shush" is a command, "shush, that was loud" is talk.
- **If it is no command, it is talk**, and goes to the persona whom you named, or to `main`.

The **viewer gate** lets viewers bring the effects that you opened to them, and nothing else. It is a separate node, so what viewers write
never passes through the part that makes commands.

`!now` is forgotten at a restart, because yesterday's game would be wrong more often than right.
