# Follow one message

Vee writes "Ene, what game is this?" in your chat. This is all that happens.

1. **It comes in.** The Twitch node turns the message into a signal, "chat: Vee wrote this", and gives it to the hub.
2. **Everybody who cares hears it, at the same time.** One node draws the line on screen. One lets a bird land on the wire. One notes that chat is active, for votes and hints.
3. **Somebody decides to answer.** The responder finds a persona's name in it. It checks that Vee did not just get an answer and that there is money left. Then it asks Claude.
4. **The answer is offered.** The responder cleans what Claude wrote and offers it as a reply. It does not speak.
5. **The mouth picks.** It has this offer, and perhaps others that wait. When nobody is talking, it says the most important one.
6. **You see and hear it.** Because a line began, one node shows the caption and Ene's picture, and another makes the sound.
7. **It ends.** When the line is over, the mouth says so. Whoever waited for a quiet moment now has one.

## What to notice

**Nobody was in charge.** No part called the next one. Each heard a piece of news and said another. If you turn off the voice, step 6 has a caption and no sound, and nothing else changes.

**Each step has a cause.** The hub remembers that the caption came from the line, the line from the offer, and the offer from Vee's message. So if a moderator deletes the message at any point, every node that holds something of
it knows what to let go.

**You can watch it.** With `--watch`, the hub's window prints each step with its causes, and not what was said.

**Most of it is free.** Only step 3 costs money, and only because a name was in the message.

**Late is the same as wrong.** If Claude takes too long, or the mouth is busy for too long, the answer is dropped. An answer to a question from a minute ago would confuse everybody.
