# Speaking: the mouth, personas and voices

Many features want a persona to say something: an answer, a thank-you, a vote result, a line for a quiet moment. If each spoke by itself, they
would talk over each other. So none of them speaks. They offer.

## The mouth

A feature sends an **offer**: this text, by this persona, and what kind of line it is. One node, the mouth, holds the offers and says one line at
a time. Only it decides what is said.

The kind decides the order, and a feature cannot choose a priority:

| Order | Kind | For example |
|---|---|---|
| 1 | attention | "The coder is done", a thank-you, news for you |
| 2 | digest | a recap |
| 3 | reply | an answer to you or a viewer, a vote result |
| 4 | read | a chat message that is read aloud |
| 5 | huddle | a line of the personas among themselves |
| 6 | thought | a line because it is quiet, a question from chat |

- **It drops lines and never rewrites them.** Too old, too long, just said, or a forbidden word: the line is gone, and the log says why. Late words
  are worse than none.
- **What you ask for skips the pauses** between lines, and may repeat what was just said. The mouth knows such a line by its cause.
- **Every line that begins also ends**, with a signal. Others wait for that signal to know that it is quiet.
- **The pace** comes from the length of the sound, or of the text if there is no voice.
- **Only `!shush` cuts a line.** If a moderator removes a message, lines about it that wait are dropped, and one that is being said goes on.

## Personas

A persona is data and not a part of the program: a name, a character, languages, pictures and a voice. All personas share the same nodes, memory and
limits. So a second persona costs nothing more, and no code knows the name of one.

- **Who speaks?** Features have a list of personas who take turns. Without one it is `main`. If you name somebody, that one does it.
- **What belongs together stays together.** Whoever opens a vote also tells the result.
- **If a message has two names, only the first answers.** Two answers would cost twice and hold the mouth for longer.
- **No persona answers another by itself.** That is a loop that costs money. They talk with each other only in [huddles](claude.md#huddles).
- **The picture is there only while its persona works or talks**, so nothing can stay stuck on screen.
- **Each speaks its own language.** Every text that Pulse brings along exists in English and Spanish. What is shown on screen follows `main`. The hub's
  window and the log are in English.

## Reading chat aloud

A node waits for silence and then offers the newest message that is fit to say. It does this without being asked, because you should not have to
drive it. If a read-out is dropped, the message is kept, so `!read` still finds it.

## Lines that you wrote

When it has been quiet for a while, a persona says a line from the phrasebook. No model is asked. A line can bring an effect with it, such as
rain. That is safe because you wrote it: no model may choose an effect, since what a model reads has words of chat in it.

## Thanks

Only one thank-you waits or plays at a time. What happens meanwhile joins the next one, biggest news first. So many subs in a
minute are a few lines, and not one for each.

A crowd of new followers is thanked without names, because the names of follow bots are often made to be read aloud. The message that comes with a
resub is not read aloud.

## Voices

When a line begins, the voice node gives the text to a speech program and gets a sound file back. The page plays it.

- **Programs and not libraries**, like for the mic. Any engine fits that reads text and writes a sound file.
- **Clips are kept** and used again for the same words, up to a fixed size.
- **A clip that comes late is not played.** The caption was there in time.
- **Sound comes from one page only**, so that you do not hear it twice. The volume belongs to the page and not to the clip.
- **A server that hangs is started again**, after several lines in a row without a clip. While it may still be loading, that does not count.

**Why there are two engines.** Supertonic is fast without a graphics card and speaks both languages, so it works on every PC. NeMo is for speed on an
NVIDIA card: measured on an RTX 5070, a line of 5 seconds took 0.13 s, against about 3 s on the processor. Others were tried: Kokoro took 7 seconds for a
line, and Piper has no voice for both languages. The voice of Windows sounded like a screen reader. None is on by default, because each needs a
setup script.
